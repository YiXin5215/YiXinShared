//! 参数优化：网格搜索、随机搜索与 walk-forward。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use yixin_core::{Bar, Tick};
use yixin_engine::{
    AxisSensitivity, BacktestResult, FoldResult, FoldWindow, GaConfig, Metrics, OptResult,
    aggregate, run_genetic, run_genetic_opt, run_grid, run_grid_opt, run_random, run_random_opt,
    sensitivity, walk_forward_folds,
};

use super::backtest::BacktestService;
use yixin_app::dto::{OptimizeRequest, OptimizeResponse};
use yixin_app::error::{AppError, AppResult};

/* ------------------------------ 参数优化 ------------------------------ */

pub struct OptimizationService {
    backtest: BacktestService,
}

/// 优化用的数据切片：K 线或 tick，只加载一次、逐组合复用。
enum OptData {
    Bars(Vec<Bar>),
    Ticks(Vec<Tick>),
}

/// 优化任务的取消与进度控制。
///
/// 命令行层注入：引擎每开始一个参数组合就调用一次 `gate`——
/// 命中取消标志时直接返回错误，`run_*` 的 `filter_map` 会跳过该组合，
/// 从而在组合级别快速中止，无需等待已启动的回测。
pub struct OptimizeControl {
    pub cancel: Arc<AtomicBool>,
    pub done: Arc<AtomicUsize>,
    /// 进度回调：`(已完成, 总数)`，内部自行节流。
    pub report: Arc<dyn Fn(usize, usize) + Send + Sync>,
}

impl OptimizationService {
    pub fn new(backtest: BacktestService) -> Self {
        OptimizationService { backtest }
    }

    /// 便捷入口：不带取消/进度控制（测试与内部复用）。
    pub fn run(&self, req: &OptimizeRequest) -> AppResult<OptimizeResponse> {
        self.run_with(req, None)
    }

    /// 带取消与进度控制的入口：命令层注入控制句柄，引擎每跑一个组合回报一次。
    pub fn run_with(
        &self,
        req: &OptimizeRequest,
        control: Option<OptimizeControl>,
    ) -> AppResult<OptimizeResponse> {
        let started = std::time::Instant::now();
        let mode = req.mode.as_deref().unwrap_or("grid").to_ascii_lowercase();
        if !matches!(mode.as_str(), "grid" | "random" | "ga") {
            return Err(AppError::Invalid(format!(
                "不支持的优化方式: {mode}（可选 grid / random / ga）"
            )));
        }
        let samples = req.samples.unwrap_or(128).clamp(1, 20_000);
        let seed = req.seed.unwrap_or(42);
        let ga_config = GaConfig {
            population_size: req.population_size.unwrap_or(32).clamp(2, 1_000),
            generations: req.generations.unwrap_or(10).clamp(1, 500),
            crossover_rate: req.crossover_rate.unwrap_or(0.8),
            mutation_rate: req.mutation_rate.unwrap_or(0.1),
            seed,
            ..GaConfig::default()
        };
        // 折数：1 等价于旧的「一刀切 split」，>1 走多折滚动 walk-forward。
        let folds = req.folds.unwrap_or(1).max(1);
        // 优化只关心绩效指标：关闭蒙特卡洛，避免每个组合都做上千次重采样。
        let mut base = req.base.clone();
        base.monte_carlo = None;
        // 数据只加载一次：网格/随机里的每个组合复用同一份数据。
        // tick 模式没有 K 线数据集，跳过 K 线门禁，改为在读取后判空。
        let data = if base.is_tick() {
            let ticks = self.backtest.load_ticks(&base)?;
            if ticks.is_empty() {
                return Err(AppError::Invalid("没有可回测的 tick 数据".into()));
            }
            OptData::Ticks(ticks)
        } else {
            self.backtest.preflight(&base)?;
            OptData::Bars(self.backtest.load_bars(&base)?)
        };
        let combos = match mode.as_str() {
            "random" => samples,
            "ga" => ga_config.population_size * ga_config.generations,
            _ => req.grid.len(),
        };
        let svc = &self.backtest;
        // 取消/进度闸门：每个参数组合开始时检查一次；命中取消即返回错误，
        // 各 `run_*` 的 filter_map 会跳过该组合，从而在组合级别快速中止。
        let gate = || -> Result<(), yixin_engine::EngineError> {
            if let Some(c) = control.as_ref() {
                if c.cancel.load(Ordering::Relaxed) {
                    return Err(yixin_engine::EngineError::Internal("优化已取消".into()));
                }
                let done = c.done.fetch_add(1, Ordering::Relaxed) + 1;
                (c.report)(done, combos);
            }
            Ok(())
        };
        let results: Vec<OptResult> = match (data, req.split, mode.as_str()) {
            (OptData::Bars(bars), Some(split), m) => {
                let windows = fold_windows(bars.len(), split, folds, "根 bar")?;
                tracing::info!(
                    total = bars.len(),
                    split,
                    folds = windows.len(),
                    mode = m,
                    "启用 walk-forward：样本内首折 {} 根 / 共 {} 折",
                    windows[0].is_end,
                    windows.len()
                );
                let run = |params: &std::collections::HashMap<String, f64>| {
                    gate()?;
                    eval_folds(&windows, params, |a, b| {
                        svc.run_slice(&base, params, &bars[a..b])
                            .map(|r| r.metrics)
                            .map_err(|e| yixin_engine::EngineError::Internal(e.to_string()))
                    })
                };
                match m {
                    "random" => run_random_opt(&req.grid, samples, seed, run),
                    "ga" => run_genetic_opt(&req.grid, ga_config, run),
                    _ => run_grid_opt(&req.grid, run),
                }
            }
            (OptData::Ticks(ticks), Some(split), m) => {
                let windows = fold_windows(ticks.len(), split, folds, "个 tick")?;
                tracing::info!(
                    total = ticks.len(),
                    split,
                    folds = windows.len(),
                    mode = m,
                    "启用 walk-forward（tick）：样本内首折 {} 个 / 共 {} 折",
                    windows[0].is_end,
                    windows.len()
                );
                let run = |params: &std::collections::HashMap<String, f64>| {
                    gate()?;
                    eval_folds(&windows, params, |a, b| {
                        svc.run_slice_ticks(&base, params, &ticks[a..b])
                            .map(|r| r.metrics)
                            .map_err(|e| yixin_engine::EngineError::Internal(e.to_string()))
                    })
                };
                match m {
                    "random" => run_random_opt(&req.grid, samples, seed, run),
                    "ga" => run_genetic_opt(&req.grid, ga_config, run),
                    _ => run_grid_opt(&req.grid, run),
                }
            }
            (OptData::Bars(bars), None, m) => {
                // 复用已加载的切片，避免逐组合重新读盘。
                let run = |params: &std::collections::HashMap<String, f64>| {
                    gate()?;
                    svc.run_slice(&base, params, &bars)
                        .map(|r| r.metrics)
                        .map_err(|e| yixin_engine::EngineError::Internal(e.to_string()))
                };
                if m == "random" {
                    run_random(&req.grid, samples, seed, run)
                } else if m == "ga" {
                    run_genetic(&req.grid, ga_config, run)
                } else {
                    run_grid(&req.grid, run)
                }
            }
            (OptData::Ticks(ticks), None, m) => {
                let run = |params: &std::collections::HashMap<String, f64>| {
                    gate()?;
                    svc.run_slice_ticks(&base, params, &ticks)
                        .map(|r| r.metrics)
                        .map_err(|e| yixin_engine::EngineError::Internal(e.to_string()))
                };
                if m == "random" {
                    run_random(&req.grid, samples, seed, run)
                } else if m == "ga" {
                    run_genetic(&req.grid, ga_config, run)
                } else {
                    run_grid(&req.grid, run)
                }
            }
        };
        // 敏感性分析两种模式都输出：random 的采样点同样能按轴聚合。
        let sens: Vec<AxisSensitivity> = sensitivity(&results, &req.grid);
        Ok(OptimizeResponse {
            combos,
            results,
            elapsed_ms: started.elapsed().as_millis() as u64,
            sensitivity: (!sens.is_empty()).then_some(sens),
        })
    }
}

