//! `#[tauri::command]` 薄包装生成宏。
//!
//! 展开代码里的 `crate::` 有意指向调用点（产品壳）的 crate，故关闭该风格检查。
#![allow(clippy::crate_in_macro_def)]
//!
//! 展开发生在产品 `src-tauri` 的命令模块内，调用点需提供：
//! - `crate::state::AppState`（本产品的状态包装，`Deref<Target = CoreState>`）；
//! - `crate::startup::Host`（`DesktopHost` 适配器）；
//! - `tauri` 直接依赖与 `yixin_core`/`yixin_data`/`yixin_engine`/`yixin_risk` 直接依赖。
//!
//! 产品专属命令（多账户会话、一带多、全局风控、套利价差预览等）仍留在产品壳手写。

/// 基础信息命令：应用信息、合约、期权希腊字母与系统健康。
#[macro_export]
macro_rules! base_info_commands {
    () => {
        pub(crate) use $crate::commands::base::{AppInfo, OptionGreeks};

        #[tauri::command]
        pub(crate) fn app_info(
            state: tauri::State<'_, crate::state::AppState>,
        ) -> $crate::commands::base::AppInfo {
            $crate::commands::base::app_info(state.core(), env!("CARGO_PKG_VERSION"))
        }

        #[tauri::command]
        pub(crate) fn list_modules(state: tauri::State<'_, crate::state::AppState>) -> Vec<String> {
            $crate::commands::base::list_modules(state.core())
        }

        #[tauri::command]
        pub(crate) fn list_instruments(
            state: tauri::State<'_, crate::state::AppState>,
        ) -> Vec<yixin_core::InstrumentSpec> {
            $crate::commands::base::list_instruments(state.core())
        }

        #[tauri::command]
        pub(crate) fn instrument_spec(
            state: tauri::State<'_, crate::state::AppState>,
            instrument: String,
        ) -> Option<yixin_core::InstrumentSpec> {
            $crate::commands::base::instrument_spec(state.core(), instrument)
        }

        #[tauri::command]
        pub(crate) fn option_greeks(
            state: tauri::State<'_, crate::state::AppState>,
            instrument: String,
            forward: f64,
            volatility: Option<f64>,
            risk_free_rate: Option<f64>,
            market_price: Option<f64>,
            as_of: Option<String>,
        ) -> Result<$crate::commands::base::OptionGreeks, String> {
            $crate::commands::base::option_greeks(
                state.core(),
                instrument,
                forward,
                volatility,
                risk_free_rate,
                market_price,
                as_of,
            )
        }

        #[tauri::command]
        pub(crate) fn system_health(
            state: tauri::State<'_, crate::state::AppState>,
        ) -> yixin_core::SystemHealth {
            $crate::commands::base::system_health(state.core())
        }

        #[tauri::command]
        pub(crate) fn runtime_metrics(
            state: tauri::State<'_, crate::state::AppState>,
        ) -> yixin_core::RuntimeMetrics {
            $crate::commands::base::runtime_metrics(state.core())
        }
    };
}

/// 品种信息命令。
#[macro_export]
macro_rules! base_products_commands {
    () => {
        pub(crate) use $crate::commands::base::{ProductInput, ProductView};

        #[tauri::command]
        pub(crate) fn list_products(
            state: tauri::State<'_, crate::state::AppState>,
        ) -> Result<Vec<$crate::commands::base::ProductView>, String> {
            $crate::commands::base::list_products(state.core())
        }

        #[tauri::command]
        pub(crate) fn save_product(
            state: tauri::State<'_, crate::state::AppState>,
            product: $crate::commands::base::ProductInput,
        ) -> Result<Vec<$crate::commands::base::ProductView>, String> {
            $crate::commands::base::save_product(state.core(), product)
        }
    };
}

