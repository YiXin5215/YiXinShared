//! 数据维护：质量体检、数据集删除与清理。

use chrono::NaiveDate;
use yixin_core::InstrumentId;
use yixin_data::{QualityReport, TickRecorder, validate_bars};

use crate::dto::{
    ClearReport, DatasetDetail, DatasetQualitySummary, DeleteReport, StoreQualityReport,
};
use crate::error::{AppError, AppResult};

use super::{DataService, DataTaskControl, parse_instrument};

/// 删除整棵目录。
///
/// Windows 上被删除文件的句柄释放有延迟，`remove_dir_all` 首次可能返回
/// 「目录不是空的」（os error 145），稍等重试即可；目录本就不存在视为成功。
fn remove_dir_all_retry(path: &std::path::Path) -> AppResult<()> {
    let mut last = None;
    for _ in 0..5 {
        match std::fs::remove_dir_all(path) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => {
                last = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
    }
    Err(last.expect("至少尝试过一次").into())
}

impl DataService {
    /// 数据质量体检：重复时间戳、OHLC 非法、涨跌停越界、成交量为零、缺失交易日等。
    pub fn quality(&self, instrument: &str, period: &str) -> AppResult<QualityReport> {
        let id: InstrumentId = instrument
            .parse()
            .map_err(|e| AppError::Parse(format!("合约非法 {instrument}: {e}")))?;
        let bars = self.store().load(&id, period, None, None)?;
        Ok(validate_bars(format!("{id}/{period}"), &bars))
    }

    /// 整库巡检：遍历所有已落盘数据集逐个校验，单个读取失败只跳过不中断。
    ///
    /// `limit` 可选截断数据集数量（大库上控制同步命令耗时）；结果按数据集名升序。
    pub fn validate_store_all(&self, limit: Option<usize>) -> AppResult<StoreQualityReport> {
        self.validate_store_all_with(limit, None)
    }

    /// 带进度与取消的整库巡检：每个数据集处理前检查取消，处理后上报进度。
    pub fn validate_store_all_with(
        &self,
        limit: Option<usize>,
        control: Option<&DataTaskControl>,
    ) -> AppResult<StoreQualityReport> {
        let mut datasets = self.datasets()?;
        if let Some(limit) = limit {
            datasets.truncate(limit);
        }
        let total = datasets.len();
        let store = self.store();
        let mut report = StoreQualityReport::default();
        for (idx, dataset) in datasets.into_iter().enumerate() {
            // 逐数据集检查取消，命中后立即返回明确错误。
            if let Some(c) = control {
                c.check_cancel()?;
            }
            let mut skipped = false;
            if let Some((instrument, period)) = dataset.split_once('/') {
                match instrument.parse::<InstrumentId>() {
                    Ok(id) => match store.load(&id, period, None, None) {
                        Ok(bars) => {
                            let quality = validate_bars(dataset.clone(), &bars);
                            let errors = quality.error_count();
                            let warnings = quality.warning_count();
                            report.errors += errors;
                            report.warnings += warnings;
                            report.items.push(DatasetQualitySummary {
                                dataset: dataset.clone(),
                                bars: quality.rows,
                                trading_days: quality.trading_days,
                                ok: quality.ok,
                                errors,
                                warnings,
                                first_issue: quality.issues.first().map(|i| i.detail.clone()),
                            });
                            report.checked += 1;
                        }
                        Err(e) => {
                            tracing::warn!(dataset = %dataset, error = %e, "整库巡检读取失败，已跳过");
                            skipped = true;
                        }
                    },
                    Err(_) => skipped = true,
                }
            } else {
                skipped = true;
            }
            if skipped {
                report.skipped += 1;
            }
            if let Some(c) = control {
                c.progress(idx + 1, total, dataset, report.skipped);
            }
        }
        Ok(report)
    }

    /// 数据集详情列表：一次扫描完成覆盖统计、缺口与占用空间。
    pub fn dataset_infos(&self) -> AppResult<Vec<DatasetDetail>> {
        let catalog = yixin_data::DataCatalog::new(self.data_root.clone());
        Ok(catalog
            .scan()?
            .into_iter()
            .map(|ds| DatasetDetail {
                dataset: format!("{}/{}", ds.instrument, ds.period),
                name: parse_instrument(&ds.instrument)
                    .map(|id| self.instrument_name(&id))
                    .unwrap_or_default(),
                instrument: ds.instrument,
                period: ds.period.clone(),
                bars: ds.coverage.bar_count,
                trading_days: ds.coverage.trading_days,
                first: ds.coverage.first.map(|d| d.to_string()),
                last: ds.coverage.last.map(|d| d.to_string()),
                missing_weekdays: ds.coverage.missing_weekdays,
                gaps: ds.gaps,
                files: ds.files,
                bytes: ds.bytes,
                years: ds.years,
            })
            .collect())
    }

    /// 删除整个数据集。
    pub fn delete_dataset(&self, instrument: &str, period: &str) -> AppResult<DeleteReport> {
        let id = parse_instrument(instrument)?;
        Ok(self.store().delete_dataset(&id, period)?.into())
    }

    /// 按交易日区间删除；`dry_run` 只返回影响统计。
    pub fn delete_range(
        &self,
        instrument: &str,
        period: &str,
        from: Option<NaiveDate>,
        to: Option<NaiveDate>,
        dry_run: bool,
    ) -> AppResult<DeleteReport> {
        if let (Some(f), Some(t)) = (from, to) {
            if f > t {
                return Err(AppError::Invalid("起始日期不能晚于结束日期".into()));
            }
        }
        let id = parse_instrument(instrument)?;
        Ok(self
            .store()
            .delete_range(&id, period, from, to, dry_run)?
            .into())
    }

    /// 清空行情数据库：`scope` 取 `all` / `bars` / `ticks`，`dry_run` 只汇总影响。
    ///
    /// K 线逐个数据集删除并失效读缓存；tick 直接移除整棵落盘目录。
    /// 订单/持仓属于交易记录，不在清理范围内。
    pub fn clear_data(&self, scope: &str, dry_run: bool) -> AppResult<ClearReport> {
        let scope = scope.trim().to_ascii_lowercase();
        let scope = if scope.is_empty() {
            "all".to_string()
        } else {
            scope
        };
        let bars = matches!(scope.as_str(), "all" | "bars");
        let ticks = matches!(scope.as_str(), "all" | "ticks");
        if !bars && !ticks {
            return Err(AppError::Invalid(format!(
                "不支持的清理范围 {scope}（可选 all / bars / ticks）"
            )));
        }

        let mut report = ClearReport {
            scope: scope.clone(),
            dry_run,
            ..ClearReport::default()
        };
        if bars {
            let stat = self.store().clear_all(dry_run)?;
            report.datasets = stat.datasets;
            report.files += stat.files_removed;
            report.bars = stat.bars_removed;
            report.bytes += stat.bytes_freed;
        }
        if ticks {
            let recorder = TickRecorder::new(self.tick_root());
            let stats = recorder.stats()?;
            report.tick_rows = stats.iter().map(|s| s.ticks).sum();
            report.files += stats.iter().map(|s| s.files).sum::<usize>();
            report.bytes += stats.iter().map(|s| s.bytes).sum::<u64>();
            if !dry_run && self.tick_root().is_dir() {
                remove_dir_all_retry(&self.tick_root())?;
            }
        }
        if !dry_run {
            tracing::info!(
                scope = %scope,
                datasets = report.datasets,
                bars = report.bars,
                ticks = report.tick_rows,
                bytes = report.bytes,
                "行情数据已清空"
            );
        }
        Ok(report)
    }

    /// 删除 `data/bars` 下所有非 1m/1d 的历史周期目录，返回被清理的数据集。
    pub fn cleanup_legacy_periods(&self) -> AppResult<Vec<String>> {
        let root = self.data_root.join("bars");
        let mut removed = Vec::new();
        if !root.is_dir() {
            return Ok(removed);
        }
        for entry in std::fs::read_dir(&root)? {
            let instrument = entry?;
            if !instrument.path().is_dir() {
                continue;
            }
            let instrument_name = instrument.file_name().to_string_lossy().into_owned();
            let mut has_persisted = false;
            for period in std::fs::read_dir(instrument.path())? {
                let period = period?;
                if !period.path().is_dir() {
                    continue;
                }
                let name = period.file_name().to_string_lossy().into_owned();
                if yixin_data::is_persisted_period(&name) {
                    has_persisted = true;
                    continue;
                }
                remove_dir_all_retry(&period.path())?;
                removed.push(format!("{instrument_name}/{name}"));
            }
            if !has_persisted {
                let _ = std::fs::remove_dir(instrument.path());
            }
        }
        Ok(removed)
    }
}
