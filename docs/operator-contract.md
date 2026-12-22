# 算子契约：Factor DSL 与 Shared 指标库

本文档记录 `YiXinFactor` 表达式 DSL / 脚本生成器与 `YiXinShared::strategy::indicators`
（含 Rhai 绑定 `ind_*`）之间**已经分叉、暂不合并**的算子口径。规则：先定契约，
再谈抽取；未在本文档登记的算子不得直接互换实现，也不得在「顺手统一」时改尺度或平滑方式。

## roc

| 项 | Factor DSL `roc(xs, n)` / 生成脚本 `__roc` | Shared `indicators::roc` / Rhai `ind_roc` |
| --- | --- | --- |
| 公式 | `xs[i] / xs[i-n] - 1`（小数，非百分比） | `(xs[i] / xs[i-n] - 1) * 100`（百分比） |
| 基准为 0 | 输出 NaN | 返回 `None`（Rhai 绑定成 NaN） |
| 数据不足 / 无效值 | 输出 NaN | 返回 `None` |
| 代码位置 | `YiXinFactor/crates/core/src/expr/eval.rs` `roc()`、`crates/codegen/src/helpers.rs` `ROC` | `YiXinShared/crates/strategy/src/indicators.rs` `roc()`、`script.rs` `ind_roc` |

契约：

1. Factor 侧保持**小数**口径。已有挖掘报告、脚本生成输出与因子评估指标都按小数记录，
   改成百分比会让历史数值整体 ×100，属于破坏性变更。
2. Shared 侧保持**百分比**口径。策略脚本与界面按 `%` 直接展示，由 `ind_roc` 直接返回百分比。
3. 两者不得互相替换。若未来抽取共享实现，必须保留两套单位（如 `roc_ratio` 与 `roc_pct`），
   或在调用点显式乘除 100，并同步补双向等价测试。

## atr

| 项 | Factor DSL `atr(n)` / 生成脚本 `__atr` | Shared `indicators::atr` / `atr_series` / Rhai `ind_atr` |
| --- | --- | --- |
| TR 定义 | `max(h-l, \|h-pc\|, \|l-pc\|)`，`i >= 1`；`TR[0]` 为 NaN | 同左 |
| 平滑方式 | **简单滑动均值**：最近 `n` 个 TR 的算术平均 | **Wilder 平滑**：先取前 `n` 个 TR 的均值做种子，之后 `(prev*(n-1)+TR)/n` |
| 窗口有效性 | 窗口内任一 TR 无效或 `< 0` 则输出 NaN | 数据不足或 `period == 0` 返回 `None`，Rhai 绑定成 NaN |
| 最小输入 | `lookback() = n`（求值窗口 `n+1` 根） | `atr` 需要 `n+1` 根 bar；`atr_series` 返回长度 `len-n` |
| 代码位置 | `eval.rs` `atr()`（复用 `rolling`）、`helpers.rs` `ATR` | `indicators.rs` `atr()` / `atr_series()`、`script.rs` `ind_atr` / `ind_atr_series` |

契约：

1. Factor 侧保持 **SMA of TR**。有限窗因果算子的 lookback（`window`）与生成脚本
   `__atr` 的递归口径一致，改平滑方式会破坏「评估全序列求值 == 脚本按 lookback 重算」
   的等价性断言（`crates/codegen/tests/shared_host.rs`）。
2. Shared 侧保持 **Wilder**。ATR 倍数止损等策略逻辑按 Wilder 递推实现，且
   `atr_series` 与 `atr` 在同一尾段上数值一致（见 `atr_series_matches_atr_on_same_tail` 测试）。
3. 抽取时必须拆命名（如 `atr_sma` / `atr_wilder`），不得以「统一 ATR」为由改掉任一侧；
   Factor 生成脚本里的 `__atr` 名称与语义同时冻结。

## 其他已确认一致的口径

- 因果性：两侧窗口算子都只使用当前与历史 bar，lookback 之外不读取未来数据。
- TR 定义、有效值判定（有限数）、窗口不足输出 NaN/None 的判断两侧一致；
  其余 `sma/std/zscore/delta/lag/highest/lowest` 数值口径一致，差异仅在接口形态
  （Factor 面向序列求值返回整条 `Vec<f64>`，Shared 面向尾段求值返回 `Option<f64>`）。
