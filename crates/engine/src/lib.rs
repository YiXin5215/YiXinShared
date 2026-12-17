//! 交易引擎内核：回测与实盘共用的账户簿、撮合、本地算法单。
//!
//! 三条验收红线：
//! 1. 信号在 T 根收盘产生，成交必须在 T+1 开盘之后（不允许未来函数）；
//! 2. 盈亏/手续费/保证金全部按 tick 整数与分整数计算；
//! 3. 回测与实盘共用同一套账户、风控、策略接口。

pub mod account_book;
pub mod algos;
pub mod errors;
pub mod matcher;
pub mod specs;

pub use account_book::AccountBook;
pub use algos::{
    ActiveAlgo, AlgoBook, AlgoKind, AlgoRequest, AlgoSnapshot, AlgoStatus, AlgoView, next_twap_at,
    pov_slice_qty, twap_slice_qty,
};
pub use errors::{EngineError, Result};
pub use matcher::{MatchOutcome, PendingOrder};
pub use specs::SimpleSpecs;
