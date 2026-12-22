//! 命令业务逻辑（不依赖 tauri）：产品壳只做 `#[tauri::command]` 包装。

pub mod base;
pub mod strategy_trading;

pub use base::{config, data, info, market, md, products};
