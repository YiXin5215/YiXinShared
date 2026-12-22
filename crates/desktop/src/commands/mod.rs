//! 命令业务逻辑（不依赖 tauri）：产品壳只做 `#[tauri::command]` 包装。

mod macros;

pub mod base;
pub mod strategy_trading;

pub use base::{config, data, info, market, md, products};

/// 生成基础与策略交易核心命令的 Tauri 处理器。
///
/// 展开依赖调用点的同名 `#[tauri::command]` 包装，`$extra` 用于追加产品专属命令路径。
#[macro_export]
macro_rules! shared_handler {
    ($($extra:path),* $(,)?) => {
        tauri::generate_handler![
            // ---- 基础：信息 / 品种 / 配置 / 数据 / 行情 / 行情网关 ----
            app_info,
            list_modules,
            system_health,
            runtime_metrics,
            list_instruments,
            instrument_spec,
            option_greeks,
            list_products,
            save_product,
            load_config,
            save_config,
            data_revision,
            validate_store_all,
            dataset_readiness,
            tick_overview,
            list_dataset_infos,
            delete_dataset,
            delete_dataset_range,
            clear_all_data,
            export_dataset,
            generate_mock,
            import_csv,
            import_csv_batch,
            import_history,
            update_from_sina,
            cancel_data_task,
            list_contracts,
            market_overview,
            get_market,
            normalize_instrument,
            list_accounts,
            md_start,
            md_stop,
            md_subscribe,
            md_unsubscribe,
            // ---- 策略交易核心：数据质检 / 回测 / 实时交易 ----
            check_quality,
            run_backtest,
            export_report,
            start_paper,
            stop_trading,
            start_ctp_trading,
            trading_snapshot,
            trading_poll,
            reconcile_now,
            place_order,
            spawn_algo,
            cancel_algo,
            resume_algo,
            portfolio_var,
            cancel_order,
            cancel_batch,
            modify_order,
            emergency_stop,
            resume_trading,
            close_position,
            set_position_stop,
            journal_index,
            order_journal,
            trade_journal,
            order_journal_export,
            trade_journal_export,
            compliance_index,
            compliance_day,
            compliance_export,
            latest_position_snapshot,
            list_position_snapshots,
            $($extra),*
        ]
    };
}

/// 生成策略端专用（CTA）命令的 Tauri 处理器，`$extra` 用于追加产品专属命令路径。
#[macro_export]
macro_rules! cta_handler {
    ($($extra:path),* $(,)?) => {
        tauri::generate_handler![
            list_strategies,
            strategy_param_defaults,
            strategy_param_schema,
            read_strategy,
            save_strategy,
            run_backtest_source,
            run_optimize,
            strategy_instance_add,
            strategy_instance_add_source,
            strategy_instance_remove,
            strategy_instance_set_enabled,
            strategy_instance_reload,
            strategy_instance_set_params,
            saved_instance_specs,
            $($extra),*
        ]
    };
}
