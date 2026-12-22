# YiXin 多仓框架收敛方案

- 日期：2026-12-22
- 范围：YiXinTrader / YiXinArbitrage / YiXinScope / YiXinFactor / YiXinChasing / YiXinShared
- 状态：已完成（S0–S6 已落地，收尾项见 CHANGELOG「未发布」）
- 结论来源：对五个产品仓与共享仓的代码级核对，证据见文末附录

## 1. 背景与问题

按用户场景切分产品线的方向是合理的：CTA 单账户（Trader）、套利（Arbitrage）、多账户多机（Scope）、因子研究（Factor）、A 股打板（Chasing）。问题出在落地方式——每个产品仓各自复制了一份中上层框架，并且已经互相分叉。

实测数据（Rust 行数，不含 target）：

| 仓库 | crates + src-tauri | ui/src |
| --- | --- | --- |
| YiXinTrader | 29,369 | 17,313 |
| YiXinArbitrage | 35,451 | 23,222 |
| YiXinScope | 38,483 | 20,188 |
| YiXinFactor | 5,863 | — |
| YiXinChasing | 18,576 | — |
| YiXinShared | 20,662 | — |

分叉现状：

| 对比 | engine | app | risk | mod-strategy-trading | ui/src |
| --- | --- | --- | --- | --- | --- |
| Trader vs Arbitrage | 1,913 行差异 | 939 | 42 | 729 | 172 文件中 71 个不同 |
| Trader vs Scope | 336 | 825 | 213 | 518 | 64 个文件不同 |

特性已双向漂移：

- 只在 Arbitrage：多折滚动 walk-forward（`walk_forward_folds`）、参数平原热力图（`render_heatmap_html`）、双腿时序偏差（`leg_delay_bars` / `extra_slip_ticks`）、主连移仓（`apply_rolls`）、策略变量序列（`indicators`）。
- 只在 Trader / Scope：成交对比（`compare_trades`）、脚本→原生等价护栏（`equivalence.rs`）、风控热更新与拒单回滚（`update_limits` / `release_order` / `release_cancel`）、合规快照字段（`last_reject_instrument`）。

后果是主产品 Trader 的研究能力反而弱于派生仓 Arbitrage，而 Scope 的风控与引擎又落后于 Trader。共享边界目前只画在最稳定的底层（core / data / strategy / engine 内核 / gateway-ctp），改动最频繁的中上层反而是三份拷贝。

## 2. 目标架构

```
产品层（只留差异）
  YiXinTrader     CTA 参考产品：配置、策略脚本、入口装配、文档
  YiXinArbitrage  套利产品：crates/arbitrage + mod-arbitrage + 套利 UI 页
  YiXinScope      多账户产品：gateway-api 实现 + mod-multi-account + node/tls/wire + 多账户 UI 页
  YiXinFactor     研究侧独立仓（只修依赖可移植性与算子契约）
  YiXinChasing    独立产品线，不纳入

共享层（YiXinShared，唯一权威源）
  已有：core / data / strategy / engine(撮合、账户簿、算法单) / gateway-ctp
  上移：回测与实盘循环、优化、报告、指标、蒙特卡洛、compare、equivalence
        risk、strategy-trading 模块、app 框架（含 with_profile 与 flow 目录命名）
        TdGatewayApi 网关抽象、CLI 输出契约、桌面壳命令组、UI 壳机制
```

产品仓保留的内容：入口装配（`main.rs` 装模块）、产品专属 crate、配置、产品 UI 页、文档与构建脚本。

## 3. donor 矩阵

