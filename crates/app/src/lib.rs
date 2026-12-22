//! 应用基础层：配置、DTO 契约、工作区路径与产品档案、CTP 流目录命名、应用错误类型。
//!
//! 这一层不含 Tauri/HTTP 依赖；数据服务与模块注册仍随各产品上移逐步并入本 crate。

pub mod config;
pub mod dto;
pub mod error;
pub mod fetch;
pub mod flow;
pub mod modules;
pub mod notify;
pub mod paths;
pub mod services;
pub mod strategy_params;

pub use config::{AccountConfig, AppConfig, NotifyConfig, live_config, load_calendar};
pub use dto::{
    BacktestRequest, BacktestSummary, BatchImportReport, ClearReport, ContractRow, CsvImportItem,
    DataResponse, DatasetDetail, DatasetQualitySummary, DatasetReadiness, DeleteReport,
    ExportReport, GroupChildOrder, GroupOrderState, GroupProgress, GroupResult, ImportFileResult,
    OptimizeRequest, OptimizeResponse, RejectSource, RejectedAccount, ScriptParamSpec,
    SessionRequest, SinaUpdate, SpreadLatest, SpreadPoint, SpreadPreview, SpreadPreviewRequest,
    StoreQualityReport, StrategyInfo, StrategyInstanceSpec, StrategyRef, StrategyVersion,
    TickDayInfo,
};
pub use error::{AppError, AppResult};
pub use flow::{flow_tag, front_tag};
pub use modules::{Module, StrategyFactory, StrategyFactoryRegistry};
pub use notify::WebhookNotifier;
pub use paths::{AppPaths, Product};
pub use services::{DataHub, DataService, DataTaskControl};
