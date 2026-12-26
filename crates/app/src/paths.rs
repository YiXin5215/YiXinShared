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

    /// 安装形态下的品牌根目录：Windows 用 `%LOCALAPPDATA%`，其余平台用 XDG/HOME。
    fn shared_root(self) -> PathBuf {
        self.brand_dir(&installed_base())
    }
}

/// 共享行情数据目录名：多个产品（Trader / Arbitrage / Scope）读写同一份
/// `bars/ticks/audit`，避免各自重复下载；`orders/positions` 等运行产物仍留在
/// 各自的产品根目录下，互不串账。
const SHARED_DATA_DIR: &str = "YiXinData";

/// 安装形态的系统数据基目录：Windows 用 `%LOCALAPPDATA%`，其余平台用 XDG/HOME。
fn installed_base() -> PathBuf {
    if let Some(dir) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(dir);
    }
    if let Some(dir) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(dir);
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".local").join("share");
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("yixin-data")
}

/// 源码工作区的共享行情目录：仓库根的兄弟目录
/// （`D:\Project\YiXinTrader` → `D:\Project\YiXinData`）。
fn shared_data_for_workspace(root: &Path) -> Option<PathBuf> {
    root.parent().map(|parent| parent.join(SHARED_DATA_DIR))
}

/// 安装形态的共享行情目录：`<系统数据目录>/YiXinData`。
///
/// 新目录尚未创建时兼容旧版单产品目录里的 `data/`（`YiXinTrader/data` 优先，
/// 其次 `YiXinScope/data`），保证升级后原有行情仍能读出。
fn shared_data_in_installed(base: &Path) -> PathBuf {
    let shared = base.join(SHARED_DATA_DIR);
    if shared.exists() {
        return shared;
    }
    for legacy in ["YiXinTrader", "YiXinScope"] {
        let old = base.join(legacy).join("data");
        if old.is_dir() {
            return old;
        }
    }
    shared
}

/// 应用数据根目录：`config/`、`data/`、`strategies/`、`runs/`、`logs/` 都在其下。
///
/// 其中 [`Self::data_dir`] 在源码工作区 / 安装形态下会指向跨产品共享的行情目录，
/// `orders/`、`positions/` 等账户运行产物则固定留在 `root/data/` 下。
#[derive(Debug, Clone)]
pub struct AppPaths {
    root: PathBuf,
    /// 行情数据根目录（bars / ticks / audit 都在其下）。
    data_root: PathBuf,
    /// 产品档案：套利交易端用它隔离账户配置与运行产物；策略交易端 / Scope 为 `None`。
    profile: Option<String>,
    /// 所属产品：仅用于日志/提示文案，不影响路径隔离。
    product: Product,
}

