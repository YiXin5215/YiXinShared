//! 工作区路径约定。所有读写都走这里，避免各处硬编码相对路径。

use std::path::{Path, PathBuf};

/// 产品档案：决定品牌数据目录与运行产物的隔离目录名。
///
/// 套利交易端与策略交易端共用同一份行情数据与合约/日历配置，但账户配置、
/// 委托/持仓流水、CTP 流目录等运行产物必须按产品隔离；Scope 使用自己的品牌目录，
/// 并兼容从上游 `YiXinTrader` 目录升级的装机数据。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Product {
    Trader,
    Arbitrage,
    Scope,
}

impl Product {
    /// 运行产物隔离用的档案名；`None` 表示沿用默认目录（策略交易端 / Scope）。
    pub fn profile(self) -> Option<&'static str> {
        match self {
            Product::Arbitrage => Some("arbitrage"),
            Product::Trader | Product::Scope => None,
        }
    }

    /// CLI 二进制名：审计提示等文案里指向对应产品的命令行入口。
    pub fn binary_name(self) -> &'static str {
        match self {
            Product::Trader => "yixin-trader",
            Product::Arbitrage => "yixin-arbitrage",
            Product::Scope => "yixin-scope",
        }
    }

    /// 品牌目录：Trader / Arbitrage 共用 `YiXinTrader`；Scope 默认 `YiXinScope`，
    /// 若上游旧目录 `YiXinTrader` 已存在而新目录尚未创建，则沿用旧目录，
    /// 保证从上游升级的装机数据仍能读出。
    fn brand_dir(self, base: &Path) -> PathBuf {
        match self {
            Product::Trader | Product::Arbitrage => base.join("YiXinTrader"),
            Product::Scope => {
                let current = base.join("YiXinScope");
                let legacy = base.join("YiXinTrader");
                if !current.exists() && legacy.is_dir() {
                    legacy
                } else {
                    current
                }
            }
        }
    }

    /// 安装形态下的共享数据根：Windows 用 `%LOCALAPPDATA%`，其余平台用 XDG/HOME。
    fn shared_root(self) -> PathBuf {
        if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
            return self.brand_dir(Path::new(&dir));
        }
        if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
            return self.brand_dir(Path::new(&dir));
        }
        if let Some(home) = std::env::var_os("HOME") {
            return self.brand_dir(&PathBuf::from(home).join(".local").join("share"));
        }
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("yixin-data")
    }
}

/// 应用数据根目录：`config/`、`data/`、`strategies/`、`runs/`、`logs/` 都在其下。
#[derive(Debug, Clone)]
pub struct AppPaths {
    root: PathBuf,
    /// 产品档案：套利交易端用它隔离账户配置与运行产物；策略交易端 / Scope 为 `None`。
    profile: Option<String>,
    /// 所属产品：仅用于日志/提示文案，不影响路径隔离。
    product: Product,
}

