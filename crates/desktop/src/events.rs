//! 桌面事件负载定义。

use serde::Serialize;

/// 数据变更广播：导入/删除/更新成功后发送，前端据此刷新各页。
#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct DataChanged {
    /// 受影响的数据集 `<instrument>/<period>`；清理类操作可为空。
    pub dataset: Option<String>,
    /// 操作类型：`import_csv` / `import_history` / `update` /
    /// `generate` / `delete_dataset` / `delete_range` / `clear_all`。
    pub kind: String,
    /// 递增的数据修订号，前端可用它判断是否需要重新拉取。
    pub revision: u64,
    /// 本次写入/删除的 K 线数量。
    pub bars: Option<usize>,
}