/// 行情网关与账户命令。
#[macro_export]
macro_rules! base_md_commands {
    () => {
        #[tauri::command]
        pub(crate) fn list_accounts(
            state: tauri::State<'_, crate::state::AppState>,
        ) -> Vec<$crate::commands::base::AccountInfo> {
            $crate::commands::base::md::list_accounts(state.core())
        }

        #[tauri::command]
        pub(crate) fn md_start(
            app: tauri::AppHandle,
            state: tauri::State<'_, crate::state::AppState>,
            instrument: String,
            account: Option<String>,
        ) -> Result<(), String> {
            $crate::commands::base::md::md_start(
                crate::startup::Host(app),
                state.core(),
                instrument,
                account,
            )
        }

        #[tauri::command]
        pub(crate) fn md_stop(
            state: tauri::State<'_, crate::state::AppState>,
        ) -> Result<(), String> {
            $crate::commands::base::md::md_stop(state.core())
        }

        #[tauri::command]
        pub(crate) fn md_subscribe(
            app: tauri::AppHandle,
            state: tauri::State<'_, crate::state::AppState>,
            instrument: String,
            account: Option<String>,
        ) -> Result<(), String> {
            $crate::commands::base::md::md_subscribe(
                &crate::startup::Host(app),
                state.core(),
                instrument,
                account,
            )
        }

        #[tauri::command]
        pub(crate) fn md_unsubscribe(
            app: tauri::AppHandle,
            state: tauri::State<'_, crate::state::AppState>,
            instrument: String,
        ) -> Result<(), String> {
            $crate::commands::base::md::md_unsubscribe(
                &crate::startup::Host(app),
                state.core(),
                instrument,
            )
        }
    };
}

/// 行情概览、单合约行情与合约代码规范化。
#[macro_export]
macro_rules! base_market_commands {
    () => {
        pub(crate) use $crate::commands::base::{MarketQuote, MarketView};

        #[tauri::command]
        pub(crate) fn market_overview(
            state: tauri::State<'_, crate::state::AppState>,
        ) -> Result<Vec<$crate::commands::base::MarketQuote>, String> {
            $crate::commands::base::market_overview(state.core())
        }

        #[tauri::command]
        pub(crate) fn get_market(
            state: tauri::State<'_, crate::state::AppState>,
            instrument: String,
            period: String,
            limit: Option<usize>,
        ) -> Result<$crate::commands::base::MarketView, String> {
            $crate::commands::base::get_market(state.core(), instrument, period, limit)
        }

        #[tauri::command]
        pub(crate) fn normalize_instrument(instrument: String) -> Result<String, String> {
            $crate::commands::base::normalize_instrument(instrument)
        }
    };
}

/// 应用配置读写（无产品额外同步钩子的产品使用）。
#[macro_export]
macro_rules! base_config_commands {
    ($app:ident) => {
        #[tauri::command]
        pub(crate) fn load_config(
            state: tauri::State<'_, crate::state::AppState>,
        ) -> $app::AppConfig {
            $crate::commands::base::load_config(state.core())
        }

        #[tauri::command]
        pub(crate) fn save_config(
            state: tauri::State<'_, crate::state::AppState>,
            config: $app::AppConfig,
        ) -> Result<(), String> {
            $crate::commands::base::save_config(state.core(), config)
        }
    };
}

