//! 策略交易命令业务逻辑（不依赖 tauri）：回测、优化、交易归档、合规日志与策略源码。

pub mod backtest;
pub mod compliance;
pub mod instances;
pub mod orders;
pub mod session;
pub mod strategy;

pub use backtest::{
    cancel_backtest, export_report, run_backtest, run_backtest_source, run_optimize,
};
pub use compliance::{
    compliance_day, compliance_export, compliance_index, journal_index, order_journal,
    order_journal_export, trade_journal, trade_journal_export,
};
pub use instances::{
    persist_instances, restore_instances, saved_specs, session_instruments, strategy_instance_add,
    strategy_instance_add_source, strategy_instance_reload, strategy_instance_remove,
    strategy_instance_set_enabled, strategy_instance_set_params,
};
pub use orders::{
    CloseReport, ManualOrder, TradingSessions, cancel_algo, cancel_batch, cancel_order,
    close_position, emergency_stop, latest_position_snapshot, list_position_snapshots,
    modify_order, place_order, portfolio_var, resume_algo, resume_trading, set_position_stop,
    spawn_algo,
};
pub use session::{
    LiveSynthesis, STOP_WAIT, TradingPoll, TradingSnapshot, ensure_config_loaded, reconcile_now,
    start_ctp_trading, start_paper, stop_trading, trading_poll, trading_snapshot,
};
pub use strategy::{
    check_quality, list_strategies, param_defaults, param_schema, read_strategy, save_strategy,
};

/// 两端共用的策略交易核心命令名（数据质检、回测与实时交易）。
///
/// 产品壳再追加各自差异项（如 `cancel_backtest`、`run_backtest_source`、
/// 多账户群组与全局风控命令）。
pub const COMMON_COMMAND_NAMES: &[&str] = &[
    // strategy（数据质检两端共用）
    "check_quality",
    // backtest
    "run_backtest",
    "export_report",
    // trading
    "start_paper",
    "stop_trading",
    "start_ctp_trading",
    "trading_snapshot",
    "trading_poll",
    "reconcile_now",
    "place_order",
    "spawn_algo",
    "cancel_algo",
    "resume_algo",
    "portfolio_var",
    "cancel_order",
    "cancel_batch",
    "modify_order",
    "emergency_stop",
    "resume_trading",
    "close_position",
    "set_position_stop",
    "journal_index",
    "order_journal",
    "trade_journal",
    "order_journal_export",
    "trade_journal_export",
    "compliance_index",
    "compliance_day",
    "compliance_export",
    "latest_position_snapshot",
    "list_position_snapshots",
];

/// 仅策略端启用的 CTA 命令名（策略源码、参数优化与策略实例管理）。
///
/// Scope 另在壳侧追加 `strategy_template_apply`。
pub const CTA_COMMAND_NAMES: &[&str] = &[
    "list_strategies",
    "strategy_param_defaults",
    "strategy_param_schema",
    "read_strategy",
    "save_strategy",
    "run_backtest_source",
    "run_optimize",
    "strategy_instance_add",
    "strategy_instance_add_source",
    "strategy_instance_remove",
    "strategy_instance_set_enabled",
    "strategy_instance_reload",
    "strategy_instance_set_params",
    "saved_instance_specs",
];
