//! 应用基础层：工作区路径与产品档案、CTP 流目录命名、应用错误类型。
//!
//! 这一层不含 Tauri/HTTP 依赖；配置、DTO、数据服务与模块注册仍随各产品上移
//! 逐步并入本 crate。

pub mod error;
pub mod flow;
pub mod paths;

pub use error::{AppError, AppResult};
pub use flow::{flow_tag, front_tag};
pub use paths::{AppPaths, Product};
