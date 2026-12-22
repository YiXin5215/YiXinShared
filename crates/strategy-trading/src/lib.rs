//! 策略交易模块：策略管理、回测、优化、回放，以及实盘交易与其配套日志/对账。
//!
//! 模块通过 [`StrategyTradingModule`] 向框架登记自己拥有的策略工厂
//! （`sma_cross` / `breakout` / `script`）；其他策略（如价差）由产品模块登记。
//!
//! # 共享边界（拆分预案）
//!
//! 当前三产品均同时使用研究侧与实盘侧，暂不拆分；新增模块前先归入一侧：
//! - 研究侧：`services`（回测/优化/回放/策略服务）、`equivalence`、`inline`；
//! - 实盘侧：`session`、`trading`、`close`、`compliance`、`reconcile`、
//!   `journal`、`order_journal`、`instance_store`、`position_store`；
//! - 两侧共用：`strategy_factory`（回测构建与实盘实例管理走同一注册表）。
//!
//! 若将来出现只需研究侧的产品，再按此边界加 feature 门控或拆分 crate。

pub mod close;
pub mod compliance;
pub mod equivalence;
pub mod inline;
pub mod instance_store;
pub mod journal;
pub mod order_journal;
pub mod position_store;
pub mod reconcile;
pub mod services;
pub mod session;
pub mod strategy_factory;
pub mod trading;

pub use close::close_legs;
pub use compliance::{ComplianceEntry, ComplianceJournal, ComplianceKind};
pub use equivalence::{
    EQUIVALENCE_FILE, EquivalenceRecord, ensure_allowed, has_passed, load_records, native_kind,
    record,
};
pub use inline::compile as compile_inline;
pub use instance_store::{load_instance_specs, save_instance_specs};
pub use journal::TradeJournal;
pub use order_journal::{JournalArchive, OrderEvent, OrderJournal, journal_index};
pub use position_store::{PositionStore, StoredPositionSnapshot};
pub use reconcile::{DiffKind, OrderDiff, PositionDiff, ReconcileReport, reconcile};
pub use services::{
    BacktestService, OptimizationService, OptimizeControl, ReplayPlan, ReplayService,
    StrategyService, TickReplayPlan, metrics_of,
};
pub use session::{SessionEvents, SessionSlot, spawn_replay, stop_and_wait};
pub use strategy_factory::StrategyTradingModule;
pub use trading::{TradingMode, TradingService, fetch_ctp_instruments};
