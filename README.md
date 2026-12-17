# YiXinShared

YiXin 量化各产品仓（YiXinTrader / YiXinArbitrage / YiXinScope）共用的 Rust 基建 crate。

| crate | 内容 |
| --- | --- |
| `yixin-core` | 领域模型：合约、价格/金额整数刻度、Bar/Tick、订单、成交、持仓、事件 |
| `yixin-strategy` | Strategy trait、StrategyCtx、原生策略、Rhai 脚本宿主与指标库 |
| `yixin-data` | 数据层：Parquet 行情读写、合约规格表、主力连续拼接、tick 落盘、质量校验 |
| `yixin-engine` | 交易引擎内核：账户簿、撮合、本地算法单与引擎错误类型 |

## 引用方式

产品仓以 git 依赖 + 版本 tag 引用（发布形态），本地开发通过各仓根 `Cargo.toml` 的
`[patch]` 指到本目录的 `crates/*`，改完无需重新打 tag 即可生效。

```toml
# 产品仓 Cargo.toml
[workspace.dependencies]
yixin-core = { git = "https://github.com/YiXin5215/YiXinShared.git", tag = "v0.1.0" }

[patch."https://github.com/YiXin5215/YiXinShared.git"]
yixin-core = { path = "../YiXinShared/crates/core" }
```

## 约定

- 共享 crate 命名统一 `yixin-<name>`，不带产品前缀；产品侧 crate 保留 `yixin-<产品>-<模块>`。
- 回测/实盘一致性相关行为（`account_book`、`matcher`）必须由本仓测试覆盖。
- 许可证：AGPL-3.0-or-later。