| 层 | donor | 依据 |
| --- | --- | --- |
| risk | Trader + Arbitrage 的 `MonitorLimits::default` | Trader 有 `deny_unknown_fields`、`InstrumentStats`、`release_*`、`update_limits`；Arbitrage 与之几乎同源；Scope 落后 |
| engine | Arbitrage + Trader 的 `compare.rs`、`live/orders.rs` 增量、`last_reject_instrument` | Arbitrage 是功能超集 |
| 网关抽象 | Scope | `TdGatewayApi`（9 个方法）+ `gateway_router`；Trader/Arbitrage 目前直接绑 `TdGateway` |
| app 框架 | Arbitrage 的 `with_profile` / `Product` + Scope 的 `flow.rs` | profile 是产品档案隔离机制；flow 是通用 CTP 需求 |
| strategy-trading 模块 | Trader（含 `equivalence.rs`）+ 网关抽象适配 | 功能基线最全 |
| CLI 输出契约 | Trader | 唯一支持 `backtest --json` |
| 桌面壳机制 | Arbitrage | `Product` 枚举、双入口（`index.html` / `arbitrage.html`）、命令分组 |
| UI 页面集 | 三仓并集 | Trader 的 account/risk 页、Scope 的 overview 页、Arbitrage 的 spread 页与 `tradingModule` |

## 4. 执行阶段

### S0 门禁与契约（不改产品行为）

- Shared 加 CI：照 Trader 的 `ci.yml` 裁掉 ui job，`fmt` + `clippy`（新迁入 crate 用 `-D warnings`）+ `test`。Shared 目前无任何工作流，246 个测试只在本地跑。
- 统一 `backtest --json` 输出契约：三产品都支持 `--json`（默认指标，配 `--full` 输出完整结果），JSON 带 `schema_version`；Factor `verify` 现有契约保持兼容。
- 黄金基线：固定数据集跑三产品 backtest，存 metrics、final_account、成交笔数快照；比较时忽略 `serde(default)` 的空字段（如 Arbitrage 的 `indicators`）。

验收：CI 可跑通；基线脚本产出三份可对比的快照。

### S1 risk 合并

- 以 Trader 为 donor 建 `yixin-risk`，合入 Arbitrage 的 `MonitorLimits::default`。
- 裁决项（代码无法定论，需按合规口径决定）：
  - Scope 的重复指令计数时机（过校验才计数 vs Trader 被拒也计数）。
  - Scope 是否需要 `update_limits`（账户级热更新）与 `release_order`（柜台拒单回滚）。Scope 每会话独立 `RiskEngine`，账户隔离靠实例隔离，不缺 `set_account`。
- 行为变更提示：`deny_unknown_fields` 生效后，Arbitrage / Scope 配置里拼错的键会从静默忽略变成报错，迁移前先跑一次三产品配置加载冒烟。

验收：risk 单测全绿，S0 基线不变。

### S2 engine 合并（风险最高的一步）

- 前置：把 Arbitrage engine 中依赖 `yixin-arbitrage-spread` 的测试迁到产品侧，或改成通过 Strategy trait 注入。共享 crate 不能反向依赖产品 crate。
- 以 Arbitrage 为 donor 合并 backtest / live / optimize / report / metrics / sim / stop / stats / monte_carlo / config，补 Trader 的 `compare.rs`、`live/orders.rs` 的 `release_order` / `set_account` / `update_limits` 接线、`last_reject_instrument`。
- 默认值保持行为不变：`leg_delay_bars = 0`、`leg_delay_slip_ticks = 0`、`rolls` 为空、`collect_indicators` 关闭。
- Scope 的 engine 顺带补回缺失字段，不只做改名。

验收：S0 基线一致；套利相关引擎测试在产品侧仍通过；三产品 `cargo test --workspace` 全绿。

### S3 网关抽象 + app + strategy-trading

- `TdGatewayApi` 与 `gateway_router` 上移为共享 crate（约 90 行）；Trader / Arbitrage 用 `yixin_gateway_ctp::TdGateway` 实现它，Scope 保留节点实现。
- app 上移：`AppPaths::with_profile` + `Product` 作为 ProductProfile 抽象；`flow.rs`（CTP 流目录 ASCII 安全命名，中文账户名会踩）一并上移。
- `mod-strategy-trading` 上移为 `yixin-strategy-trading`，含 `equivalence.rs`，网关依赖改走抽象 trait。
- Scope 依赖链锁死顺序：`mod-multi-account` 依赖 app / engine / mod-strategy-trading / gateway-api / tls / wire，必须按 engine → risk → app → strategy-trading 推进；`gateway-api`、`node`、`tls`、`wire` 留在产品层。

