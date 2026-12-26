# 更新日志

共享层（YiXinShared）统一版本号；所有共享 crate 随仓库打同一个 tag，产品仓依赖锁同一 tag。

## 发布流程

1. 在 `main` 上完成改动并通过 `cargo test --workspace` 与 CI 门禁。涉及回测/引擎/策略行为时，
   再在本地跑 `scripts/golden_baseline.sh compare` 对比真实数据基线（`GOLDEN_SYNTH=1` 改用确定性
   合成数据、`GOLDEN_PRODUCTS=trader` 限定单产品，详见脚本头部注释）。
2. 更新本文件，按语义化版本提升 `[workspace.package] version`（0.x 破坏性变更升次版本号）。
3. `git tag vX.Y.Z`，推送到 GitHub 远端与本地裸仓（产品本地构建通过 `.cargo/config.toml` 源替换到本地裸仓同名 tag，无需访问远端）。
4. 各产品仓（Trader/Arbitrage/Scope/Factor）用 `node scripts/sync-release.mjs --tag vX.Y.Z` 同步全部版本锚点
   （根与 `src-tauri` 的 `Cargo.toml`/`Cargo.lock`、`ci.yml` 的共享仓 `ref`、本地
   `.cargo/config.toml` 源替换），`--check` 可只校验一致性，然后跑全量测试。

## [v0.35.0] - 2026-12-26

### 新增

- `crates/app/src/paths.rs`：多个产品共用同一份共享行情目录（bars / ticks / audit），
  避免 Trader / Arbitrage / Scope 各自重复下载。源码工作区固定指向仓库根的兄弟目录
  `../YiXinData`（如 `D:\Project\YiXinData`），安装形态指向系统数据目录下的
  `YiXinData` 并兼容旧版 `YiXinTrader/data`、`YiXinScope/data`；`orders/`、
  `positions/`、`flow/`、`logs/` 等运行产物仍留在各自产品根目录并按产品档案隔离，
  `AppConfig::data_dir` 覆盖语义不变。
- `crates/data/src/recorder.rs`：实时 tick 分片文件名追加 pid 与纳秒，
  `compact` 改为先持 (交易日, 合约) 写锁再读取小文件；多个产品同时采集同一合约时
  不再互相覆盖分片或误删合并期间新写入的 tick。

## [v0.34.3] - 2026-12-24

### 修复

- `ui/scripts/render-smoke.mjs`：切页采集不再固定 `sleep(500)`，改为轮询等待目标导航激活、
  `.page-loading` 懒加载占位消失、网络空闲且页面 DOM 签名连续稳定 180ms（初始挂载同样等待稳定，
  切页 15 秒仍未完成直接报错）。此前在较慢的 CI 机器上分块尚未加载完就采集，会把上一页或骨架样式
  当成当前页快照，导致 Scope CI 渲染冒烟偶发误报（同一快照重跑即过）。
- `ui/baselines/styles/README.md`：补充上述切页等待约束的说明。

## [v0.34.2] - 2026-12-24

### 修复

- `crates/core/src/instrument.rs`：`InstrumentId::new()` 在交易所为空时回退按品种前缀推断
  （与 `FromStr` 语义一致）。此前 CTP 行情回报的 `ExchangeID` 为空时，网关 `build_tick` 直接
  `new("", "RM701")` 会产出前导点的畸形标识 `.RM701`；前端 `handleTick` 把它当作概览之外的
  新合约 push 进 quotes，实盘推送期间自选表会凭空多出一条格式不正确的行。落盘与文本解析路径
  不受影响（`FromStr` 本就拒绝空前缀），新增单测锁住空交易所回退行为。

## [v0.34.1] - 2026-12-24

### 修复

- `crates/gateway-ctp/bridge/` 下四个 C++ 桥接文件补 UTF-8 BOM 头。此前文件无 BOM，
  中文 Windows 上 cl.exe 按系统 ANSI 码页（936）解码 UTF-8 中文注释，行末汉字尾字节吞掉
  换行、下一行代码被并进注释，产品仓开 `ctp` feature 编译时报一串 C2059 / C2143 / C3927
  语法错误。BOM 只对单个文件生效，不影响 CTP SDK 的 GBK 头文件。
