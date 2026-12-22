//! 应用基础层：配置、DTO 契约、工作区路径与产品档案、CTP 流目录命名、应用错误类型。
//!
//! 这一层不含 Tauri/HTTP 依赖；数据服务与模块注册仍随各产品上移逐步并入本 crate。

pub mod config;
pub mod dto;
pub mod error;
pub mod flow;
pub mod paths;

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
pub use paths::{AppPaths, Product};
