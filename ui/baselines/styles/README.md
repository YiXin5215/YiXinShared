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

## 更新基线的规则

- 基线只在「三产品同步做同一处样式改动」时更新，且必须在提交信息里写明理由；
- 更新后必须重跑 `split-styles.mjs` 与 `npm test`，并把新的 `generated/<product>.styles.css` 同步到产品仓；
- 严禁直接编辑 `ui/src/styles/base.css`：它只能由脚本生成，`--check` 会在 CI 拦住手工改动。