- `crates/gateway-ctp/build.rs` 在 `compile_bridge` 注释中记录该约束，防止后续编辑误删 BOM。

## [v0.34.0] - 2026-12-24

### 新增

- `ui/scripts/render-smoke.mjs`：零依赖的渲染冒烟门禁。本机 Edge/Chrome `--headless=new` +
  Node 内置 `WebSocket` 直连 CDP（不引入 Playwright/Puppeteer），`node:http` 起随机端口静态服务
  加载产品 `ui/dist`，深/浅两套主题各跑一轮并逐个点击导航页，采集 26 项与文案无关的
  computed style（display、grid 轨道、字号字重、配色、圆角、内边距、阴影等）写入快照并比对。
  骨架选择器缺失时直接判失败并附页面 JS 报错，避免把「前端根本没挂载」误录成基线。
- `ui/baselines/styles/README.md` 补「渲染冒烟门禁」章节：调用方式、采集范围、稳定性约定
  （`color(srgb)` 归一、px 三位小数、丢弃易变字段）与负向测试结论。
- `product-ci.yml` 的 ui 作业在 Build 之后执行 `npm run render-check`。

### 说明

- 门禁脚本留在共享仓，产品仓各放一个薄入口 `ui/scripts/render-smoke.mjs`（按 `sync-shared.mjs`
  相同的候选路径定位共享脚本）与 `ui/tests/render-snapshot.json` 快照，`package.json` 增加
  `render-check` / `render-update` 两条脚本。
- 负向测试：用抽取当时那份残缺 `ui/src/styles.css` 重新构建后门禁报 70 处差异，正是当初
  肉眼所见的崩坏根因（`input/select` 被套上 `.app` 的 `display: grid` 与网格轨道、危险色渗入控件），
  换回生成版本后通过。此前 `tsc`、`vite build`、`cargo` 对这份残缺样式全部放行。

## [v0.33.0] - 2026-12-23

### 修复

- `ui/src/styles/base.css` 改为脚本生成。此前手工抽取按行删减选择器列表，留下
  `button, input, select,` 这类悬空逗号，使产品端 `.app` 的网格布局被套用到所有按钮/输入框，
  同时丢失 `html, body, #root { height: 100% }` 与表单控件的 `font: inherit; color: inherit`，
  三产品界面比例与配色同时错乱。新 `base.css` 由基线重新生成，规则完整、顺序与抽取前一致。
- 基线修复两处跨产品缺陷：`font-family: var(--font-mono)` → `var(--mono)`（`--font-mono`
  三产品均未定义，原写法在计算值阶段失效）；`.toast.success` 的 `border-left-color`
  由 `var(--success)`（仅 Arbitrage 定义）改为三产品都有的 `var(--ok-color)`。

### 新增

- `ui/scripts/css-parse.mjs`、`ui/scripts/split-styles.mjs`：确定性共享样式抽取工具。
  只迁移「三产品完全一致的整条规则」，绝不拆分选择器列表；对每条候选规则做层叠安全检查
  （与原位置之前的本地规则同特异性 + 选择器可能重叠 + 属性有交集则不迁移），
  并排除与参考产品（Trader）顺序相反的冲突规则；输出 `base.css`、
  `generated/<product>.styles.css` 与 `generated/split-report.json`，支持 `--check` 校验漂移。
- `ui/baselines/styles/{trader,arbitrage,scope}.css`：三产品抽取前样式基线，
  作为抽取输入与视觉真相，附 `README.md` 说明来源与更新规则。
- `ui/tests/css-split.test.ts`：等价性与守卫测试——规则集合不增不减、层叠先后关系不翻转、
  生成产物无残缺选择器列表、`base.css` 引用的自定义属性在三产品均有定义、`base.css` 不含设计令牌。
- CI（`ci.yml` 的 ui 作业）新增 `npm run check-styles`，禁止手工编辑 `base.css` 造成漂移。

### 变更

- 本轮抽取结果：共享规则 568 条（另排除 94 条存在顺序依赖的规则，宁可重复也不改层叠结果）；
  Trader 5313→1483 行、Arbitrage 6029→2200 行、Scope 5829→1988 行。