/// 数据集管理、导入导出、模拟生成与取消后台任务。
#[macro_export]
macro_rules! base_data_commands {
    ($app:ident) => {
        use tauri::async_runtime::spawn_blocking;
        use tauri::{AppHandle, State};

        use $crate::commands::base::data;

        use crate::startup::Host;
        use crate::state::AppState;

        #[tauri::command]
        pub(crate) fn data_revision(state: State<'_, AppState>) -> u64 {
            data::data_revision(state.core())
        }

        #[tauri::command]
        pub(crate) async fn validate_store_all(
            app: AppHandle,
            state: State<'_, AppState>,
            limit: Option<usize>,
        ) -> Result<$app::StoreQualityReport, String> {
            let host = Host(app);
            let service = state.data();
            let control = data::task_control(&host, "validate");
            let inner = control.clone();
            let result = spawn_blocking(move || data::validate_store_all(&service, limit, &inner))
                .await
                .map_err(|e| format!("巡检线程异常: {e}"))?;
            data::finish_task(&control);
            result
        }

        #[tauri::command]
        pub(crate) fn dataset_readiness(
            state: State<'_, AppState>,
            instrument: String,
            period: String,
            from: Option<String>,
            to: Option<String>,
        ) -> Result<$app::DatasetReadiness, String> {
            data::dataset_readiness(state.core(), instrument, period, from, to)
        }

        #[tauri::command]
        pub(crate) fn tick_overview(
            state: State<'_, AppState>,
        ) -> Result<Vec<$app::TickDayInfo>, String> {
            data::tick_overview(state.core())
        }

        #[tauri::command]
        pub(crate) fn list_dataset_infos(
            state: State<'_, AppState>,
        ) -> Result<Vec<$app::DatasetDetail>, String> {
            data::list_dataset_infos(state.core())
        }

        #[tauri::command]
        pub(crate) fn delete_dataset(
            app: AppHandle,
            state: State<'_, AppState>,
            instrument: String,
            period: String,
        ) -> Result<$app::DeleteReport, String> {
            data::delete_dataset(&Host(app), state.core(), instrument, period)
        }

        #[tauri::command]
        pub(crate) fn delete_dataset_range(
            app: AppHandle,
            state: State<'_, AppState>,
            instrument: String,
            period: String,
            from: Option<String>,
            to: Option<String>,
            dry_run: Option<bool>,
        ) -> Result<$app::DeleteReport, String> {
            data::delete_dataset_range(
                &Host(app),
                state.core(),
                instrument,
                period,
                from,
                to,
                dry_run,
            )
        }

        #[tauri::command]
        pub(crate) fn clear_all_data(
            app: AppHandle,
            state: State<'_, AppState>,
            scope: Option<String>,
            dry_run: Option<bool>,
        ) -> Result<$app::ClearReport, String> {
            data::clear_all_data(&Host(app), state.core(), scope, dry_run)
        }

        #[tauri::command]
        pub(crate) fn export_dataset(
            state: State<'_, AppState>,
            instrument: String,
            period: String,
            format: String,
            from: Option<String>,
            to: Option<String>,
            path: Option<String>,
        ) -> Result<$app::ExportReport, String> {
            data::export_dataset(state.core(), instrument, period, format, from, to, path)
        }

        #[tauri::command]
        pub(crate) async fn generate_mock(
            app: AppHandle,
            state: State<'_, AppState>,
            instrument: String,
            period: String,
            bars: usize,
            start: Option<String>,
            seed: Option<u64>,
        ) -> Result<$app::DataResponse, String> {
            let host = Host(app);
            let service = state.data();
            let control = data::task_control(&host, "generate");
            let inner = control.clone();
            let result = spawn_blocking(move || {
                data::generate_mock(&service, &inner, instrument, period, bars, start, seed)
            })
            .await
            .map_err(|e| format!("生成线程异常: {e}"))?;
            data::finish_task(&control);
            let report = result?;
            data::broadcast(
                &host,
                state.core(),
                "generate",
                Some(report.dataset.clone()),
                Some(report.bars),
            );
            Ok(report)
        }

        #[tauri::command]
        pub(crate) async fn import_csv(
            app: AppHandle,
            state: State<'_, AppState>,
            instrument: String,
            period: String,
            path: String,
        ) -> Result<$app::DataResponse, String> {
            let host = Host(app);
            let service = state.data();
            let control = data::task_control(&host, "import_csv");
            let inner = control.clone();
            let result = spawn_blocking(move || {
                data::import_csv(&service, &inner, instrument, period, path)
            })
            .await
            .map_err(|e| format!("导入线程异常: {e}"))?;
            data::finish_task(&control);
            let report = result?;
            data::broadcast(
                &host,
                state.core(),
                "import_csv",
                Some(report.dataset.clone()),
                Some(report.bars),
            );
            Ok(report)
        }

        #[tauri::command]
        pub(crate) async fn import_csv_batch(
            app: AppHandle,
            state: State<'_, AppState>,
            items: Vec<$app::dto::CsvImportItem>,
        ) -> Result<$app::dto::BatchImportReport, String> {
            let host = Host(app);
            let service = state.data();
            let control = data::task_control(&host, "import_csv_batch");
            let inner = control.clone();
            let result = spawn_blocking(move || data::import_csv_batch(&service, &inner, items))
                .await
                .map_err(|e| format!("批量导入线程异常: {e}"))?;
            data::finish_task(&control);
            let result = result?;
            if result.succeeded > 0 {
                data::broadcast(
                    &host,
                    state.core(),
                    "import_csv_batch",
                    None,
                    Some(result.bars),
                );
            }
            Ok(result)
        }

        #[tauri::command]
        pub(crate) async fn import_history(
            app: AppHandle,
            state: State<'_, AppState>,
            instrument: String,
            period: String,
            source: String,
            start: Option<String>,
            end: Option<String>,
        ) -> Result<$app::DataResponse, String> {
            let host = Host(app);
            let service = state.data();
            let control = data::task_control(&host, "import_history");
            let inner = control.clone();
            let result = spawn_blocking(move || {
                data::import_history(&service, &inner, instrument, period, source, start, end)
            })
            .await
            .map_err(|e| format!("在线导入线程异常: {e}"))?;
            data::finish_task(&control);
            let report = result?;
            data::broadcast(
                &host,
                state.core(),
                "import_history",
                Some(report.dataset.clone()),
                Some(report.bars),
            );
            Ok(report)
        }

        #[tauri::command]
        pub(crate) async fn update_from_sina(
            app: AppHandle,
            state: State<'_, AppState>,
            instrument: String,
            period: String,
        ) -> Result<$app::SinaUpdate, String> {
            let host = Host(app);
            let service = state.data();
            let control = data::task_control(&host, "update");
            let inner = control.clone();
            let result = spawn_blocking(move || {
                data::update_from_sina(&service, &inner, instrument, period)
            })
            .await
            .map_err(|e| format!("更新线程异常: {e}"))?;
            data::finish_task(&control);
            let report = result?;
            data::broadcast(
                &host,
                state.core(),
                "update",
                Some(report.dataset.clone()),
                Some(report.added),
            );
            Ok(report)
        }

        #[tauri::command]
        pub(crate) fn cancel_data_task() {
            data::cancel_data_task();
        }

        #[tauri::command]
        pub(crate) fn list_contracts(
            state: State<'_, AppState>,
            exchange: String,
            product: String,
        ) -> Result<Vec<$app::ContractRow>, String> {
            data::list_contracts(state.core(), exchange, product)
        }
    };
}

