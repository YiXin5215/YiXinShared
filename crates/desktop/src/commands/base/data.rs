//! 数据管理命令业务逻辑：数据集列举、导入、删除、体检与统计。
//!
//! 阻塞型任务（体检、导入、生成、在线更新）由调用方放到阻塞线程执行；
//! 取消槽与进度事件出口在这里统一管理。

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use yixin_app::{
    BatchImportReport, ContractRow, CsvImportItem, DataResponse, DataService, DataTaskControl,
    DatasetDetail, DatasetReadiness, DeleteReport, ExportReport, SinaUpdate, StoreQualityReport,
    TickDayInfo,
};

use crate::startup::announce_data_changed;
use crate::{CoreState, DesktopHost, err};

/// 数据后台任务的取消槽：同一时刻只保留一个任务，后启动的覆盖前者。
static DATA_CANCEL: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

/// `data-progress` 事件负载：导入/巡检逐项上报，前端据此渲染进度条。
#[derive(Debug, Clone, serde::Serialize, ts_rs::TS)]
pub struct DataProgress {
    /// 任务类型：`import_csv` / `import_csv_batch` / `import_history` /
    /// `update` / `validate` / `generate`。
    pub task: String,
    /// 已完成项数。
    pub done: usize,
    /// 总项数。
    pub total: usize,
    /// 当前处理的数据集或文件路径。
    pub current: String,
    /// 已完成项中的失败数量。
    pub failed: usize,
}

/// 创建任务控制句柄：登记取消标志，并按约 120ms 节流 emit `data-progress`。
pub fn task_control<H: DesktopHost>(host: &H, task: &str) -> DataTaskControl {
    let cancel = Arc::new(AtomicBool::new(false));
    if let Ok(mut slot) = DATA_CANCEL.lock() {
        *slot = Some(cancel.clone());
    }
    let host = host.clone();
    let task = task.to_string();
    let last = Mutex::new(None::<Instant>);
    let progress = Arc::new(
        move |done: usize, total: usize, current: String, failed: usize| {
            let now = Instant::now();
            let mut last = last.lock().unwrap_or_else(|e| e.into_inner());
            let due = last
                .map(|t| now.duration_since(t).as_millis() >= 120)
                .unwrap_or(true);
            // 中间进度按 120ms 节流；最后一项（done == total）必定发送。
            if done < total && !due {
                return;
            }
            *last = Some(now);
            let payload = DataProgress {
                task: task.clone(),
                done,
                total,
                current,
                failed,
            };
            host.emit_event("data-progress", &payload);
        },
    );
    DataTaskControl { cancel, progress }
}

/// 任务结束后释放取消槽（仅当槽内仍指向本任务时）。
pub fn finish_task(control: &DataTaskControl) {
    if let Ok(mut slot) = DATA_CANCEL.lock() {
        if slot
            .as_ref()
            .map(|c| Arc::ptr_eq(c, &control.cancel))
            .unwrap_or(false)
        {
            *slot = None;
        }
    }
}