## [v0.32.0] - 2026-12-23

### 新增

- `scripts/golden_baseline.sh`：新增 `GOLDEN_SYNTH=1` 合成数据模式（临时工作区用
  `synth` 固定种子生成数据，不触碰仓库真实 `data/`；未指定快照目录时默认用
  `baselines-synth/`）与 `GOLDEN_PRODUCTS` 单产品过滤；发布流程补充本地基线对比步骤。

### 修复

- `compat-product.yml` 兼容矩阵的 Shared patch 列表补上 `yixin-cli`，共享 CLI 改动不再漏检。

### 文档

- `yixin-strategy-trading` 模块文档补充研究侧/实盘侧共享边界（拆分预案）。

## [v0.31.2] - 2026-12-22

### 修复

- `yixin-cli`：`SharedDataCommand` 与被 flatten 的 `SharedCommand::Data` 改用普通注释，
  避免 clap 把子命令组文档当成父命令 `about` 覆盖产品的命令行简介。

## [v0.31.1] - 2026-12-22

### 修复

- `yixin-cli` 单测枚举补充 `#[allow(clippy::large_enum_variant)]`，修复 Shared CI 严格 clippy 门禁。

## [v0.31.0] - 2026-12-22

### 新增

- `yixin-cli` 拆出数据与辅助类子命令组 `SharedDataCommand`（synth / import / compare / quality /
  data / strategies / replay）与 `run_data(ctx, cmd)`；`SharedCommand` 以
  `#[command(flatten)] Data(SharedDataCommand)` 组合并保留 backtest / report / optimize。
  - Arbitrage CLI 可只嵌入数据组、保留自定义的回测/优化/价差参数（`--strategy spread*`、`--heatmap`、`scan`）；
    Trader/Scope CLI 用法不变（`--help` 中子命令顺序随分组调整：数据组在前）。
  - 新增嵌套 flatten 单测覆盖两种嵌入方式。

## [v0.30.0] - 2026-12-22

### 新增

- `@yixin/ui` 抽取共享基础样式 `ui/src/styles/base.css`（S5-b 第六批）：由三产品 `styles.css`
  中完全一致、且相对顺序无级联冲突的 540 个规则块（设计令牌、布局、按钮/表单/表格/卡片、
  图表与交易台通用组件样式等）合并而成；抽取时按「同选择器+属性重叠」迭代排除会因顺序
  变化影响层叠的规则，冲突规则保留在各产品原位置。
- 产品 `ui/src/styles.css` 头部改用 `@import "./shared/styles/base.css";`（由 sync-shared 生成），
  仅保留产品专属规则与覆盖；Trader 5312→1484 行、Scope 5828→2001 行、Arbitrage 6028→2207 行。

## [v0.29.0] - 2026-12-22

### 新增

- `.github/workflows/product-ci.yml`：产品仓通用 CI 可复用工作流（`workflow_call`，入参 `ref` 为
  Shared tag）。含 Rust 工作区作业（共享 crate 门禁——清单补入 `yixin-cli`、fmt、clippy、
  桌面壳 check、`cargo test --workspace --locked`）与 UI 作业（按 `ref` 检出 Shared UI 到
  `.shared` 后单测、tsc 与 vite build）。
- 产品仓 `ci.yml` 收敛为单一 `uses` 调用；`scripts/sync-release.mjs` 新增改写可复用工作流
  `uses: …@vX.Y.Z` 与入参 `ref:` 的锚点，发布时一并同步。

## [v0.28.0] - 2026-12-22

### 新增

- `@yixin/ui` 上移合规日志面板 `CompliancePanel`（S5-b 第五批，取 Trader 较新实现）：
  含合约/时间段过滤、`ctp_counter`/`exchange` 来源文案与表格 `scope="col"`。
  - 参数化 `logHint`（原始 JSONL 与运行日志位置提示：Trader 为 `logs/…` + `yixin-trader.log.*`，
    Scope 为 `yixin-scope.log.*`，Arbitrage 在 `logs/arbitrage/` 下）与 `labelOf`
    （合约展示名映射：缺省裸代码，Arbitrage 传入 `InstrumentNamesProvider.labelOf`）。
