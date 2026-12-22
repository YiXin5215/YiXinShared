//! 桌面壳共享核心：不依赖 tauri 的状态、启动、生命周期与命令业务逻辑。
//!
//! 产品仓 `src-tauri` 只保留 `#[tauri::command]` 薄包装、`DesktopHost` 适配器与
//! 命令注册；真正的状态装配、启动线程与命令实现都在这里，避免三端复制漂移。

pub mod brand;
pub mod commands;
pub mod lifecycle;
pub mod startup;
pub mod state;

mod events;

pub use brand::Brand;
pub use events::DataChanged;
pub use state::CoreState;

/// 桌面事件出口：由产品壳为自身 `AppHandle` 提供薄适配器。
///
/// 共享 crate 不依赖 tauri，以静态分发抽象事件发送与状态访问；
/// 实现方只需把事件名与负载转给 `Emitter::emit`。
pub trait DesktopHost: Clone + Send + Sync + 'static {
    /// 共享核心状态（产品 `AppState` 内的 `CoreState`）。
    fn core(&self) -> &CoreState;

    /// 向前端发送事件；失败只记日志，不影响主流程。
    fn emit_event<T: serde::Serialize + Clone>(&self, event: &str, payload: &T);
}

/// 把 `Display` 错误转成命令层统一字符串。
pub fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// 把已合成的 1 分钟 K 线写入数据目录；并发保护在 [`yixin_data::BarStore`] 内部。
pub fn append_live_bar(store: &yixin_data::BarStore, bar: &yixin_core::Bar) {
    if let Err(e) = store.append(&bar.instrument, "1m", std::slice::from_ref(bar)) {
        // 落盘失败不能只落一条 warn：会话继续跑但数据静默断档，必须计数上报。
        if let Some(counters) = yixin_core::global_counters() {
            counters.inc_live_bar_write_failures();
        }
        tracing::warn!(error = %e, instrument = %bar.instrument, "tick 合成 K 线落盘失败");
    }
}