/// 交易归档与合规日志命令。
#[macro_export]
macro_rules! st_compliance_commands {
    ($stmod:ident) => {
        #[tauri::command]
        pub(crate) fn journal_index(
            state: tauri::State<'_, crate::state::AppState>,
        ) -> Result<Vec<$stmod::JournalArchive>, String> {
            $crate::commands::strategy_trading::compliance::journal_index(state.core())
        }

        #[tauri::command]
        pub(crate) fn trade_journal(
            state: tauri::State<'_, crate::state::AppState>,
            account: String,
            day: String,
            limit: Option<usize>,
        ) -> Result<Vec<yixin_core::Trade>, String> {
            $crate::commands::strategy_trading::compliance::trade_journal(
                state.core(),
                account,
                day,
                limit,
            )
        }

        #[tauri::command]
        pub(crate) fn order_journal(
            state: tauri::State<'_, crate::state::AppState>,
            account: String,
            day: String,
            limit: Option<usize>,
        ) -> Result<Vec<$stmod::OrderEvent>, String> {
            $crate::commands::strategy_trading::compliance::order_journal(
                state.core(),
                account,
                day,
                limit,
            )
        }

        #[tauri::command]
        pub(crate) fn trade_journal_export(
            state: tauri::State<'_, crate::state::AppState>,
            account: String,
            day: String,
        ) -> Result<String, String> {
            $crate::commands::strategy_trading::compliance::trade_journal_export(
                state.core(),
                account,
                day,
            )
        }

        #[tauri::command]
        pub(crate) fn order_journal_export(
            state: tauri::State<'_, crate::state::AppState>,
            account: String,
            day: String,
        ) -> Result<String, String> {
            $crate::commands::strategy_trading::compliance::order_journal_export(
                state.core(),
                account,
                day,
            )
        }

        #[tauri::command]
        pub(crate) fn compliance_index(
            state: tauri::State<'_, crate::state::AppState>,
        ) -> Result<Vec<$stmod::JournalArchive>, String> {
            $crate::commands::strategy_trading::compliance::compliance_index(state.core())
        }

        #[tauri::command]
        pub(crate) fn compliance_day(
            state: tauri::State<'_, crate::state::AppState>,
            account: String,
            day: String,
            limit: Option<usize>,
        ) -> Result<Vec<$stmod::ComplianceEntry>, String> {
            $crate::commands::strategy_trading::compliance::compliance_day(
                state.core(),
                account,
                day,
                limit,
            )
        }

        #[tauri::command]
        pub(crate) fn compliance_export(
            state: tauri::State<'_, crate::state::AppState>,
            account: String,
            day: String,
        ) -> Result<String, String> {
            $crate::commands::strategy_trading::compliance::compliance_export(
                state.core(),
                account,
                day,
            )
        }
    };
}