- 产品配套：三产品 `components/CompliancePanel.tsx` 改为共享再导出 shim；SettingsPage 薄包装
  通过 `renderCompliance` 传入各自 `logHint`（Arbitrage 另传 `labelOf`）。

## [v0.27.0] - 2026-12-22

### 新增

- `@yixin/ui` 上移系统设置页 `SettingsPage`（S5-b 第四批）：以 Trader 版本为基线，合并 Arbitrage
  较新的交互（保存配置二次确认 `confirmAction`、保存成功 `toast`、加载中与读取失败区分），
  保留「单日报撤合计上限 / 合计预警比例」风控字段与表格 `scope="col"` 无障碍属性。
  - 参数化 `title`（缺省「设置」，Scope 传「系统设置」）与 `productName`（系统信息里的产品名）。
  - 插槽 `renderExtra(ctx: SettingsSlotCtx)`（渲染在风控阈值之后、CTP 账户之前，Scope 用于注入
    交易节点配置卡）与 `renderCompliance`（各产品注入自己的合规日志面板）。
  - 状态色统一用 `up / warn / down`（三产品样式表均有），Arbitrage 原先未被样式覆盖的 `status-*` 类随之收敛。
- 产品配套：Trader/Arbitrage 的 `pages/SettingsPage.tsx` 收敛为薄包装；Scope 保留交易节点卡组件
  并以插槽注入共享页。

## [v0.26.0] - 2026-12-22

### 新增

- `@yixin/ui` 上移数据管理页 `DataPage`（S5-b 第三批，取 Arbitrage 较新实现）：
  后台任务进度条（`data-progress`）、取消任务、批量 CSV 导入、二次确认与 toast 提示。
  - 参数化 `title`（缺省「数据」，Scope 传「数据中心」）与 `defaultInstrument`（缺省 `SHFE.rb`，
    Arbitrage 传 `rb`）；合约名称仍由 `instruments` 规格表按品种回退解析，不依赖产品 Provider。
- 共享 API 补齐：`api.importCsvBatch` / `api.cancelDataTask`、`onDataProgress` / `DataProgress` /
  `onOptimizeProgress`；`ImportFileResult`、`BatchImportReport` 内联声明（与 `yixin-app` DTO 同形）。
- 产品配套：Trader/Scope 根节点挂载 `<Toaster />`，样式补齐 `.scroll.sm`、`.th-sort-arrow`、
  `.block-title` 与全局 toast 规则；Arbitrage 的 `api/base.ts`、`api/events.ts` 改为共享再导出。

## [v0.25.0] - 2026-12-22

### 新增

- `yixin-cli`：命令行共享内核。提供 `SharedCommand`（synth / import / backtest / report /
  compare / quality / optimize / data / strategies / replay）、`Ctx::new(root, Product)`、
  `init_tracing()` 与 `run(ctx, cmd)`；产品 CLI 以 `#[command(flatten)]` 嵌入共享子命令，
  专属子命令（套利 `spread`、Scope `accounts`/`session`）保留在产品侧。
  - `Cli` 的 `--root` 仍由产品定义；统一输出（`backtest --json` 的 `schema_version` 信封）随共享实现。
  - 命令行 clippy 门禁纳入 Shared CI 的 `-D warnings` 步骤。

## [v0.24.0] - 2026-12-22

### 新增

- `@yixin/ui` 交易组件合并 Arbitrage 侧较新实现（S5-b 第二批）：
  - `orders.tsx`：委托/成交表窗口化渲染（`useVirtualRows`，上千笔只渲染可视行）；
    批量撤单全选改用 `confirmAction` 确认弹层（产品 App 需挂载 `<ConfirmHost />`）；
    保留 Trader 侧柜台拒单场景标签与柜台委托号/交易所单号列，并保留可选 `specOf` 合约名称展示。
  - `TradeTicket.tsx`：下单二次确认态（快捷链支持确认/取消，焦点自动落在确认按钮）；
    开仓预估保证金超过可用资金时直接禁止下单并展示资金缺口。
- 产品配套：Trader/Scope 挂载 `<ConfirmHost />` 并补充 `.ticket-confirm*`、`.confirm-*` 样式；
  Arbitrage 迁移到共享行情 store（`useMarketSync` + `useMarketSelector` + `marketApi`），
  接入共享交易台组件与 `Trading` 聚合，删除本地旧副本（非共享前端减少约 2.9k 行）。