验收：`cargo test -p yixin-scope-mod-multi-account` 通过，节点代理路径仍可用。

### S4 CLI 与桌面壳

- CLI 合并为可选项（S0 已统一输出契约）；若合并，共享子命令为 backtest / optimize / data / strategies / replay / quality，产品扩展为 spread / scan、accounts / node。
- 桌面壳：command / state / startup / service 逻辑抽到共享 lib（不依赖 tauri），产品 `src-tauri` 只留 `main.rs`（装模块）+ `tauri.conf.json` + 图标 + capabilities；命令按组注册（base / strategy-trading / arbitrage / group-multi-account）。
- DTO 集中在共享 crate 导出，产品只导出扩展类型，`export_bindings.rs` 留在产品侧。

### S5 UI 分层共享（先 POC）

- 机制取 Arbitrage（`ProductKind`、双入口、registry），页面集取三仓并集；第一步先把 `base.tsx` 的模块库做成并集，再让各产品传入自己的 DEFS。
- Arbitrage 的策略端组合（desk + trading）与 Trader（desk + account + risk）不是同一套页面语义，需先归并再共享。
- 类型仍由各产品 ts-rs 导出注入（Scope 多出 `AccountAggregate`、`AccountSessionState`、`AllocationPolicy` 等）；先共享 components / hooks / styles / api，再共享页面。

验收：三产品 UI build 与 `npm test` 全绿，页面数与快捷键不变。

### S6 清理与收口

- Arbitrage 产品入口移除策略端页面与 `strategy_trading` 命令（`mod-arbitrage` 不依赖 `mod-strategy-trading`）；这些页面先抽到共享包再移除，不是直接删。
- 四仓 `Cargo.toml` 去掉 `file:///D:/Project/YiXinShared.git` 硬编码，改 https + tag，本地用 `.cargo/config.toml` 源替换；共享依赖锁同一 tag。
- Shared 加 CHANGELOG 与 tag 发布流程；CI 加兼容矩阵（Shared 改动跑三产品 build / test）。
- 加 CI 检查：产品仓不得再出现 `crates/engine|risk|app|mod-strategy-trading` 副本。
- Factor：依赖改可移植 git 源；CI 保留 `yixin-factor verify` 冒烟；算子契约（`roc` 尺度、ATR 平滑方式）先定契约再抽取，不直接换实现。

## 5. 治理规则

- 共享代码只改 Shared；产品仓 PR 出现共享层副本改动即拒。取代原先「以 Trader 为母本 + `git format-patch` 同步」的流程。
- 版本策略：0.x 阶段破坏性变更 bump minor，产品仓同步升 tag；五个共享 crate 必须同 tag，避免 `yixin-core` 被解析成两份导致类型不兼容。
- 共享 crate 命名保持 `yixin-<name>` 无产品前缀；产品侧 crate 保留 `yixin-<产品>-<模块>`。
- Chasing 不纳入（不同市场、Proprietary 许可、edition 2021、不使用共享 crate）；Factor 保持独立研究仓。

## 6. 风险与回退

- 每阶段一个 tag，可独立回退。
- S2 用基线与测试等价性验收，不靠目测 diff。
- 四仓 git 历史互不相通（提交哈希两两交集为空），只能文件级三方合并（以 Trader 为 base），不能 cherry-pick / rebase。
- `deny_unknown_fields`、`last_reject_instrument` 这类小改动会改变现有配置与快照行为，各自单独冒烟。
- Trader 上移后几乎没有独有 Rust 代码，需明确其新角色为「共享框架的参考产品 / 发行版」。

## 7. 不做的事

- 不把 Factor 的表达式 DSL 或 Chasing 的领域模型并入共享层，语义边界不同，强并会制造新的口径问题。
- 不做 UI 整壳共享，只分层共享。
- 不合并四个产品仓为 monorepo，保留品牌与发布独立性。

## 附录：关键证据