impl AppPaths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        AppPaths {
            root: root.into(),
            profile: None,
            product: Product::Trader,
        }
    }

    /// 以产品档案隔离配置与运行产物，同时保留共享的行情数据目录。
    pub fn with_profile(mut self, profile: Option<&str>) -> Self {
        self.profile = profile.map(str::to_owned);
        self
    }

    /// 标记所属产品，供共享服务生成对应产品的命令提示。
    pub fn with_product(mut self, product: Product) -> Self {
        self.product = product;
        self
    }

    /// 所属产品。
    pub fn product(&self) -> Product {
        self.product
    }

    /// 产品档案名；`None` 表示沿用默认目录。
    pub fn profile(&self) -> Option<&str> {
        self.profile.as_deref()
    }

    /// 产品级目录：`base/<profile>`；无档案时保持原路径。
    fn scoped(&self, base: PathBuf) -> PathBuf {
        match &self.profile {
            Some(profile) => base.join(profile),
            None => base,
        }
    }

    /// 依次尝试：环境变量 `YIXIN_ROOT` → 当前目录及其上级（工作区根）
    /// → 可执行文件所在目录及其上级 → 当前目录。
    ///
    /// 注意：`tauri dev` 会把进程工作目录设为 `src-tauri/`，若只判断「当前目录含 `config/`」
    /// 就会在 `src-tauri/` 下另建一份空 `config/` 与 `data/`，表现为「原有数据丢失」。
    pub fn discover() -> Self {
        if let Ok(root) = std::env::var("YIXIN_ROOT") {
            return AppPaths::new(root);
        }
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        if let Some(root) = Self::find_workspace_root(&cwd) {
            return AppPaths::new(root);
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                if let Some(root) = Self::find_workspace_root(dir) {
                    return AppPaths::new(root);
                }
                if dir.join("config").is_dir() {
                    return AppPaths::new(dir.to_path_buf());
                }
            }
        }
        if cwd.join("config").is_dir() {
            return AppPaths::new(cwd);
        }
        AppPaths::new(cwd)
    }

    /// GUI 产品根目录：同源的多个产品共用同一份 `data/` 与合约/日历配置，
    /// 账户等运行产物按产品档案隔离。
    ///
    /// 与 [`Self::discover`] 的区别仅在安装形态：源码工作区仍用仓库根；
    /// 安装包首次启动时落到系统共享数据目录，避免多个产品各自下载一份行情。
    pub fn discover_for_gui(product: Product) -> Self {
        let profile = product.profile();
        if let Ok(root) = std::env::var("YIXIN_ROOT") {
            return AppPaths::new(root)
                .with_profile(profile)
                .with_product(product);
        }
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        if let Some(root) = Self::find_workspace_root(&cwd) {
            return AppPaths::new(root)
                .with_profile(profile)
                .with_product(product);
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                if let Some(root) = Self::find_workspace_root(dir) {
                    return AppPaths::new(root)
                        .with_profile(profile)
                        .with_product(product);
                }
                if dir.join("config").is_dir() {
                    return AppPaths::new(dir.to_path_buf())
                        .with_profile(profile)
                        .with_product(product);
                }
            }
        }
        if cwd.join("config").is_dir() {
            return AppPaths::new(cwd)
                .with_profile(profile)
                .with_product(product);
        }
        AppPaths::new(product.shared_root())
            .with_profile(profile)
            .with_product(product)
    }

    /// 工作区根判定：同时存在 `crates/` 与 `config/app.toml`，
    /// 避免把 `src-tauri/`（编译后也会生成 `config/`）误认成数据根。
    fn find_workspace_root(start: &Path) -> Option<PathBuf> {
        start
            .ancestors()
            .find(|dir| {
                dir.join("crates").is_dir() && dir.join("config").join("app.toml").is_file()
            })
            .map(Path::to_path_buf)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn config_dir(&self) -> PathBuf {
        self.root.join("config")
    }

    /// 数据根目录（BarStore 内部会再拼 `bars/`）。
    pub fn data_dir(&self) -> PathBuf {
        self.root.join("data")
    }

    pub fn bars_dir(&self) -> PathBuf {
        self.data_dir().join("bars")
    }

    pub fn ticks_dir(&self) -> PathBuf {
        self.data_dir().join("ticks")
    }

    /// 订单流水：套利端落到 `data/orders/<profile>/`，与策略端隔离。
    pub fn orders_dir(&self) -> PathBuf {
        self.scoped(self.data_dir().join("orders"))
    }

    /// 持仓快照目录：`data/positions/<账户>/`。
    pub fn positions_dir(&self) -> PathBuf {
        self.scoped(self.data_dir().join("positions"))
    }

    /// CTP 流文件目录：同一账户在两个产品同时登录时不能共用，按档案隔离。
    pub fn flow_dir(&self) -> PathBuf {
        self.scoped(self.root.join("flow"))
    }

    /// 控制通道证书目录：`config/tls/`。
    ///
    /// 与配置放在一起，备份配置时顺带把证书一起带走；证书是机器身份的
    /// 一部分，不该跟着数据目录被随手清掉。
    pub fn tls_dir(&self) -> PathBuf {
        self.config_dir().join("tls")
    }

    pub fn strategies_dir(&self) -> PathBuf {
        self.scoped(self.root.join("strategies"))
    }

    pub fn runs_dir(&self) -> PathBuf {
        self.scoped(self.root.join("runs"))
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.scoped(self.root.join("logs"))
    }

    /// 回测报告等导出产物。
    pub fn output_dir(&self) -> PathBuf {
        self.scoped(self.root.join("output"))
    }

    /// 共享配置文件：合约、日历等两个产品共用。
    pub fn config_file(&self, name: &str) -> PathBuf {
        self.config_dir().join(name)
    }

    /// 产品账户配置：策略端 `app.toml`，套利端 `app.arbitrage.toml`。
    pub fn app_config_file(&self) -> PathBuf {
        match &self.profile {
            Some(profile) => self.config_file(&format!("app.{profile}.toml")),
            None => self.config_file("app.toml"),
        }
    }

    /// 交易日历文件（节假日 / 休市日列表）。
    pub fn calendar_file(&self) -> PathBuf {
        self.config_dir().join("trading_calendar.toml")
    }

    /// 策略文件：`name` 可带或不带 `.rhai`。
    pub fn strategy_file(&self, name: &str) -> PathBuf {
        if name.ends_with(".rhai") {
            self.strategies_dir().join(name)
        } else {
            self.strategies_dir().join(format!("{name}.rhai"))
        }
    }

    /// 策略版本目录：`versions/<name>/`，保存每次保存的源码快照。
    pub fn strategy_versions_dir(&self, name: &str) -> PathBuf {
        self.scoped(self.root.join("versions")).join(name)
    }

    /// 确保可写目录存在。
    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        for dir in [
            self.config_dir(),
            self.bars_dir(),
            self.ticks_dir(),
            self.orders_dir(),
            self.positions_dir(),
            self.strategies_dir(),
            self.runs_dir(),
            self.logs_dir(),
            self.output_dir(),
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_profile_keeps_default_dirs() {
        let paths = AppPaths::new("root");
        assert_eq!(paths.profile(), None);
        assert_eq!(
            paths.app_config_file(),
            PathBuf::from("root/config/app.toml")
        );
        assert_eq!(paths.orders_dir(), PathBuf::from("root/data/orders"));
        assert_eq!(paths.flow_dir(), PathBuf::from("root/flow"));
        assert_eq!(
            paths.strategy_versions_dir("s"),
            PathBuf::from("root/versions/s")
        );
    }

    #[test]
    fn profile_scopes_runtime_artifacts_but_shares_market_data() {
        let paths = AppPaths::new("root").with_profile(Product::Arbitrage.profile());
        assert_eq!(paths.profile(), Some("arbitrage"));
        assert_eq!(
            paths.app_config_file(),
            PathBuf::from("root/config/app.arbitrage.toml")
        );
        assert_eq!(
            paths.orders_dir(),
            PathBuf::from("root/data/orders/arbitrage")
        );
        assert_eq!(
            paths.positions_dir(),
            PathBuf::from("root/data/positions/arbitrage")
        );
        assert_eq!(paths.flow_dir(), PathBuf::from("root/flow/arbitrage"));
        assert_eq!(paths.logs_dir(), PathBuf::from("root/logs/arbitrage"));
        assert_eq!(
            paths.strategy_versions_dir("s"),
            PathBuf::from("root/versions/arbitrage/s")
        );
        // 行情数据与合约/日历配置不隔离
        assert_eq!(paths.bars_dir(), PathBuf::from("root/data/bars"));
        assert_eq!(
            paths.calendar_file(),
            PathBuf::from("root/config/trading_calendar.toml")
        );
    }

    #[test]
    fn tls_dir_lives_under_config() {
        let paths = AppPaths::new("root");
        assert_eq!(paths.tls_dir(), PathBuf::from("root/config/tls"));
    }

    #[test]
    fn product_profiles() {
        assert_eq!(Product::Trader.profile(), None);
        assert_eq!(Product::Arbitrage.profile(), Some("arbitrage"));
        assert_eq!(Product::Scope.profile(), None);
    }

    #[test]
    fn scope_brand_dir_keeps_legacy_upgrade_data() {
        let base = tempfile::tempdir().unwrap();
        // 新目录不存在、旧目录存在：沿用旧目录
        std::fs::create_dir_all(base.path().join("YiXinTrader")).unwrap();
        assert_eq!(
            Product::Scope.brand_dir(base.path()),
            base.path().join("YiXinTrader")
        );
        // 新目录存在：即便旧目录仍在也使用新目录
        std::fs::create_dir_all(base.path().join("YiXinScope")).unwrap();
        assert_eq!(
            Product::Scope.brand_dir(base.path()),
            base.path().join("YiXinScope")
        );
    }

    #[test]
    fn brand_dir_by_product() {
        let base = tempfile::tempdir().unwrap();
        assert_eq!(
            Product::Trader.brand_dir(base.path()),
            base.path().join("YiXinTrader")
        );
        assert_eq!(
            Product::Arbitrage.brand_dir(base.path()),
            base.path().join("YiXinTrader")
        );
        // 没有任何旧目录时 Scope 用新品牌目录（不论旧目录是否存在）
        assert_eq!(
            Product::Scope.brand_dir(base.path()),
            base.path().join("YiXinScope")
        );
    }
}