impl AppPaths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        let data_root = root.join("data");
        AppPaths {
            root,
            data_root,
            profile: None,
            product: Product::Trader,
        }
    }

    /// 覆盖行情数据根目录（共享目录），不影响 `orders/`、`positions/` 等本地运行产物。
    pub fn with_data_root(mut self, data_root: impl Into<PathBuf>) -> Self {
        self.data_root = data_root.into();
        self
    }

    /// 源码工作区根目录对应的路径：行情数据指向兄弟目录 `../YiXinData`。
    fn in_workspace(root: PathBuf, product: Product) -> Self {
        let data_root = shared_data_for_workspace(&root).unwrap_or_else(|| root.join("data"));
        AppPaths::new(root)
            .with_data_root(data_root)
            .with_profile(product.profile())
            .with_product(product)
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
            return Self::in_workspace(root, Product::Trader);
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                if let Some(root) = Self::find_workspace_root(dir) {
                    return Self::in_workspace(root, Product::Trader);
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

    /// GUI 产品根目录：同源的多个产品共用同一份共享行情数据与合约/日历配置，
    /// 账户等运行产物按产品档案隔离。
    ///
    /// 与 [`Self::discover`] 的区别仅在安装形态：源码工作区仍用仓库根；
    /// 安装包首次启动时落到系统共享目录，避免多个产品各自下载一份行情。
    pub fn discover_for_gui(product: Product) -> Self {
        let profile = product.profile();
        if let Ok(root) = std::env::var("YIXIN_ROOT") {
            return AppPaths::new(root)
                .with_profile(profile)
                .with_product(product);
        }
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        if let Some(root) = Self::find_workspace_root(&cwd) {
            return Self::in_workspace(root, product);
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                if let Some(root) = Self::find_workspace_root(dir) {
                    return Self::in_workspace(root, product);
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
            .with_data_root(shared_data_in_installed(&installed_base()))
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

    /// 共享行情数据根目录（BarStore 内部会再拼 `bars/`）。
    pub fn data_dir(&self) -> PathBuf {
        self.data_root.clone()
    }

    /// 产品本地数据目录：运行产物（`orders/`、`positions/`）固定落在
    /// `<root>/data`，不随共享行情目录漂移。
    fn local_data_dir(&self) -> PathBuf {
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
        self.scoped(self.local_data_dir().join("orders"))
    }

    /// 持仓快照目录：`data/positions/<账户>/`。
    pub fn positions_dir(&self) -> PathBuf {
        self.scoped(self.local_data_dir().join("positions"))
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

    #[test]
    fn shared_data_root_keeps_runtime_artifacts_local() {
        let paths = AppPaths::new("root").with_data_root("shared");
        assert_eq!(paths.data_dir(), PathBuf::from("shared"));
        assert_eq!(paths.bars_dir(), PathBuf::from("shared/bars"));
        assert_eq!(paths.ticks_dir(), PathBuf::from("shared/ticks"));
        assert_eq!(paths.orders_dir(), PathBuf::from("root/data/orders"));
        assert_eq!(paths.positions_dir(), PathBuf::from("root/data/positions"));
    }

    #[test]
    fn workspace_shared_data_lives_next_to_repo_root() {
        let base = tempfile::tempdir().unwrap();
        let repo = base.path().join("YiXinTrader");
        let paths = AppPaths::in_workspace(repo.clone(), Product::Scope);
        assert_eq!(paths.root(), repo.as_path());
        assert_eq!(paths.data_dir(), base.path().join("YiXinData"));
        assert_eq!(paths.bars_dir(), base.path().join("YiXinData/bars"));
        assert_eq!(paths.orders_dir(), repo.join("data/orders"));
        assert_eq!(paths.positions_dir(), repo.join("data/positions"));
        assert_eq!(paths.app_config_file(), repo.join("config/app.toml"));
    }

    #[test]
    fn workspace_arbitrage_shares_data_but_isolates_orders() {
        let base = tempfile::tempdir().unwrap();
        let repo = base.path().join("YiXinArbitrage");
        let paths = AppPaths::in_workspace(repo.clone(), Product::Arbitrage);
        assert_eq!(paths.data_dir(), base.path().join("YiXinData"));
        assert_eq!(paths.orders_dir(), repo.join("data/orders/arbitrage"));
        assert_eq!(
            paths.app_config_file(),
            repo.join("config/app.arbitrage.toml")
        );
    }

    #[test]
    fn installed_shared_data_prefers_new_dir_and_falls_back_to_legacy() {
        let base = tempfile::tempdir().unwrap();
        // 全空：首次安装落到系统目录下的 YiXinData
        assert_eq!(
            shared_data_in_installed(base.path()),
            base.path().join("YiXinData")
        );
        // 旧版只有 YiXinTrader/data：沿用旧目录，升级后行情不丢
        std::fs::create_dir_all(base.path().join("YiXinTrader/data")).unwrap();
        assert_eq!(
            shared_data_in_installed(base.path()),
            base.path().join("YiXinTrader/data")
        );
        // 新目录已建：优先新目录
        std::fs::create_dir_all(base.path().join("YiXinData")).unwrap();
        assert_eq!(
            shared_data_in_installed(base.path()),
            base.path().join("YiXinData")
        );
    }
}
