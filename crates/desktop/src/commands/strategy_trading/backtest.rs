//! 回测与优化命令业务逻辑：参数运行、临时源码回测与报告导出。

use std::sync::atomic::{AtomicBool, Ordering};

use yixin_app::{BacktestRequest, OptimizeRequest, OptimizeResponse};
use yixin_engine::{BacktestResult, Progress};
use yixin_strategy_trading::{BacktestService, OptimizationService};

use crate::{CoreState, err};

/// 执行回测：进度回调交给调用方转发，取消标志置位后引擎在下一进度点返回取消。
pub fn run_backtest<F: FnMut(&Progress)>(
    service: &BacktestService,
    cancel: &AtomicBool,
    req: &BacktestRequest,
    mut on_progress: F,
) -> Result<BacktestResult, String> {
    cancel.store(false, Ordering::SeqCst);
    service
        .run_with_progress(req, &mut |progress| {
            on_progress(&progress);
            !cancel.load(Ordering::SeqCst)
        })
        .map_err(err)
}

/// 用编辑器里的内容临时回测（一键回测）：源码不落盘，语法错误原样回传。
pub fn run_backtest_source<F: FnMut(&Progress)>(
    service: &BacktestService,
    cancel: &AtomicBool,
    req: &BacktestRequest,
    source: &str,
    mut on_progress: F,
) -> Result<BacktestResult, String> {
    cancel.store(false, Ordering::SeqCst);
    service
        .run_source(
            req,
            source,
            Some(&mut |progress| {
                on_progress(&progress);
                !cancel.load(Ordering::SeqCst)
            }),
        )
        .map_err(err)
}

/// 请求中止正在运行的回测：引擎在下一个进度回调点返回取消。
pub fn cancel_backtest(state: &CoreState) {
    state.backtest_cancel.store(true, Ordering::SeqCst);
}

/// 参数优化：网格/随机/GA 并行扫描。
pub fn run_optimize(
    backtest: BacktestService,
    req: &OptimizeRequest,
) -> Result<OptimizeResponse, String> {
    OptimizationService::new(backtest).run(req).map_err(err)
}

/// 导出回测 HTML 报告；`path` 为空时写入工作区 `output/`。
pub fn export_report(
    backtest: BacktestService,
    req: &BacktestRequest,
    path: Option<String>,
) -> Result<String, String> {
    let out = path
        .filter(|p| !p.trim().is_empty())
        .map(std::path::PathBuf::from);
    backtest
        .export_report(req, out)
        .map(|p| p.display().to_string())
        .map_err(err)
}