| 结论 | 位置 |
| --- | --- |
| Scope 每会话独立 RiskEngine | `YiXinScope/crates/engine/src/live/session.rs:16` |
| Scope risk 缺热更新与拒单回滚 | `YiXinTrader/crates/risk/src/engine.rs`（`update_limits` / `release_order` / `release_cancel`），Scope 无对应实现 |
| Trader risk 严格反序列化 | `YiXinTrader/crates/risk/src/limits.rs`、`monitor.rs` 的 `#[serde(deny_unknown_fields)]` |
| Arbitrage engine 测试反向依赖产品 crate | `YiXinArbitrage/crates/engine/Cargo.toml` dev-dependencies、`crates/engine/src/backtest/mod.rs` 的 spread 用例 |
| Arbitrage BacktestResult 多 indicators | `YiXinArbitrage/crates/engine/src/config.rs:159-164` |
| 只有 Trader 的 backtest 支持 --json | `YiXinTrader/crates/cli/src/main.rs:67-70`；Arbitrage / Scope 的 Backtest 子命令只有 `--full` |
| Trader/Arbitrage 直绑 TdGateway | `YiXinTrader/crates/mod-strategy-trading/src/trading.rs:23`、`YiXinArbitrage/.../trading.rs:17` |
| Scope 已抽象网关 | `YiXinScope/crates/gateway-api/src/lib.rs:16`（`TdGatewayApi`）、`:89`（`gateway_router`） |
| Scope engine 缺 last_reject_instrument | Trader 与 Scope `crates/engine/src/live/mod.rs` 差异 |
| flow 目录命名是通用需求 | `YiXinScope/crates/app/src/flow.rs` |
| 脚本→原生等价护栏 | `YiXinTrader/crates/mod-strategy-trading/src/equivalence.rs` |
| Arbitrage 的产品档案与双入口 | `YiXinArbitrage/crates/app/src/paths.rs`（`with_profile`）、`src-tauri/src/main.rs:14`（`Product::ARBITRAGE`）、`ui/index.html` 与 `ui/arbitrage.html` |
| Scope 热更新只覆盖全局风控 L2 | `YiXinScope/README.md:282`、`docs/alpha.md:132`、`crates/mod-multi-account/src/global_risk.rs:145`（`set_limits`）；`src-tauri/src/state.rs:211` 的 `apply_config` 不触及运行中会话 |
| Shared 无 CI | `YiXinShared/` 下无 `.github/workflows` |
| 依赖硬编码本地路径 | 四仓根 `Cargo.toml` 的 `file:///D:/Project/YiXinShared.git` |

## 8. 收尾记录（2026-12-22）

- Shared 发布 `v0.22.0`（open_interest + 共享 Splitter/useDeskLayout）与 `v0.22.1`
  （`is_portfolio_script` 共用宿主引擎限制），产品仓统一锁定 `v0.22.1`。
- 四个产品仓全部改为 `https + tag` 依赖并统一 `.cargo/config.toml` 本地源替换。
- Arbitrage 策略端下线（移除策略/回测/优化/交易页与 `run_backtest_source`），单入口
  `arbitrage.html`；Trader/Arbitrage/Scope 运行中 gateway-ctp 本地副本均已移除。
- 发布同步脚本 `scripts/sync-release.mjs` 覆盖 6 类版本锚点，`--check` 四仓一致。
- Shared UI 独立门禁（tsconfig + 占位类型 + `npm run typecheck`）纳入 CI；兼容矩阵
  增加 `factor` 作业（`COMPAT_FACTOR=true` 启用）；Factor CI 增加 `verify-smoke`。
- Factor 依赖迁移、`verify` 信封修复与既有 WIP 已提交（`5cdaa42`）；CI 等价门禁
  （fmt/clippy/test/desktop/ui build）本地全部通过。
- 本地提交未推送：Arbitrage 领先 origin/main 29、Scope 领先 28（私有仓，按约定不推）。
- CI：Shared `6bdb33f` 的 `CI` 与 `Compat` 均通过；Trader `7912e3f` 的 `CI` 通过。