## [v0.23.0] - 2026-12-22

### 新增

- `@yixin/ui` 上移交易台与回测研究通用组件（S5-b 第一批，取自 Trader/Scope 共有实现）：
  `Chart`（KLineChart）、`Watchlist`、`Trading` 聚合、`components/trading/*`
  （PositionsTable / TradeTicket / OrderJournalPanel / header / analytics / orders / ConnTimeline）、
  `hooks/useMarketFeed`、`BacktestForm`、`BacktestResultView`、`PositionHistory`、
  `pages/BacktestPage`、`pages/OptimizePage`；产品仓仅保留一行 re-export shim。
  - `orders.tsx` 采用 Trader donor：补齐柜台拒单场景标签与柜台委托号/交易所单号列。
  - `ConnTimeline` 新增 `logFile` 属性由产品传入日志文件模式，并采用 Trader 的「连接成功/重连成功」区分。
  - `KLineChart` 新增 `indicatorSettingsKey` 属性，缺省沿用 `yixintrader.indicatorSettings.v1`
    以兼容既有设置；共享指标库导出 `DEFAULT_INDICATOR_SETTINGS_KEY`。
- 共享 API 聚合与公共命令补齐：`api.ts` 聚合模块、`tradingSnapshot` / `tradeJournalExport` /
  `orderJournalExport`、`strategyParamSchema` / `cancelBacktest`、`onBacktestProgress` / `BacktestProgress`；
  产品薄包装只保留产品专属命令（Scope 的多账户可选 `account` 参数覆盖保持兼容）。
- `ScriptParamSpec` 在共享层内联声明（与 `yixin-app` DTO 同形），未暴露该类型的产品仓也可通过类型检查。
- Shared UI 独立门禁显式关闭 `noImplicitAny`：占位类型为 `any`，真实类型由产品仓 `tsc` 校验。

### 工程与 CI

- `scripts/sync-release.mjs`：发布同步脚本，覆盖产品仓 6 类版本锚点
  （Cargo.toml/lock、桌面壳 Cargo.toml/lock、ci.yml ref、.cargo/config.toml），
  支持 `--check` 只校验不改写。
- Shared UI 增加独立 `tsc --noEmit` 门禁：`ui/tsconfig.json`、`ui/types/ui-types.d.ts`
  占位声明与 `npm run typecheck`，CI 新增 UI 作业（`npm ci` / `npm test` / `npm run typecheck`）。
- 兼容矩阵新增 `factor` 作业（变量 `COMPAT_FACTOR=true` 启用），产品 UI 测试步骤改用
  `npm test --if-present` 以兼容无 UI 单测的产品。

## [v0.22.1] - 2026-12-22

### 修复

- `yixin-strategy`：`is_portfolio_script` 分流编译改用与宿主一致的引擎限制，
  复杂因子脚本不再因 Rhai 默认表达式深度上限被误拒。

## [v0.22.0] - 2026-12-22

### 新增

- `yixin-strategy`：`SeriesPoint` 增加 `open_interest`（持仓量）字段，`StrategyCtx` 新增
  `open_interest_series`，Rhai 脚本可调用同名函数，`point_to_map` 同步输出 `open_interest`。
- `@yixin/ui`：新增共享分隔条组件 `Splitter` 与交易台布局 hook `useDeskLayout`。

### 工程与 CI

- 兼容矩阵默认只校验公开产品仓 `YiXinTrader`；私有产品仓需设置仓库变量
  `COMPAT_PRIVATE=true` 并提供 `PRODUCTS_TOKEN` 后启用。
- 全部共享 crate 与 `@yixin/ui` 版本号统一为 `0.22.0`。

## [v0.21.0] - 2026-12-22

### 新增

- `@yixin/ui`：共享主题模块 `theme.ts`（深/浅色切换、首屏应用、持久化与 `<meta name="theme-color">`
  同步），`theme-color` 由各产品薄包装传入自身配色。

### 工程与 CI

