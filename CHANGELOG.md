# 更新日志

共享层（YiXinShared）统一版本号；所有共享 crate 随仓库打同一个 tag，产品仓依赖锁同一 tag。

## 发布流程

1. 在 `main` 上完成改动并通过 `cargo test --workspace` 与 CI 门禁。
2. 更新本文件，按语义化版本提升 `[workspace.package] version`（0.x 破坏性变更升次版本号）。
3. `git tag vX.Y.Z`，推送到本地裸仓与远端（本地构建通过 `[patch]` 指向工作区源码，无需推送）。
4. 三个产品仓将 `yixin-*` 依赖的 `tag` 统一改为新 tag，并跑全量测试。

## [v0.5.0] - 2026-12-22

### 新增

- `yixin-app`：应用基础层新 crate（S3 第一步），上移工作区路径与产品档案
  （`AppPaths`、`AppPaths::with_profile`、`Product` 与 `discover_for_gui(Product)`，
  合并 Arbitrage 的档案隔离、Scope 的 `brand_root`/`tls_dir`）、CTP 流目录命名
  （`flow_tag`/`front_tag`）与 `AppError`/`AppResult`。
- 三产品 `crates/app` 改为 re-export 共享 `yixin-app` 的 `error`/`paths`/`flow` 模块，
  Trader/Arbitrage 的 `src-tauri` 改用共享 `flow_tag`。

## [v0.4.0] - 2026-12-22

### 新增

- `yixin-gateway-api`：上移 `TdGatewayApi` 抽象（9 个方法）、`GatewayRouter` 与 `gateway_router`
  构造器，供策略交易模块以 trait 依赖网关，不再直接绑定 `TdGateway`。

## [v0.3.0] - 2026-12-22

### 新增

- `yixin-engine`：以 Arbitrage 为超集合入 backtest / live / optimize / report / metrics / sim /
  stop / stats / monte_carlo / config，并补入 Trader 的 `compare.rs`、可取消进度回调
  （`EngineError::Cancelled`）、`live` 槽位 `last_error` 与 `bar_period`、`stop.rs`
  `deny_unknown_fields`。

### 变更

- 套利价差策略相关引擎测试迁至 `YiXinArbitrage/crates/arbitrage/tests/engine_spread.rs`，
  共享 crate 不再反向依赖产品 crate。

## [v0.2.0] - 2026-12-22

### 新增

- `yixin-risk`：以 Trader 为基线合并事前风控引擎（手数/持仓/频率/价格偏离/交易时段/日内亏损熔断），
  合并 Arbitrage 的 `MonitorLimits::default`；保留 `deny_unknown_fields`、`InstrumentStats`、
  `release_order`、`update_limits`、`note_cancel`、`release_cancel` 等 Trader 语义。

### 行为变更

- 配置中出现未知字段（拼错的键）由静默忽略变为反序列化报错。
- 被拒重复指令也计入频率统计。

## [v0.1.1] - 2026-12-18

### 变更

- 抽取共享基础设施（core / data / strategy / gateway-ctp）至本仓库，统一 `yixin-<name>` 命名。