/// 单会话产品的下单、撤改单、平仓、算法单、急停与持仓快照命令。
#[macro_export]
macro_rules! st_orders_commands {
    ($stmod:ident) => {
        pub(crate) use $crate::commands::strategy_trading::{CloseReport, ManualOrder};

        #[tauri::command]
        pub(crate) fn place_order(
            state: tauri::State<'_, crate::state::AppState>,
            order: $crate::commands::strategy_trading::ManualOrder,
        ) -> Result<Option<u64>, String> {
            $crate::commands::strategy_trading::place_order(state.core(), state.core(), order, None)
        }

        #[tauri::command]
        pub(crate) fn spawn_algo(
            state: tauri::State<'_, crate::state::AppState>,
            req: yixin_engine::AlgoRequest,
        ) -> Result<u64, String> {
            $crate::commands::strategy_trading::spawn_algo(state.core(), req, None)
        }

        #[tauri::command]
        pub(crate) fn cancel_algo(
            state: tauri::State<'_, crate::state::AppState>,
            algo_id: u64,
        ) -> Result<(), String> {
            $crate::commands::strategy_trading::cancel_algo(state.core(), algo_id, None)
        }

        #[tauri::command]
        pub(crate) fn resume_algo(
            state: tauri::State<'_, crate::state::AppState>,
            algo_id: u64,
        ) -> Result<(), String> {
            $crate::commands::strategy_trading::resume_algo(state.core(), algo_id, None)
        }

        #[tauri::command]
        pub(crate) fn portfolio_var(
            state: tauri::State<'_, crate::state::AppState>,
        ) -> Result<yixin_risk::PortfolioVar, String> {
            $crate::commands::strategy_trading::portfolio_var(state.core(), state.core(), None)
        }

        #[tauri::command]
        pub(crate) fn cancel_order(
            state: tauri::State<'_, crate::state::AppState>,
            order_id: u64,
        ) -> Result<(), String> {
            $crate::commands::strategy_trading::cancel_order(state.core(), order_id, None)
        }

        #[tauri::command]
        pub(crate) fn modify_order(
            state: tauri::State<'_, crate::state::AppState>,
            order_id: u64,
            instrument: String,
            price: f64,
        ) -> Result<Option<u64>, String> {
            $crate::commands::strategy_trading::modify_order(
                state.core(),
                state.core(),
                order_id,
                instrument,
                price,
                None,
            )
        }

        #[tauri::command]
        pub(crate) fn emergency_stop(
            state: tauri::State<'_, crate::state::AppState>,
            reason: Option<String>,
        ) -> Result<String, String> {
            $crate::commands::strategy_trading::emergency_stop(state.core(), reason, None)
        }

        #[tauri::command]
        pub(crate) fn resume_trading(
            state: tauri::State<'_, crate::state::AppState>,
        ) -> Result<bool, String> {
            $crate::commands::strategy_trading::resume_trading(state.core(), None)
        }

        #[tauri::command]
        pub(crate) fn cancel_batch(
            state: tauri::State<'_, crate::state::AppState>,
            scope: yixin_engine::CancelScope,
        ) -> Result<yixin_engine::BatchCancelReport, String> {
            $crate::commands::strategy_trading::cancel_batch(state.core(), scope, None)
        }

        #[tauri::command]
        pub(crate) fn close_position(
            state: tauri::State<'_, crate::state::AppState>,
            instrument: Option<String>,
            side: Option<String>,
            qty: Option<i64>,
            offset: Option<String>,
            combo: Option<String>,
        ) -> Result<$crate::commands::strategy_trading::CloseReport, String> {
            $crate::commands::strategy_trading::close_position(
                state.core(),
                instrument,
                side,
                qty,
                offset,
                combo,
                None,
            )
        }

        #[tauri::command]
        pub(crate) fn set_position_stop(
            state: tauri::State<'_, crate::state::AppState>,
            instrument: String,
            side: String,
            stop_loss_ticks: i64,
            take_profit_ticks: i64,
            trailing_ticks: i64,
        ) -> Result<(), String> {
            $crate::commands::strategy_trading::set_position_stop(
                state.core(),
                instrument,
                side,
                stop_loss_ticks,
                take_profit_ticks,
                trailing_ticks,
                None,
            )
        }

        #[tauri::command]
        pub(crate) fn latest_position_snapshot(
            state: tauri::State<'_, crate::state::AppState>,
            account: String,
        ) -> Result<Option<$stmod::StoredPositionSnapshot>, String> {
            $crate::commands::strategy_trading::latest_position_snapshot(state.core(), account)
        }

        #[tauri::command]
        pub(crate) fn list_position_snapshots(
            state: tauri::State<'_, crate::state::AppState>,
            account: String,
            limit: Option<usize>,
        ) -> Result<Vec<$stmod::StoredPositionSnapshot>, String> {
            $crate::commands::strategy_trading::list_position_snapshots(
                state.core(),
                account,
                limit,
            )
        }
    };
}