/// 校验并生成 walk-forward 折边界。
///
/// `folds == 1` 时保持旧的「一刀切」语义（首段样本内、其余样本外）；
/// `folds > 1` 走锚定多折，样本外等分剩余数据。
fn fold_windows(
    total: usize,
    split: f64,
    folds: usize,
    unit: &str,
) -> Result<Vec<FoldWindow>, AppError> {
    if !(0.05..=0.95).contains(&split) {
        return Err(AppError::Invalid(format!(
            "split 需在 0.05~0.95 之间，当前 {split}"
        )));
    }
    if total < 10 {
        return Err(AppError::Invalid(format!(
            "walk-forward 至少需要 10 {unit}，当前 {total}"
        )));
    }
    let windows = walk_forward_folds(total, split, folds);
    if windows.is_empty() {
        return Err(AppError::Invalid(format!(
            "数据量 {total} {unit} 不足以切出 {folds} 折，请减少折数或加大 split"
        )));
    }
    Ok(windows)
}

/// 按折跑一个参数组合：每折样本内/样本外各回测一次，再聚合成单条结果。
///
/// 单折时不填充 `folds` 明细，指标口径与旧的 walk-forward 完全一致；
/// 多折时 `metrics`/`oos_metrics` 是各折的聚合值，逐折明细放进 `folds`。
fn eval_folds<F>(
    windows: &[FoldWindow],
    params: &std::collections::HashMap<String, f64>,
    mut run: F,
) -> Result<OptResult, yixin_engine::EngineError>
where
    F: FnMut(usize, usize) -> Result<Metrics, yixin_engine::EngineError>,
{
    let mut folds = Vec::with_capacity(windows.len());
    for (i, w) in windows.iter().enumerate() {
        let is_metrics = run(w.is_start, w.is_end)?;
        let oos_metrics = run(w.oos_start, w.oos_end)?;
        folds.push(FoldResult {
            index: i,
            is_bars: w.is_end - w.is_start,
            oos_bars: w.oos_end - w.oos_start,
            metrics: is_metrics,
            oos_metrics,
        });
    }
    if folds.len() == 1 {
        let only = folds.remove(0);
        return Ok(OptResult {
            params: params.clone(),
            metrics: only.metrics,
            oos_metrics: Some(only.oos_metrics),
            folds: Vec::new(),
        });
    }
    let is_all: Vec<Metrics> = folds.iter().map(|f| f.metrics.clone()).collect();
    let oos_all: Vec<Metrics> = folds.iter().map(|f| f.oos_metrics.clone()).collect();
    Ok(OptResult {
        params: params.clone(),
        metrics: aggregate(&is_all),
        oos_metrics: Some(aggregate(&oos_all)),
        folds,
    })
}

/// 方便外部直接拿指标做对比。
pub fn metrics_of(result: &BacktestResult) -> &Metrics {
    &result.metrics
}
