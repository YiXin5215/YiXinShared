//! 基础命令组：应用信息、配置、品种与行情。

pub mod config;
pub mod info;
pub mod market;
pub mod products;

pub use config::{load_config, save_config};
pub use info::{
    AppInfo, OptionGreeks, app_info, instrument_spec, list_instruments, list_modules,
    option_greeks, runtime_metrics, system_health,
};
pub use market::{
    MarketBar, MarketQuote, MarketView, get_market, market_overview, normalize_instrument,
};
pub use products::{ProductInput, ProductView, list_products, save_product};