/// 多账户产品的下单、撤改单、平仓、算法单、急停与持仓快照命令。
///
/// 与单会话版本的差异：每个命令追加 `account: Option<String>`，会话经
/// `TradingSessions` 按账户路由；同时重导出 `aligned_price` 供群组命令复用。
#[macro_export]
macro_rules! st_orders_account_commands {
    ($stmod:ident) => {
        pub(crate) use $crate::commands::strategy_trading::orders::aligned_price;
        pub(crate) use $crate::commands::strategy_trading::{CloseReport, ManualOrder};

        #[tauri::command]
        pub(crate) fn place_order(
            state: tauri::State<'_, crate::state::AppState>,
            order: $crate::commands::strategy_trading::ManualOrder,
            account: Option<String>,
        ) -> Result<Option<u64>, String> {
            $crate::commands::strategy_trading::place_order(state.core(), &*state, order, account)
        }

        #[tauri::command]
        pub(crate) fn spawn_algo(
            state: tauri::State<'_, crate::state::AppState>,
            req: yixin_engine::AlgoRequest,
            account: Option<String>,
        ) -> Result<u64, String> {
            $crate::commands::strategy_trading::spawn_algo(&*state, req, account)
        }

        #[tauri::command]
        pub(crate) fn cancel_algo(
            state: tauri::State<'_, crate::state::AppState>,
            algo_id: u64,
            account: Option<String>,
        ) -> Result<(), String> {
            $crate::commands::strategy_trading::cancel_algo(&*state, algo_id, account)
        }

        #[tauri::command]
        pub(crate) fn resume_algo(
            state: tauri::State<'_, crate::state::AppState>,
            algo_id: u64,
            account: Option<String>,
        ) -> Result<(), String> {
            $crate::commands::strategy_trading::resume_algo(&*state, algo_id, account)
        }

        #[tauri::command]
        pub(crate) fn portfolio_var(
            state: tauri::State<'_, crate::state::AppState>,
            account: Option<String>,
        ) -> Result<yixin_risk::PortfolioVar, String> {
            $crate::commands::strategy_trading::portfolio_var(state.core(), &*state, account)
        }

        #[tauri::command]
        pub(crate) fn cancel_order(
            state: tauri::State<'_, crate::state::AppState>,
            order_id: u64,
            account: Option<String>,
        ) -> Result<(), String> {
            $crate::commands::strategy_trading::cancel_order(&*state, order_id, account)
        }

        #[tauri::command]
        pub(crate) fn modify_order(
            state: tauri::State<'_, crate::state::AppState>,
            order_id: u64,
            instrument: String,
            price: f64,
            account: Option<String>,
        ) -> Result<Option<u64>, String> {
            $crate::commands::strategy_trading::modify_order(
                state.core(),
                &*state,
                order_id,
                instrument,
                price,
                account,
            )
        }

        #[tauri::command]
        pub(crate) fn emergency_stop(
            state: tauri::State<'_, crate::state::AppState>,
            reason: Option<String>,
            account: Option<String>,
        ) -> Result<String, String> {
            $crate::commands::strategy_trading::emergency_stop(&*state, reason, account)
        }

        #[tauri::command]
        pub(crate) fn resume_trading(
            state: tauri::State<'_, crate::state::AppState>,
            account: Option<String>,
        ) -> Result<bool, String> {
            $crate::commands::strategy_trading::resume_trading(&*state, account)
        }

        #[tauri::command]
        pub(crate) fn cancel_batch(
            state: tauri::State<'_, crate::state::AppState>,
            scope: yixin_engine::CancelScope,
            account: Option<String>,
        ) -> Result<yixin_engine::BatchCancelReport, String> {
            $crate::commands::strategy_trading::cancel_batch(&*state, scope, account)
        }

        #[tauri::command]
        pub(crate) fn close_position(
            state: tauri::State<'_, crate::state::AppState>,
            instrument: Option<String>,
            side: Option<String>,
            qty: Option<i64>,
            offset: Option<String>,
            combo: Option<String>,
            account: Option<String>,
        ) -> Result<$crate::commands::strategy_trading::CloseReport, String> {
            $crate::commands::strategy_trading::close_position(
                &*state, instrument, side, qty, offset, combo, account,
            )
        }

        #[tauri::command]
        pub(crate) fn set_position_stop(
            state: tauri::State<'_, crate::state::AppState>,
            instrument: String,
            side: String,
            stop_loss_ticks: i64,
            take_profit_ticks: i64,
            trailing_ticks: i64,
            account: Option<String>,
        ) -> Result<(), String> {
            $crate::commands::strategy_trading::set_position_stop(
                &*state,
                instrument,
                side,
                stop_loss_ticks,
                take_profit_ticks,
                trailing_ticks,
                account,
            )
        }

        #[tauri::command]
        pub(crate) fn latest_position_snapshot(
            state: tauri::State<'_, crate::state::AppState>,
            account: String,
        ) -> Result<Option<$stmod::StoredPositionSnapshot>, String> {
            $crate::commands::strategy_trading::latest_position_snapshot(state.core(), account)
        }

        #[tauri::command]
        pub(crate) fn list_position_snapshots(
            state: tauri::State<'_, crate::state::AppState>,
            account: String,
            limit: Option<usize>,
        ) -> Result<Vec<$stmod::StoredPositionSnapshot>, String> {
            $crate::commands::strategy_trading::list_position_snapshots(
                state.core(),
                account,
                limit,
            )
        }
    };
}

