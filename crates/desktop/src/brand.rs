//! 产品品牌元信息：日志、生命周期记录与应用信息共用一份来源。

use yixin_app::Product;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Brand {
    /// 产品标识：`strategy` / `arbitrage`。
    pub id: &'static str,
    /// 产品显示名：策略交易 / 套利交易。
    pub name: &'static str,
    /// 生命周期日志里的启动文案。
    pub startup_detail: &'static str,
    /// 日志文件前缀。
    pub log_prefix: &'static str,
    /// 默认 tracing 过滤规则。
    pub log_filter: &'static str,
}

impl Brand {
    pub const fn for_product(product: Product) -> Self {
        match product {
            Product::Trader => Brand {
                id: "strategy",
                name: "策略交易",
                startup_detail: "YiXinTrader 启动",
                log_prefix: "yixin-trader.log",
                log_filter: "info,yixin_trader_desktop=debug,yixin_trader_app=debug",
            },
            Product::Arbitrage => Brand {
                id: "arbitrage",
                name: "套利交易",
                startup_detail: "YiXinArbitrage 启动",
                log_prefix: "yixin-arbitrage.log",
                log_filter: "info,yixin_arbitrage_desktop=debug,yixin_arbitrage_app=debug",
            },
            Product::Scope => Brand {
                id: "strategy",
                name: "策略交易",
                startup_detail: "YiXinScope 启动",
                log_prefix: "yixin-scope.log",
                log_filter: "info,yixin_scope_desktop=debug,yixin_scope_app=debug",
            },
        }
    }
}
