//! 基础命令组：应用信息、配置、品种、数据与行情。

pub mod config;
pub mod data;
pub mod info;
pub mod market;
pub mod md;
pub mod products;

pub use config::{load_config, save_config};
pub use data::{
    DataProgress, broadcast, cancel_data_task, clear_all_data, data_revision, dataset_readiness,
    delete_dataset, delete_dataset_range, export_dataset, finish_task, generate_mock, import_csv,
    import_csv_batch, import_history, list_contracts, list_dataset_infos, task_control,
    tick_overview, update_from_sina, validate_store_all,
};
pub use info::{
    AppInfo, OptionGreeks, app_info, instrument_spec, list_instruments, list_modules,
    option_greeks, runtime_metrics, system_health,
};
pub use market::{
    MarketBar, MarketQuote, MarketView, get_market, market_overview, normalize_instrument,
};
pub use md::{
    AccountInfo, MdBar, MdStatus, MdTick, PriceLevel, list_accounts, md_start, md_stop,
    md_subscribe, md_unsubscribe,
};
pub use products::{ProductInput, ProductView, list_products, save_product};

/// 基础命令组命令名，与产品壳的 `#[tauri::command]` 包装一一对应。
pub const COMMAND_NAMES: &[&str] = &[
    // info
    "app_info",
    "list_modules",
    "system_health",
    "runtime_metrics",
    "list_instruments",
    "instrument_spec",
    "option_greeks",
    // products
    "list_products",
    "save_product",
    // config
    "load_config",
    "save_config",
    // data
    "data_revision",
    "validate_store_all",
    "dataset_readiness",
    "tick_overview",
    "list_dataset_infos",
    "delete_dataset",
    "delete_dataset_range",
    "clear_all_data",
    "export_dataset",
    "generate_mock",
    "import_csv",
    "import_csv_batch",
    "import_history",
    "update_from_sina",
    "cancel_data_task",
    "list_contracts",
    // market
    "market_overview",
    "get_market",
    "normalize_instrument",
    // md（行情网关与账户）
    "list_accounts",
    "md_start",
    "md_stop",
    "md_subscribe",
    "md_unsubscribe",
];