/// 取消正在运行的数据后台任务：置位取消标志，任务在下一个文件/数据集前中止。
pub fn cancel_data_task() {
    if let Ok(slot) = DATA_CANCEL.lock() {
        if let Some(flag) = slot.as_ref() {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

/// 修订号自增并广播 `data-changed`；事件失败只记日志，不影响数据操作结果。
pub fn broadcast<H: DesktopHost>(
    host: &H,
    state: &CoreState,
    kind: &str,
    dataset: Option<String>,
    bars: Option<usize>,
) {
    announce_data_changed(host, state.hub.bump_revision(), kind, dataset, bars);
}

/// 当前数据修订号：前端启动时对齐，之后靠 `data-changed` 事件增量刷新。
pub fn data_revision(state: &CoreState) -> u64 {
    state.hub.revision()
}

/// 数据质量体检：重复时间戳、OHLC 非法、涨跌停越界、成交量为零、缺失交易日等。
pub fn validate_store_all(
    service: &DataService,
    limit: Option<usize>,
    control: &DataTaskControl,
) -> Result<StoreQualityReport, String> {
    service
        .validate_store_all_with(limit, Some(control))
        .map_err(err)
}

/// 数据集就绪度预检：与回测门禁同一口径。
pub fn dataset_readiness(
    state: &CoreState,
    instrument: String,
    period: String,
    from: Option<String>,
    to: Option<String>,
) -> Result<DatasetReadiness, String> {
    let from = parse_opt_date(from, "起始日期")?;
    let to = parse_opt_date(to, "结束日期")?;
    state
        .data()
        .readiness(&instrument, &period, from, to)
        .map_err(err)
}

/// 实时 tick 采集概览：一个交易日、一个合约一行。
pub fn tick_overview(state: &CoreState) -> Result<Vec<TickDayInfo>, String> {
    state.data().tick_overview().map_err(err)
}

/// 数据管理页的列表：覆盖统计、缺口与占用空间一次返回。
pub fn list_dataset_infos(state: &CoreState) -> Result<Vec<DatasetDetail>, String> {
    state.data().dataset_infos().map_err(err)
}

pub fn delete_dataset<H: DesktopHost>(
    host: &H,
    state: &CoreState,
    instrument: String,
    period: String,
) -> Result<DeleteReport, String> {
    let report = state
        .data()
        .delete_dataset(&instrument, &period)
        .map_err(err)?;
    broadcast(
        host,
        state,
        "delete_dataset",
        Some(format!("{instrument}/{period}")),
        Some(report.bars_removed),
    );
    Ok(report)
}

/// 按区间删除；`dry_run` 为 true 时只返回影响统计。
pub fn delete_dataset_range<H: DesktopHost>(
    host: &H,
    state: &CoreState,
    instrument: String,
    period: String,
    from: Option<String>,
    to: Option<String>,
    dry_run: Option<bool>,
) -> Result<DeleteReport, String> {
    let from = parse_opt_date(from, "起始日期")?;
    let to = parse_opt_date(to, "结束日期")?;
    let dry_run = dry_run.unwrap_or(false);
    let report = state
        .data()
        .delete_range(&instrument, &period, from, to, dry_run)
        .map_err(err)?;
    if !dry_run {
        broadcast(
            host,
            state,
            "delete_range",
            Some(format!("{instrument}/{period}")),
            Some(report.bars_removed),
        );
    }
    Ok(report)
}

/// 清空行情数据库；`scope` 取 `all` / `bars` / `ticks`，`dry_run` 只返回影响统计。
///
/// tick 由实时行情线程落盘，运行中清空会不断重生：直接拒绝并提示先停行情。
pub fn clear_all_data<H: DesktopHost>(
    host: &H,
    state: &CoreState,
    scope: Option<String>,
    dry_run: Option<bool>,
) -> Result<yixin_app::ClearReport, String> {
    let scope = scope.unwrap_or_else(|| "all".to_string());
    let dry_run = dry_run.unwrap_or(false);
    let normalized = scope.trim().to_ascii_lowercase();
    let touches_ticks = normalized.is_empty() || matches!(normalized.as_str(), "all" | "ticks");
    if !dry_run && touches_ticks {
        let running = state
            .md
            .lock()
            .map(|guard| guard.is_some())
            .map_err(|_| "行情状态锁损坏（锁中毒）".to_string())?;
        if running {
            return Err("实时行情正在采集 tick，请先停止行情订阅，或只清空 K 线数据".into());
        }
    }
    let report = state.hub.clear_data(&scope, dry_run).map_err(err)?;
    if !dry_run {
        broadcast(host, state, "clear_all", None, Some(report.bars));
    }
    Ok(report)
}

/// 导出数据集为 CSV / Parquet；`path` 缺省写入工作区 `output/export/`。
pub fn export_dataset(
    state: &CoreState,
    instrument: String,
    period: String,
    format: String,
    from: Option<String>,
    to: Option<String>,
    path: Option<String>,
) -> Result<ExportReport, String> {
    let from = parse_opt_date(from, "起始日期")?;
    let to = parse_opt_date(to, "结束日期")?;
    let path = path
        .filter(|p| !p.trim().is_empty())
        .map(std::path::PathBuf::from);
    state
        .data()
        .export_dataset(&instrument, &period, &format, from, to, path.as_deref())
        .map_err(err)
}

fn parse_opt_date(value: Option<String>, label: &str) -> Result<Option<chrono::NaiveDate>, String> {
    match value.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")
            .map(Some)
            .map_err(|e| format!("{label}格式应为 YYYY-MM-DD: {e}")),
        None => Ok(None),
    }
}

pub fn generate_mock(
    service: &DataService,
    control: &DataTaskControl,
    instrument: String,
    period: String,
    bars: usize,
    start: Option<String>,
    seed: Option<u64>,
) -> Result<DataResponse, String> {
    let start = match start.as_deref().filter(|s| !s.is_empty()) {
        Some(s) => Some(
            chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .map_err(|e| format!("起始日期格式应为 YYYY-MM-DD: {e}"))?,
        ),
        None => None,
    };
    control.check_cancel().map_err(err)?;
    control.progress(0, 1, format!("{instrument}/{period}"), 0);
    let report = service
        .generate_daily(&instrument, &period, bars, start, seed.unwrap_or(42))
        .map_err(err)?;
    control.progress(1, 1, report.dataset.clone(), 0);
    Ok(report)
}

pub fn import_csv(
    service: &DataService,
    control: &DataTaskControl,
    instrument: String,
    period: String,
    path: String,
) -> Result<DataResponse, String> {
    service
        .import_csv_with(&instrument, &period, Path::new(&path), Some(control))
        .map_err(err)
}

/// 批量导入 CSV：每个文件可来自不同数据集，跨数据集并行、同数据集串行。
///
/// 单个文件失败只记录在返回明细里，不中断其余文件；返回汇总报告。
pub fn import_csv_batch(
    service: &DataService,
    control: &DataTaskControl,
    items: Vec<CsvImportItem>,
) -> Result<BatchImportReport, String> {
    if items.is_empty() {
        return Err("没有选择要导入的 CSV 文件".into());
    }
    Ok(service.import_csv_batch(items, Some(control)))
}

pub fn import_history(
    service: &DataService,
    control: &DataTaskControl,
    instrument: String,
    period: String,
    source: String,
    start: Option<String>,
    end: Option<String>,
) -> Result<DataResponse, String> {
    let parse_date = |s: &Option<String>| -> Result<Option<chrono::NaiveDate>, String> {
        match s.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
            Some(v) => chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d")
                .map(Some)
                .map_err(|e| format!("日期格式应为 YYYY-MM-DD: {v}，{e}")),
            None => Ok(None),
        }
    };
    let start = parse_date(&start)?;
    let end = parse_date(&end)?;
    service
        .import_history_with(&instrument, &period, &source, start, end, Some(control))
        .map_err(err)
}

pub fn update_from_sina(
    service: &DataService,
    control: &DataTaskControl,
    instrument: String,
    period: String,
) -> Result<SinaUpdate, String> {
    control.check_cancel().map_err(err)?;
    control.progress(0, 1, format!("{instrument}/{period}"), 0);
    let report = service
        .update_from_sina(&instrument, &period)
        .map_err(err)?;
    control.progress(1, 1, format!("{instrument}/{period}"), 0);
    Ok(report)
}

pub fn list_contracts(
    state: &CoreState,
    exchange: String,
    product: String,
) -> Result<Vec<ContractRow>, String> {
    state
        .data()
        .list_contracts(&exchange, &product)
        .map_err(err)
}