/// 数据质检命令（两端共用）。
#[macro_export]
macro_rules! st_check_quality_command {
    () => {
        #[tauri::command(async)]
        pub(crate) fn check_quality(
            state: tauri::State<'_, crate::state::AppState>,
            instrument: String,
            period: String,
        ) -> Result<yixin_data::QualityReport, String> {
            $crate::commands::strategy_trading::strategy::check_quality(
                state.core(),
                instrument,
                period,
            )
        }
    };
}

/// 策略端专属的策略源码、参数声明与版本管理命令（`strategy` 特性启用）。
#[macro_export]
macro_rules! st_cta_strategy_commands {
    ($app:ident) => {
        #[cfg(feature = "strategy")]
        #[tauri::command]
        pub(crate) fn list_strategies(
            state: tauri::State<'_, crate::state::AppState>,
        ) -> Result<Vec<$app::StrategyInfo>, String> {
            $crate::commands::strategy_trading::strategy::list_strategies(state.core())
        }

        #[cfg(feature = "strategy")]
        #[tauri::command]
        pub(crate) fn strategy_param_defaults(
            state: tauri::State<'_, crate::state::AppState>,
            name: String,
        ) -> Result<std::collections::HashMap<String, f64>, String> {
            $crate::commands::strategy_trading::strategy::param_defaults(state.core(), name)
        }

        #[cfg(feature = "strategy")]
        #[tauri::command]
        pub(crate) fn strategy_param_schema(
            state: tauri::State<'_, crate::state::AppState>,
            name: String,
        ) -> Result<Vec<$app::ScriptParamSpec>, String> {
            $crate::commands::strategy_trading::strategy::param_schema(state.core(), name)
        }

        #[cfg(feature = "strategy")]
        #[tauri::command]
        pub(crate) fn read_strategy(
            state: tauri::State<'_, crate::state::AppState>,
            name: String,
        ) -> Result<String, String> {
            $crate::commands::strategy_trading::strategy::read_strategy(state.core(), name)
        }

        #[cfg(feature = "strategy")]
        #[tauri::command]
        pub(crate) fn save_strategy(
            state: tauri::State<'_, crate::state::AppState>,
            name: String,
            source: String,
        ) -> Result<$app::StrategyVersion, String> {
            $crate::commands::strategy_trading::strategy::save_strategy(state.core(), name, source)
        }
    };
}

