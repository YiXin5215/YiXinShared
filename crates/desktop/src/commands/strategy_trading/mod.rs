//! 策略交易命令业务逻辑（不依赖 tauri）：回测、优化、交易归档、合规日志与策略源码。

pub mod backtest;
pub mod compliance;
pub mod orders;
pub mod strategy;

pub use backtest::{
    cancel_backtest, export_report, run_backtest, run_backtest_source, run_optimize,
};
pub use compliance::{
    compliance_day, compliance_export, compliance_index, journal_index, order_journal,
    order_journal_export, trade_journal, trade_journal_export,
};
pub use orders::{
    CloseReport, ManualOrder, TradingSessions, cancel_algo, cancel_batch, cancel_order,
    close_position, emergency_stop, latest_position_snapshot, list_position_snapshots,
    modify_order, place_order, portfolio_var, resume_algo, resume_trading, set_position_stop,
    spawn_algo,
};
pub use strategy::{
    check_quality, list_strategies, param_defaults, param_schema, read_strategy, save_strategy,
};
