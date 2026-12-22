//! 全局核心状态：三端共用的路径、配置、数据中枢、行情网关与交易会话槽位。

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use chrono::NaiveDateTime;
use yixin_app::modules::StrategyFactoryRegistry;
use yixin_app::{
    AppConfig, AppPaths, DataHub, DataService, Product, SessionRequest, load_calendar,
};
use yixin_core::{RuntimeCounters, Timeframe, TradingCalendar};
use yixin_data::InstrumentSpecs;
use yixin_engine::LiveConfig;
use yixin_gateway_ctp::MdGateway;
use yixin_strategy_trading::{BacktestService, StrategyService, TradingService};

pub struct CoreState {
    pub paths: AppPaths,
    /// 所属产品：决定路径档案、品牌信息与实盘风控口径。
    pub product: Product,
    /// 策略工厂注册表：回测与实盘共用同一份模块装配结果。
    pub registry: Arc<StrategyFactoryRegistry>,
    pub config: Mutex<AppConfig>,
    /// 全局数据中枢：统一数据服务、修订号与配置/规格热更新。
    pub hub: Arc<DataHub>,
    pub trading: Arc<Mutex<Option<TradingService>>>,
    /// 停止标志：模拟盘回放线程与 CTP 交易会话共用。
    pub trading_stop: Arc<AtomicBool>,
    /// 已启动的 CTP 行情网关（同一时间只允许一个订阅）。
    pub md: Mutex<Option<MdGateway>>,
    pub md_stop: Arc<AtomicBool>,
    /// 运行指标：引擎、行情线程与数据层共用同一组原子计数器。
    pub counters: Arc<RuntimeCounters>,
    /// 回测取消标志：进度回调每约 1% 检查一次，置位后引擎立即返回取消错误。
    pub backtest_cancel: Arc<AtomicBool>,
    /// 最近一条行情 tick 的本地接收时刻：系统自检的「最新 tick 距今秒数」。
    pub last_tick_at: Arc<Mutex<Option<NaiveDateTime>>>,
    /// 启动配置解析错误：文件缺失回落默认值是设计行为，解析/IO 失败则记在这里。
    ///
    /// 回落默认配置后按默认保证金与手续费算账等同于静默错账，因此这个值
    /// 非空时启动交易会话会被直接拒绝，必须先修正配置文件并重启。
    config_error: Option<String>,
}

impl CoreState {
    pub fn new(product: Product, registry: Arc<StrategyFactoryRegistry>) -> Self {
        let paths = AppPaths::discover_for_gui(product);
        let _ = paths.ensure_dirs();
        // 文件缺失回落默认/内置表是设计行为；只有解析与 IO 错误才算启动配置错误。
        let mut config_errors: Vec<String> = Vec::new();
        let config = match AppConfig::load_or_default(paths.app_config_file()) {
            Ok(config) => config,
            Err(e) => {
                config_errors.push(format!("app.toml 解析失败：{e}"));
                AppConfig::default()
            }
        };
        let calendar = match load_calendar(paths.calendar_file()) {
            Ok(calendar) => calendar,
            Err(e) => {
                config_errors.push(format!("trading_calendar.toml 解析失败：{e}"));
                TradingCalendar::default()
            }
        };
        let specs = match InstrumentSpecs::load_or_builtin(paths.config_file("instruments.toml")) {
            Ok(specs) => specs,
            Err(e) => {
                config_errors.push(format!("instruments.toml 解析失败：{e}"));
                InstrumentSpecs::new()
            }
        };
        let config_error = if config_errors.is_empty() {
            None
        } else {
            let joined = config_errors.join("；");
            tracing::error!(error = %joined, "启动配置解析失败，已回落默认值，交易会话将被拒绝启动");
            Some(joined)
        };
        let specs = Arc::new(specs);
        let hub = Arc::new(DataHub::with_calendar(
            paths.clone(),
            &config,
            specs.clone(),
            calendar.clone(),
        ));
        // 运行指标注册全局：`BarStore` 写盘耗时等数据层埋点从这里取。
        let counters = Arc::new(RuntimeCounters::new());
        yixin_core::install_global(counters.clone());
        CoreState {
            paths,
            product,
            registry,
            config: Mutex::new(config),
            hub,
            trading: Arc::new(Mutex::new(None)),
            trading_stop: Arc::new(AtomicBool::new(false)),
            md: Mutex::new(None),
            md_stop: Arc::new(AtomicBool::new(false)),
            counters,
            backtest_cancel: Arc::new(AtomicBool::new(false)),
            last_tick_at: Arc::new(Mutex::new(None)),
            config_error,
        }
    }

    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    pub fn product(&self) -> Product {
        self.product
    }

    /// 启动配置解析错误（无错误时为 `None`）：交易会话启动前必须检查。
    pub fn config_error(&self) -> Option<&str> {
        self.config_error.as_deref()
    }

    /// 合约规格：与数据中枢同源，热替换只需写 Hub。
    pub fn specs(&self) -> Arc<InstrumentSpecs> {
        self.hub.specs()
    }

    /// 交易日历：与数据中枢同源，避免两处各存一份。
    pub fn calendar(&self) -> TradingCalendar {
        self.hub.calendar()
    }

    pub fn config(&self) -> AppConfig {
        self.config.lock().map(|c| c.clone()).unwrap_or_default()
    }

    pub fn data(&self) -> DataService {
        self.hub.data()
    }

    pub fn backtest(&self) -> BacktestService {
        BacktestService::with_calendar(
            self.paths.clone(),
            self.specs(),
            self.config(),
            self.calendar(),
        )
        .with_registry(self.registry.clone())
    }

    /// 策略源码服务：仅策略端（CTA）使用。
    pub fn strategies(&self) -> StrategyService {
        StrategyService::new(self.paths.clone())
    }

    /// 品种规格写盘后热替换内存表，避免重启才能生效。
    pub fn reload_specs(&self) -> Result<(), String> {
        let path = self.paths.config_file("instruments.toml");
        let reloaded =
            Arc::new(InstrumentSpecs::load_or_builtin(&path).map_err(|e| e.to_string())?);
        self.hub.replace_specs(reloaded);
        Ok(())
    }

    /// 配置保存后同步到数据中枢（数据根目录、读缓存与 tick 落盘目标），避免改配置要重启。
    pub fn apply_config(&self, config: &AppConfig) {
        if let Ok(mut guard) = self.config.lock() {
            *guard = config.clone();
        }
        self.hub.apply_config(config);
    }

    /// 会话启动的资金/滑点与驱动周期：映射逻辑在 `yixin_app::live_config`，壳层只传状态。
    pub fn live_config_session(
        &self,
        req: &SessionRequest,
        bar_period: Timeframe,
        account: Option<&str>,
    ) -> LiveConfig {
        yixin_app::live_config(
            &self.config(),
            &self.paths,
            &self.calendar(),
            &self.counters,
            req.initial_balance,
            req.slippage_ticks,
            bar_period,
            account,
            self.product,
        )
    }

    pub fn trading_ref(&self) -> Result<std::sync::MutexGuard<'_, Option<TradingService>>, String> {
        self.trading
            .lock()
            .map_err(|_| "交易服务状态损坏（锁中毒）".to_string())
    }
}