/// 策略端回测、优化、报告导出与取消（`strategy` 特性启用源码回测与优化）。
#[macro_export]
macro_rules! st_backtest_cta_commands {
    ($app:ident) => {
        use tauri::State;

        use $crate::DesktopHost;
        use $crate::commands::strategy_trading as st;

        use crate::startup::Host;
        use crate::state::AppState;

        #[tauri::command]
        pub(crate) async fn run_backtest(
            app: tauri::AppHandle,
            state: State<'_, AppState>,
            req: $app::BacktestRequest,
        ) -> Result<yixin_engine::BacktestResult, String> {
            let host = Host(app);
            let service = state.backtest();
            let cancel = state.backtest_cancel.clone();

            tauri::async_runtime::spawn_blocking(move || {
                st::run_backtest(&service, &cancel, &req, |progress| {
                    host.emit_event("backtest-progress", progress);
                })
            })
            .await
            .map_err(|e| format!("回测任务异常结束: {e}"))?
        }

        #[cfg(feature = "strategy")]
        #[tauri::command]
        pub(crate) async fn run_backtest_source(
            app: tauri::AppHandle,
            state: State<'_, AppState>,
            req: $app::BacktestRequest,
            source: String,
        ) -> Result<yixin_engine::BacktestResult, String> {
            let host = Host(app);
            let service = state.backtest();
            let cancel = state.backtest_cancel.clone();

            tauri::async_runtime::spawn_blocking(move || {
                st::run_backtest_source(&service, &cancel, &req, &source, |progress| {
                    host.emit_event("backtest-progress", progress);
                })
            })
            .await
            .map_err(|e| format!("回测任务异常结束: {e}"))?
        }

        #[tauri::command]
        pub(crate) fn cancel_backtest(state: State<'_, AppState>) {
            st::cancel_backtest(state.core());
        }

        #[cfg(feature = "strategy")]
        #[tauri::command]
        pub(crate) async fn run_optimize(
            state: State<'_, AppState>,
            req: $app::OptimizeRequest,
        ) -> Result<$app::OptimizeResponse, String> {
            let service = state.backtest();

            tauri::async_runtime::spawn_blocking(move || st::run_optimize(service, &req))
                .await
                .map_err(|e| format!("优化任务异常结束: {e}"))?
        }

        #[tauri::command]
        pub(crate) async fn export_report(
            state: State<'_, AppState>,
            req: $app::BacktestRequest,
            path: Option<String>,
        ) -> Result<String, String> {
            let service = state.backtest();
            tauri::async_runtime::spawn_blocking(move || st::export_report(service, &req, path))
                .await
                .map_err(|e| format!("报告导出异常结束: {e}"))?
        }
    };
}
