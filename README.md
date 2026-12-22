# YiXinShared

YiXin 量化各产品仓（YiXinTrader / YiXinArbitrage / YiXinScope / YiXinFactor）共用的 Rust 基建 crate。

| crate | 内容 |
| --- | --- |
| `yixin-core` | 领域模型：合约、价格/金额整数刻度、Bar/Tick、订单、成交、持仓、事件 |
| `yixin-strategy` | Strategy trait、StrategyCtx、原生策略、Rhai 脚本宿主与指标库 |
| `yixin-data` | 数据层：Parquet 行情读写、合约规格表、主力连续拼接、tick 落盘、质量校验 |
| `yixin-engine` | 交易引擎内核：账户簿、撮合、本地算法单与引擎错误类型 |
| `yixin-gateway-ctp` | CTP 行情/交易网关（`ctp` feature 门控，依赖私有 CTP SDK） |
| `yixin-gateway-api` | 网关抽象 trait 与路由 |
| `yixin-risk` | 事前风控引擎与日内熔断 |
| `yixin-app` | 应用基础层：配置、DTO 契约、数据服务与模块注册 |
| `yixin-strategy-trading` | 策略交易业务服务、会话生命周期与持久化 |
| `yixin-desktop` | 桌面壳共享核心：命令逻辑、状态与生命周期 |
| `yixin-cli` | 命令行共享内核：数据/回测/优化/策略/回放子命令与上下文（产品用 flatten 嵌入） |

`ui/` 目录是共享前端层 `@yixin/ui`（组件、hooks、API 与格式化），由各产品仓通过
`scripts/sync-shared.mjs` 同步到 `ui/src/shared`。共享 UI 自带独立门禁（`@yixin/ui-types`
用占位声明替代）：`cd ui && npm ci && npm test && npm run typecheck`。

## 引用方式

产品仓以 git 依赖 + 版本 tag 引用（发布形态），全部 `yixin-*` 必须锁定同一个 tag，
避免同一 crate 被解析出两份导致类型不兼容。

```toml
# 产品仓 Cargo.toml
[workspace.dependencies]
yixin-core = { git = "https://github.com/YiXin5215/YiXinShared.git", tag = "v0.22.1" }
```

本地开发不改清单，各产品仓用不入库的 `.cargo/config.toml` 把远端源替换到本地裸仓同名 tag：

```toml
# 产品仓 .cargo/config.toml（已 gitignore）
[source.shared-origin]
git = "https://github.com/YiXin5215/YiXinShared.git"
tag = "v0.22.1"
replace-with = "local-shared"

[source.local-shared]
git = "file:///D:/Project/YiXinShared.git"
tag = "v0.22.1"
```

修改共享层并打新 tag 后，用同步脚本一次更新产品仓的全部版本锚点（根与 `src-tauri` 的
`Cargo.toml`/`Cargo.lock`、`ci.yml` 共享仓 `ref`、本地 `.cargo/config.toml`），`--check`
只校验不改写：

```bash
node scripts/sync-release.mjs --tag vX.Y.Z
node scripts/sync-release.mjs --tag vX.Y.Z --check
```

## 约定

- 共享 crate 命名统一 `yixin-<name>`，不带产品前缀；产品侧 crate 保留 `yixin-<产品>-<模块>`。
- 回测/实盘一致性相关行为（`account_book`、`matcher`）必须由本仓测试覆盖。
- 许可证：AGPL-3.0-or-later。