- Shared 兼容矩阵新增三产品 UI 的 `npm ci` / `npm test` / `npm run build` 检查，
  直接验证当前 Shared 检出同步到各产品后的测试与构建结果。

## [v0.20.0] - 2026-12-22

### 新增

- `@yixin/ui`：共享实盘交易 API 公共命令层（`api/trading.ts`：模拟会话启动、
  已保存实例配置、持仓快照查询、交易/合规日志索引与查询/导出共 10 个三端一致的命令）。
  多账户可选参数、脚本一键回放、批量撤单/急停等存在产品差异的命令仍由各产品薄包装追加。

## [v0.19.0] - 2026-12-22

### 新增

- `@yixin/ui`：共享策略交易 API 公共命令层（`api/strategy.ts`：策略列表/读写、
  回测、优化、报告导出），产品在薄包装中追加各自专属命令（脚本参数 schema、
  一键回测、取消回测、取消优化、多账户策略模板）。
- `@yixin/ui`：共享合约名称上下文 `instrumentNames.tsx`（`InstrumentNamesProvider`
  与 `useInstrumentNames`），统一「名称（合约代码）」展示口径；三产品保留同名薄包装。

## [v0.18.0] - 2026-12-22

### 新增

- `@yixin/ui`：共享 UI 第二批（S5 迭代）——合并三端公共基础组件库 `ui.tsx`
  （含 Tabs/Field/Stat/SortTh/ErrorBoundary/ErrorBanner/ConfirmDialog/Empty/Toast 系列/
  Sparkline 等）、风险告警列表 `components/risk/RiskAlertList.tsx`、`usePersistedState`/
  `useVirtualRows` 持久化与虚拟滚动 hook、`useDatasets` 统一数据集数据源（兼容历史数据
  与套利数据集两种消费方式），以及参数化 localStorage key 的指标库 `indicators.ts`
  （`loadIndicatorSettingsForKey`/`saveIndicatorSettingsForKey`，各产品在薄包装中保留
  自己的 key）。补充指标库 node:test 单测。

## [v0.17.0] - 2026-12-22

### 新增

- `@yixin/ui`：前端共享 UI 层首期（S5 POC）——共享纯注册表函数（`registry.ts`）、
  格式化/自选/图标/缩放基础模块、公共 Tauri API 与事件封装、`useDataRevision` hook
  以及交易共用组件（`components/trading/quotes.tsx`、`shared.ts`）；类型仍由各产品
  ts-rs 注入，通过 `@yixin/ui-types` 占位符在各产品构建期重写。

### 工程与 CI

- Shared CI 严格 clippy 门禁纳入 `yixin-strategy-trading`、`yixin-desktop`。
- 兼容矩阵改用 `.cargo/config.toml` 把产品共享依赖 patch 到同级 Shared 检出（不再依赖产品仓内本机路径），并补充三产品桌面壳 `cargo check`。
- 产品仓 CI 的共享副本检查覆盖全部新迁共享 crate，并防止 `crates/app`、`crates/mod-strategy-trading` 薄包装目录重新堆积实现文件。

## [v0.16.0] - 2026-12-22

### 新增

- `yixin-desktop`：`#[tauri::command]` 薄包装生成宏（S4 第八步）：
  - 基础组 `base_info_commands!` / `base_products_commands!` / `base_md_commands!` /
    `base_market_commands!` / `base_config_commands!` / `base_data_commands!`；
    数据命令保留阻塞线程池、任务取消槽、进度节流与 `data-changed` 广播。
  - 策略交易组 `st_compliance_commands!`、`st_orders_commands!`（单会话）、
    `st_orders_account_commands!`（多账户按 `account` 路由并重导出 `aligned_price`）、
    `st_cta_strategy_commands!`、`st_check_quality_command!`、`st_backtest_cta_commands!`。
  - 产品壳共用命令文件收敛为宏调用，保留各自 app / mod crate 类型路径、既有签名、
    错误文案与 `strategy` feature 门控；多账户会话/群组/全局风控、套利价差预览与
    套利回测错误文案等差异仍留在产品壳。

## [v0.15.0] - 2026-12-22

### 新增

