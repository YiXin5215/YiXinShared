# 共享样式基线（ui/baselines/styles）

三份产品样式基线是共享样式抽取的**唯一输入**与**视觉真相**：

| 文件 | 来源 | 说明 |
|---|---|---|
| `trader.css` | YiXinTrader `7ca4c6d^:ui/src/styles.css` | 顺序参考产品（base.css 规则顺序以它为准） |
| `arbitrage.css` | YiXinArbitrage `fbfe6a7^:ui/src/styles.css` | S5-b 第六批抽取前的完整样式 |
| `scope.css` | YiXinScope `ff0aa7d^:ui/src/styles.css` | S5-b 第六批抽取前的完整样式 |

三份基线相对原始提交只做了两处缺陷修复（均为跨产品一致的改动，保持规则可迁移）：

1. `font-family: var(--font-mono)` → `var(--mono)`：`--font-mono` 在三产品中都未定义，
   原写法会让 `.ticket-confirm-text b` 在计算值阶段失效（拿不到等宽字体）。
2. `.toast.success { border-left-color: var(--success) }` → `var(--ok-color)`：
   `--success` 仅 Arbitrage 定义，Trader/Scope 缺失；`--ok-color` 是三产品都有的语义令牌。

## 使用方式

```bash
cd ui
node scripts/split-styles.mjs          # 生成 src/styles/base.css、generated/<product>.styles.css、generated/split-report.json
node scripts/split-styles.mjs --check  # CI 校验产物未漂移
npm test                               # 等价性与守卫测试（tests/css-split.test.ts）
```

产品仓采用生成结果：把 `ui/generated/<product>.styles.css` 覆盖到产品仓的 `ui/src/styles.css`。

## 渲染冒烟门禁（ui/scripts/render-smoke.mjs）

`split-styles.mjs` 与守卫测试只能保证「CSS 文本层面」的正确性：选择器残缺、规则顺序颠倒这类问题，
`tsc`、`vite build`、`cargo` 全部会通过，只有真正渲染出来才看得见。所以再加一道渲染门禁。

零第三方依赖：`node:http` 起随机端口静态服务，用本机 Edge/Chrome 的 `--headless=new` + CDP
（Node 内置 `WebSocket`）加载构建产物，采集代表元素的 computed style。

```bash
# 产品仓 ui/ 目录下（脚本从 ../../YiXinShared/ui/scripts 或 CI 的 ../.shared/ui/scripts 定位）
npm run build           # 门禁跑的是构建产物，改完样式要先 build
npm run render-check    # 比对 ui/tests/render-snapshot.json，不一致 exit 1
npm run render-update   # 确认改动是有意的之后，重新生成快照并提交
```

`render-update` 同样先做骨架检查：页面没挂载时拒绝写快照（确有特殊场景可加 `--force`），
否则会把手工改坏的中间状态固化成基线。

采集范围与稳定性约定：

- 深、浅两套主题各跑一轮（导航前写入 `localStorage["rt.theme"]`，与 Tauri 首屏一致），
  并逐个点击 `.nav button` 覆盖各页面（默认最多 6 页，`--tabs` 可调）；
- 切页不靠固定等待：点击后轮询「目标按钮激活 + `.page-loading` 占位消失 + 网络空闲 + 页面 DOM 签名
  连续稳定 180ms」，15 秒仍未切换直接报错，避免慢机器/CI 上把上一页采成当前页（曾致 Scope CI 偶发误报）；
- 只采 26 项与内容无关的布局/配色属性（display、grid 轨道、字号、颜色、圆角、内边距、阴影等），
  **不采** width/height，避免换文案、换字体就误报；
- 快照入库前做归一化：`color(srgb ...)` 统一成 `rgba()`、px 保留三位小数、大小写与空白抹平、
  丢弃 `bodyText`/`classSample`/元素数量等易变字段；
- 骨架选择器（`#root` `.app` `.sidebar` `.topbar` `.brand-mark` `.nav button`）缺失时直接判失败并拒绝生成快照，
  附带页面 JS 报错，避免把「前端根本没挂载」误录成基线。

浏览器路径按 `YIXIN_BROWSER` → Edge → Chrome → Linux Edge/Chrome 顺序探测；CI 的 `windows-latest` 自带 Edge。
`product-ci.yml` 的 ui job 在 Build 之后执行 `npm run render-check`。

有效性验证（负向测试）：把抽取当时那份残缺的 `ui/src/styles.css`（`fbfe6a7`）重新构建后跑门禁，
报出 70 处差异，其中正是当初肉眼看到的崩坏根因——`input/select` 的 `display: block → grid`、
`grid-template-columns: none → 259.84px minmax(0, 1fr)`（`.app` 骨架被套到了表单控件上）、
以及 `--danger` 红渗入控件配色。换回生成版本后门禁通过。

## 更新基线的规则

- 基线只在「三产品同步做同一处样式改动」时更新，且必须在提交信息里写明理由；
- 更新后必须重跑 `split-styles.mjs` 与 `npm test`，并把新的 `generated/<product>.styles.css` 同步到产品仓；
- 严禁直接编辑 `ui/src/styles/base.css`：它只能由脚本生成，`--check` 会在 CI 拦住手工改动。