- `yixin-desktop`：桌面壳命令名清单与处理器注册宏上移共享（S4 第七步）：
  - `commands::base::COMMAND_NAMES`、`commands::strategy_trading::{COMMON_COMMAND_NAMES, CTA_COMMAND_NAMES}`
    作为三端命令名的单一来源。
  - `shared_handler!` / `cta_handler!` 按共享清单生成 `tauri::generate_handler!`，
    产品壳只追加各自专属命令（Trader 的 `cancel_backtest`；Arbitrage 的 `run_backtest_source`
    与套利命令；Scope 的多账户群组、全局风控与策略模板命令）。

## [v0.14.0] - 2026-12-22

### 新增

- `yixin-desktop`：`commands::strategy_trading::session` 上移单会话产品的交易会话生命周期（S4 第六步）：
  - `start_paper` / `start_ctp_trading` 统一启动配置错误门禁、会话占位竞态保护、
    回放计划与 CTP 周期驱动/行情订阅/断流熔断、K 线合成落盘（`LiveSynthesis`）、
    200ms 快照限频与停止收尾；策略端按开关并入实例合约并在网关启动前恢复实例。
  - `stop_trading`、`reconcile_now`、`trading_snapshot`、`trading_poll` 与
    `TradingSnapshot`/`TradingPoll` DTO 上移，事件经 `DesktopHost` 输出。
  - 单会话产品的 CTP 会话启动补齐启动配置解析失败拒绝，并按账户名给出缺失提示。

## [v0.13.0] - 2026-12-22

### 新增

- `yixin-desktop`：`commands::strategy_trading::instances` 上移策略实例管理命令逻辑（S4 第五步）：
  - 实例配置读写（`config/instances.json`）、会话订阅清单合并与重启恢复。
  - 新增/移除/启停/重载/改参命令经 `TradingSessions` 适配多账户路由；
    策略模板批量应用（Scope 专属）保留在产品壳侧，复用共享持久化。

## [v0.12.0] - 2026-12-22

### 新增

- `yixin-desktop`：`commands::strategy_trading::orders` 上移下单/撤改单/平仓/算法单/急停与
  持仓快照命令逻辑（S4 第四步）：
  - 新增 `TradingSessions` 会话访问 trait：单会话产品由 `CoreState` 直接实现，
    多账户产品按 `account` 路由实现 `find_trading`。
  - 统一最小变动价位校验、订单类型/条件单/FAK/FOK 构造、平仓拆腿与持仓快照读取；
    急停提示文案统一为「已暂停新报单（仅可撤单）」，VaR 组合计算与 `aligned_price` 一并上移。

## [v0.11.0] - 2026-12-22

### 新增

- `yixin-desktop`：`commands::strategy_trading` 上移回测/优化、交易归档与合规日志、
  策略源码与质检命令逻辑（S4 第三步）：
  - `backtest`：可取消进度回调的 `run_backtest` / `run_backtest_source`、`cancel_backtest`、
    `run_optimize` 与 `export_report`。
  - `compliance`：账户名目录穿越校验、交易日解析、时间轴尾部截断，
    成交/委托/合规日志索引、读取与 CSV 导出。
  - `strategy`：策略列表/参数默认值与声明/源码读写，以及数据质量检查。

## [v0.10.0] - 2026-12-22

### 新增

- `yixin-desktop`：基础命令 `data` 与 `md` 上移共享（S4 第二步）：
  - `commands::base::data`：数据集体检/就绪度/概览/列表、按集或区间删除、清空、导出、
    模拟生成、CSV 单/批量导入、在线历史导入与新浪增量更新、合约清单；统一取消槽、
    120ms 进度节流与 `data-changed` 广播，三端均具备批量导入与任务取消能力。
  - `commands::base::md`：柜台账户列表、CTP 行情启停、自选订阅/退订；合并三端限流策略
    （按合约 tick 100ms 节流 + 1m bar 1s 节流）。

## [v0.9.0] - 2026-12-22

### 新增

- `yixin-desktop`：新增不依赖 tauri 的桌面壳共享核心（S4 第一步）：
  - `CoreState`：统一三端状态装配（路径、产品元信息、配置热更新、数据中枢、
    交易/行情槽位、运行计数、回测取消、启动配置错误保护）与 `live_config_session`。
  - `startup`：`DesktopHost` 事件出口抽象、CTP 合约表后台刷新、行情自动补齐双触发、
    滚动日志初始化（按产品区分日志前缀/过滤规则/品牌文案）。
  - `lifecycle`：启动/正常退出/异常退出事件记录（三端统一，Scope 补齐退出记录）。
  - 基础命令业务逻辑：`info`（应用信息/合约/期权/自检/指标）、`config`（校验/热更新/
    阈值变更留痕）、`products`（品种读写）、`market`（概览缓存/单合约行情/合约规范化）。

## [v0.8.1] - 2026-12-22

### 修复

- `yixin-strategy-trading`：补齐 Scope 独有的 `TradingService::remote`（远程节点网关）
  及其账户流水目录规则，恢复远程节点会话创建能力。

## [v0.8.0] - 2026-12-22

### 新增

- `yixin-strategy-trading`：上移策略交易模块（S3），以 Trader 为基线并合入 Arbitrage 功能并集：
  - 策略服务：`StrategyService`、`BacktestService`（`run_with_progress` 进度回调、
    `run_for_report`、`run_with_params_opts`、`run_slice_opts`/`run_slice_ticks_opts`、
    主力连续换月 `roll_plans`/`normalize_continuous`、双腿成交延迟、指标采集与价差报告元信息）、
    `OptimizationService`（`OptimizeControl` 取消控制、`run_with`、多折 walk-forward）、
    `ReplayService`。
  - 实盘与配套：`TradingService`（经 `TdGatewayApi`/`GatewayRouter` 依赖网关、panic 后恢复、
    拒单回滚、合规日志）、会话生命周期、策略工厂、`close`、实例/持仓/委托/成交持久化、
    只读对账、原生策略实盘等价性护栏（提示文案按 `Product::binary_name()` 输出）与内联编译。
- 三产品 `crates/mod-strategy-trading` 改为 re-export 共享 `yixin-strategy-trading`；
  产品根与 `src-tauri` 的共享依赖 `tag` 升至 `v0.8.0` 并增加对应 `[patch]`。

## [v0.7.0] - 2026-12-22

### 新增

- `yixin-app`：上移应用层其余模块（S3 第三步），三产品 `crates/app` 只剩 re-export：
  - 数据服务全量（`DataService` / `DataHub` / `DataTaskControl`、导入/导出/查询/
    连续合约/tick/维护/审计/就绪度），以 Arbitrage 的取消控制与批量导入为基线，
    合入 Trader/Scope 的 webhook 超时与降级计数、审计警告等修复。
  - 行情抓取（`fetch`）、模块注册（`modules`）、告警外发（`notify`）、
    策略参数覆盖（`strategy_params`）。
  - `AppPaths` 新增所属产品 `product()`/`with_product()` 与 `Product::binary_name()`，
    审计提示文案按产品输出对应 CLI 名；CLI 入口与 GUI 发现均标记产品。
  - `ContractRow` 统一含 `exchange`/`code`/`instrument`；
    `DatasetDetail`/`DatasetReadiness` 的 `name` 由合约规格填充。

## [v0.6.0] - 2026-12-22

### 新增

- `yixin-app`：上移应用配置与 DTO 契约（S3 第二步），取三产品结构超集：
  - `config`：并入 Scope 的多账户/全局风控/节点配置与按账户风控覆盖；
    `live_config` 新增 `account`/`product` 参数，经 `live_risk_for_product`
    按产品取实盘风控口径（Arbitrage 保持与回测一致的关闭时段校验）。
  - `dto`：并入 Arbitrage 的价差策略（`Spread`/`SpreadOls`/`SpreadFixed`、
    `SpreadPreview*`）、批量 CSV 导入、双腿成交延迟、多折优化、`ContractRow.instrument`
    与数据集 `name` 字段；保留 Scope 的多账户分组 DTO。
    `StrategyRef::legs()` / `all_instruments()` 统一把价差双腿纳入数据加载与行情订阅。
- 三产品 `crates/app` 改为 re-export 共享 `config`/`dto`；Trader/Scope 的策略交易模块
  对价差策略变体显式拒绝并给出明确错误，CLI 与测试补齐新字段缺省值。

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
