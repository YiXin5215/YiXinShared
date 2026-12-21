//! 回测 HTML 报告：自包含单文件，内嵌 SVG 图表，不依赖外部资源。
//!
//! 供 CLI `yixin-arbitrage report`、Tauri `export_report` 与前端“导出报告”按钮共用。

use std::fmt::Write as _;
use std::path::Path;

use chrono::NaiveDateTime;

use crate::config::{BacktestResult, EquityPoint, IndicatorPoint};
use crate::metrics::Metrics;

/// 报告头部的元信息（回测请求侧已知的信息）。
#[derive(Debug, Clone, Default)]
pub struct ReportMeta {
    pub title: String,
    pub instrument: String,
    pub period: String,
    pub strategy: String,
    pub initial_balance: f64,
    /// 展示成交价用的最小变动价位。
    pub tick_size: f64,
    pub parameters: Vec<(String, String)>,
    pub assumptions: Vec<String>,
    /// 脚本策略的源码 sha256；内置策略为 `None`。
    pub source_hash: Option<String>,
}

impl ReportMeta {
    pub fn title_or_default(&self) -> String {
        if self.title.trim().is_empty() {
            format!("回测报告 · {}", self.instrument)
        } else {
            self.title.clone()
        }
    }
}

/// 渲染完整 HTML。
pub fn render_html(result: &BacktestResult, meta: &ReportMeta) -> String {
    let m = &result.metrics;
    let mut html = String::with_capacity(64 * 1024);
    let equity_svg = equity_chart(&result.equity);
    let drawdown_svg = drawdown_chart(&result.equity);
    let monthly_svg = monthly_chart(&m.monthly_returns);

    html.push_str("<!DOCTYPE html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\">");
    html.push_str("<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">");
    let _ = write!(html, "<title>{}</title>", escape(&meta.title_or_default()));
    html.push_str(STYLE);
    html.push_str("</head><body><main>");
    let _ = write!(
        html,
        "<header><p class=\"eyebrow\">YIXIN BACKTEST</p><h1>{}</h1>\
         <p class=\"sub\">{} · {} · 策略 <b>{}</b></p></header>",
        escape(&meta.title_or_default()),
        escape(&meta.instrument),
        escape(&meta.period),
        escape(&meta.strategy)
    );

    html.push_str("<section class=\"cards\">");
    card(
        &mut html,
        "总收益",
        fmt_pct(m.total_return_pct),
        tone(m.total_return_pct),
    );
    card(
        &mut html,
        "年化收益",
        fmt_pct(m.annualized_return_pct),
        tone(m.annualized_return_pct),
    );
    card(&mut html, "最大回撤", fmt_pct(m.max_drawdown_pct), "neg");
    card(&mut html, "夏普", fmt_opt(m.sharpe), "neutral");
    card(&mut html, "Sortino", fmt_opt(m.sortino), "neutral");
    card(&mut html, "Calmar", fmt_opt(m.calmar), "neutral");
    html.push_str("</section>");

    html.push_str("<section class=\"grid\">");
    html.push_str("<div class=\"panel\"><h2>权益曲线</h2>");
    html.push_str(&equity_svg);
    html.push_str("</div>");
    html.push_str("<div class=\"panel\"><h2>回撤曲线</h2>");
    html.push_str(&drawdown_svg);
    html.push_str("</div>");
    html.push_str("</section>");

    // 套利专用面板：价差/z-score、双腿持仓、换月移仓（无数据时整体省略）。
    html.push_str(&arbitrage_panels(result));
    // 成本拆解：收益与成本分开看，才能判断价差收益是否被腿差吃掉。
    html.push_str(&cost_panel(result, meta.initial_balance));

    if !m.monthly_returns.is_empty() {
        html.push_str("<section class=\"panel\"><h2>月度收益</h2>");
        html.push_str(&monthly_svg);
        html.push_str("<table class=\"months\"><thead><tr>");
        for h in ["月份", "收益额", "收益率", "月末权益"] {
            let _ = write!(html, "<th>{h}</th>");
        }
        html.push_str("</tr></thead><tbody>");
        for r in &m.monthly_returns {
            let _ = write!(
                html,
                "<tr><td>{}</td><td class=\"{}\">{:.2}</td><td class=\"{}\">{}</td><td>{:.2}</td></tr>",
                escape(&r.month),
                tone(r.pnl),
                r.pnl,
                tone(r.pnl),
                fmt_pct(r.return_pct),
                r.equity_end
            );
        }
        html.push_str("</tbody></table></div>");
    }

    if !m.attribution.is_empty() {
        html.push_str(
            "<section class=\"panel\"><h2>分品种归因</h2><table class=\"trades\"><thead><tr>",
        );
        for h in [
            "品种",
            "已实现盈亏",
            "手续费",
            "净贡献",
            "贡献占比",
            "平仓笔数",
            "胜率",
            "盈利因子",
        ] {
            let _ = write!(html, "<th>{h}</th>");
        }
        html.push_str("</tr></thead><tbody>");
        for a in &m.attribution {
            let _ = write!(
                html,
                "<tr><td>{}</td><td class=\"{}\">{:.2}</td><td>{:.2}</td><td class=\"{}\">{:.2}</td>\
                 <td>{:.2}%</td><td>{}</td><td>{:.1}%</td><td>{}</td></tr>",
                escape(&a.instrument),
                tone(a.realized_pnl),
                a.realized_pnl,
                a.fees,
                tone(a.net),
                a.net,
                a.contribution_pct,
                a.trade_count,
                a.win_rate,
                fmt_opt(a.profit_factor)
            );
        }
        html.push_str("</tbody></table></section>");
    }

    html.push_str("<section class=\"panel\"><h2>绩效明细</h2><table class=\"kv\"><tbody>");
    for (k, v) in metric_rows(m) {
        let _ = write!(
            html,
            "<tr><td>{}</td><td>{}</td></tr>",
            escape(&k),
            escape(&v)
        );
    }
    html.push_str("</tbody></table></section>");

    if let Some(ci) = &result.confidence {
        html.push_str("<section class=\"panel\"><h2>置信区间</h2><table class=\"kv\"><tbody>");
        let _ = write!(
            html,
            "<tr><td>Sharpe（95% CI）</td><td>{:.2} ~ {:.2}</td></tr>\
             <tr><td>年化收益（95% CI）</td><td>{:.2}% ~ {:.2}%</td></tr>\
             <tr><td>方法</td><td>block bootstrap（块长 {}，重采样 {} 次，种子 {}）</td></tr>",
            ci.sharpe_low,
            ci.sharpe_high,
            ci.annual_return_low,
            ci.annual_return_high,
            ci.block_len,
            ci.samples,
            ci.seed
        );
        html.push_str("</tbody></table></section>");
    }

    if let Some(mc) = &result.monte_carlo {
        html.push_str(
            "<section class=\"panel\"><h2>蒙特卡洛鲁棒性检验</h2><table class=\"kv\"><tbody>",
        );
        let _ = write!(
            html,
            "<tr><td>终值 P5 / P50 / P95</td><td>{:.2} / {:.2} / {:.2}</td></tr>\
             <tr><td>最大回撤 P5 / P50 / P95</td><td>{:.2}% / {:.2}% / {:.2}%</td></tr>\
             <tr><td>破产概率</td><td>{:.1}%（阈值 {:.2}）</td></tr>\
             <tr><td>方法</td><td>block bootstrap（块长 {}，重采样 {} 次，种子 {}）</td></tr>",
            mc.terminal_p5,
            mc.terminal_p50,
            mc.terminal_p95,
            mc.max_drawdown_p5,
            mc.max_drawdown_p50,
            mc.max_drawdown_p95,
            mc.ruin_probability * 100.0,
            mc.ruin_threshold,
            mc.block_len,
            mc.samples,
            mc.seed
        );
        html.push_str("</tbody></table></section>");
    }

    html.push_str("<section class=\"panel\"><h2>成交明细（最新 50 笔）</h2><table class=\"trades\"><thead><tr>");
    for h in [
        "时间",
        "合约",
        "方向",
        "开平",
        "手数",
        "价格",
        "平仓盈亏",
        "手续费",
    ] {
        let _ = write!(html, "<th>{h}</th>");
    }
    html.push_str("</tr></thead><tbody>");
    let start = result.trades.len().saturating_sub(50);
    let tick_size = if meta.tick_size > 0.0 {
        meta.tick_size
    } else {
        1.0
    };
    for t in &result.trades[start..] {
        let pnl = t.realized_pnl.yuan();
        let _ = write!(
            html,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{:.2}</td>\
             <td class=\"{}\">{:.2}</td><td>{:.2}</td></tr>",
            t.ts.format("%Y-%m-%d %H:%M"),
            escape(&t.instrument.to_string()),
            match t.direction {
                yixin_core::Direction::Buy => "买",
                yixin_core::Direction::Sell => "卖",
            },
            if t.offset.is_close() { "平" } else { "开" },
            t.qty,
            t.price.to_f64(tick_size),
            tone(pnl),
            pnl,
            t.commission.yuan()
        );
    }
    html.push_str("</tbody></table>");
    if result.trades.is_empty() {
        html.push_str("<p class=\"empty\">回测区间内没有成交。</p>");
    }
    html.push_str("</section>");

    if !result.risk_rejects.is_empty() {
        html.push_str(
            "<section class=\"panel\"><h2>风控拒单</h2><table class=\"trades\"><thead><tr>",
        );
        html.push_str("<th>时间</th><th>合约</th><th>原因</th></tr></thead><tbody>");
        for r in result.risk_rejects.iter().take(50) {
            let _ = write!(
                html,
                "<tr><td>{}</td><td>{}</td><td>{}</td></tr>",
                r.ts.format("%Y-%m-%d %H:%M"),
                escape(&r.instrument),
                escape(&r.reason)
            );
        }
        html.push_str("</tbody></table></section>");
    }

    html.push_str("<section class=\"panel\"><h2>回测假设与口径</h2><ul class=\"notes\">");
    for note in &meta.assumptions {
        let _ = write!(html, "<li>{}</li>", escape(note));
    }
    html.push_str("</ul>");
    if !meta.parameters.is_empty() {
        html.push_str("<h3>参数</h3><table class=\"kv\"><tbody>");
        for (k, v) in &meta.parameters {
            let _ = write!(
                html,
                "<tr><td>{}</td><td>{}</td></tr>",
                escape(k),
                escape(v)
            );
        }
        html.push_str("</tbody></table>");
    }
    html.push_str("</section>");

    let _ = write!(
        html,
        "<footer>初始资金 {:.2} · 期末权益 {:.2} · {} 个交易日 · {} 根 bar",
        meta.initial_balance, m.final_equity, m.trading_days, m.bars
    );
    if let Some(hash) = &meta.source_hash {
        let _ = write!(html, " · 源码 sha256 {}", escape(hash));
    }
    html.push_str("</footer>");
    html.push_str("</main></body></html>");
    html
}

/// 写入文件，自动创建父目录。
pub fn write_html(
    path: impl AsRef<Path>,
    result: &BacktestResult,
    meta: &ReportMeta,
) -> std::io::Result<()> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(path, render_html(result, meta))
}

/// 写入任意文本产物（热力图等非回测报告），自动创建父目录。
pub fn write_text(path: impl AsRef<Path>, content: &str) -> std::io::Result<()> {
    let path = path.as_ref();
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    std::fs::write(path, content)
}

/* ------------------------------ 参数平原热力图 ------------------------------ */

/// 热力图渲染参数。
#[derive(Debug, Clone)]
pub struct HeatmapSpec {
    /// 横轴参数名（必须是网格里的一个轴）。
    pub x: String,
    /// 纵轴参数名（必须是网格里的另一个轴）。
    pub y: String,
    /// 着色指标：`calmar` / `sharpe` / `return` / `drawdown` / `profit_factor`。
    pub metric: String,
    /// 是否用样本外指标着色（walk-forward 时更可信）。
    pub use_oos: bool,
    pub title: String,
    /// 副标题：合约/周期/策略/折数等。
    pub subtitle: String,
}

impl HeatmapSpec {
    /// 指标中文名，用于标题与图例。
    pub fn metric_label(&self) -> &'static str {
        match self.metric.as_str() {
            "sharpe" => "夏普",
            "return" => "总收益 %",
            "drawdown" => "最大回撤 %（越浅越好）",
            "profit_factor" => "盈利因子",
            _ => "卡玛",
        }
    }

    fn value(&self, m: &Metrics) -> Option<f64> {
        let v = match self.metric.as_str() {
            "sharpe" => m.sharpe,
            "return" => Some(m.total_return_pct),
            // 回撤取负，保证「越大越好」的统一口径。
            "drawdown" => Some(-m.max_drawdown_pct),
            "profit_factor" => m.profit_factor,
            _ => m.calmar,
        }?;
        v.is_finite().then_some(v)
    }
}

/// 渲染参数平原热力图（自包含 HTML，无外部资源）。
///
/// 数据来自优化结果：每个参数组合一行，按两个轴的取值落到矩阵格子里。
/// 缺失格子（组合失败 / 随机搜索没采到）留空，一眼能看出「平原」还是「悬崖」。
pub fn render_heatmap_html(
    results: &[crate::optimize::OptResult],
    grid: &crate::optimize::ParamGrid,
    spec: &HeatmapSpec,
) -> String {
    let axis_values = |name: &str| -> Vec<f64> {
        grid.axes()
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    let xs = axis_values(&spec.x);
    let ys = axis_values(&spec.y);

    // 参数值用 to_bits 做键：避免 NaN/浮点误差导致查不到格子。
    let mut cells: std::collections::HashMap<(u64, u64), (f64, &crate::optimize::OptResult)> =
        std::collections::HashMap::new();
    for r in results {
        let (Some(xv), Some(yv)) = (r.params.get(&spec.x), r.params.get(&spec.y)) else {
            continue;
        };
        let metrics = if spec.use_oos {
            r.oos_metrics.as_ref().unwrap_or(&r.metrics)
        } else {
            &r.metrics
        };
        let Some(v) = spec.value(metrics) else {
            continue;
        };
        cells.insert((xv.to_bits(), yv.to_bits()), (v, r));
    }

    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for (v, _) in cells.values() {
        lo = lo.min(*v);
        hi = hi.max(*v);
    }
    if !lo.is_finite() || !hi.is_finite() {
        lo = 0.0;
        hi = 1.0;
    }
    if (hi - lo).abs() < 1e-12 {
        hi = lo + 1.0;
    }
    let color = |v: f64| -> String {
        let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
        // 红(220,80,80) → 黄(240,205,95) → 绿(72,160,110)
        let (r, g, b) = if t < 0.5 {
            let u = t * 2.0;
            (
                220.0 + (240.0 - 220.0) * u,
                80.0 + (205.0 - 80.0) * u,
                80.0 + (95.0 - 80.0) * u,
            )
        } else {
            let u = (t - 0.5) * 2.0;
            (
                240.0 + (72.0 - 240.0) * u,
                205.0 + (160.0 - 205.0) * u,
                95.0 + (110.0 - 95.0) * u,
            )
        };
        format!("rgb({:.0},{:.0},{:.0})", r, g, b)
    };
    let text_tone = |v: f64| -> &'static str {
        let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
        if (0.35..0.65).contains(&t) {
            "hm-mid"
        } else {
            "hm-edge"
        }
    };

    // 最优格子（用于描边强调）
    let best = cells
        .values()
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(v, r)| (*v, r.params.clone()));

    let mut html = String::with_capacity(16 * 1024);
    html.push_str("<!DOCTYPE html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\">");
    html.push_str("<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">");
    let _ = write!(html, "<title>{}</title>", escape(&spec.title));
    html.push_str(STYLE);
    html.push_str(HEAT_STYLE);
    html.push_str("</head><body><main>");
    let _ = write!(
        html,
        "<header><p class=\"eyebrow\">PARAMETER PLATEAU</p><h1>{}</h1>\
         <p class=\"sub\">{}</p></header>",
        escape(&spec.title),
        escape(&spec.subtitle)
    );

    html.push_str("<section class=\"panel\"><h2>");
    let _ = write!(
        html,
        "{} × {} · 着色 {}（{}）",
        escape(&spec.x),
        escape(&spec.y),
        escape(spec.metric_label()),
        if spec.use_oos {
            "样本外"
        } else {
            "样本内"
        }
    );
    html.push_str("</h2>");

    if cells.is_empty() {
        html.push_str("<p class=\"empty\">没有可着色的结果：请检查网格轴名与优化输出。</p>");
        html.push_str("</section></main></body></html>");
        return html;
    }

    html.push_str("<div class=\"hm-wrap\"><table class=\"hm\">");
    let _ = write!(
        html,
        "<thead><tr><th class=\"hm-corner\">{} \\ {}</th>",
        escape(&spec.y),
        escape(&spec.x)
    );
    for x in &xs {
        let _ = write!(html, "<th>{}</th>", fmt_num(*x));
    }
    html.push_str("</tr></thead><tbody>");
    // 纵轴自上而下列出：习惯上「大参数在上」，与常见的平原图一致。
    for y in ys.iter().rev() {
        let _ = write!(html, "<tr><th class=\"hm-row\">{}</th>", fmt_num(*y));
        for x in &xs {
            match cells.get(&(x.to_bits(), y.to_bits())) {
                Some((v, r)) => {
                    let is_best = best
                        .as_ref()
                        .is_some_and(|(bv, bp)| bv == v && bp == &r.params);
                    let _ = write!(
                        html,
                        "<td class=\"{}{}\" style=\"background:{}\" title=\"{}\">{}</td>",
                        text_tone(*v),
                        if is_best { " hm-best" } else { "" },
                        color(*v),
                        escape(&fmt_params(&r.params)),
                        fmt_num(*v)
                    );
                }
                None => html.push_str("<td class=\"hm-empty\">—</td>"),
            }
        }
        html.push_str("</tr>");
    }
    html.push_str("</tbody></table></div>");

    // 图例：左差右好
    let _ = write!(
        html,
        "<div class=\"hm-legend\"><span>{}</span><i style=\"background:linear-gradient(90deg,{},{} 50%,{})\"></i><span>{}</span></div>",
        fmt_num(lo),
        color(lo),
        color((lo + hi) / 2.0),
        color(hi),
        fmt_num(hi)
    );

    if let Some((v, params)) = best {
        let _ = write!(
            html,
            "<p class=\"hm-note\">最优格：<b>{}</b>（{}={}）</p>",
            fmt_num(v),
            escape(&fmt_params(&params)),
            escape(spec.metric_label())
        );
    }
    html.push_str(
        "<p class=\"hm-note\">读法：颜色连成片的「平原」比孤立的「尖峰」稳健；\
         深色格 = 该参数组合样本外表现明显更差，属于悬崖区。</p>",
    );
    html.push_str("</section></main></body></html>");
    html
}

fn fmt_num(v: f64) -> String {
    if v.abs() >= 1000.0 {
        format!("{v:.0}")
    } else if v.abs() >= 10.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.2}")
    }
}

fn fmt_params(params: &std::collections::HashMap<String, f64>) -> String {
    let mut items: Vec<String> = params
        .iter()
        .map(|(k, v)| format!("{k}={}", fmt_num(*v)))
        .collect();
    items.sort();
    items.join(" ")
}

const HEAT_STYLE: &str = r#"<style>
.hm-wrap{overflow-x:auto}
table.hm{border-collapse:separate;border-spacing:3px;font-size:12px}
table.hm th{font-weight:600;color:#475467;padding:4px 8px;white-space:nowrap}
table.hm thead th{text-align:center}
table.hm th.hm-corner{text-align:right;color:#98a2b3;font-weight:500}
table.hm th.hm-row{text-align:right}
table.hm td{min-width:64px;height:38px;text-align:center;border-radius:5px;font-variant-numeric:tabular-nums}
table.hm td.hm-mid{color:#1d2939}
table.hm td.hm-edge{color:#fff}
table.hm td.hm-empty{background:#f2f4f7;color:#98a2b3}
table.hm td.hm-best{outline:2px solid #101828;outline-offset:-2px;font-weight:700}
.hm-legend{display:flex;align-items:center;gap:8px;margin:14px 0 4px;font-size:12px;color:#475467}
.hm-legend i{display:block;width:180px;height:10px;border-radius:5px}
.hm-note{margin:6px 0 0;font-size:13px;color:#475467;line-height:1.7}
.empty{color:#98a2b3}
</style>"#;

fn metric_rows(m: &Metrics) -> Vec<(String, String)> {
    vec![
        ("胜率".into(), fmt_pct(m.win_rate_pct)),
        ("盈亏比".into(), fmt_opt(m.payoff_ratio)),
        ("盈利因子".into(), fmt_opt(m.profit_factor)),
        ("恢复因子".into(), fmt_opt(m.recovery_factor)),
        ("交易笔数".into(), m.trade_count.to_string()),
        (
            "盈利 / 亏损笔数".into(),
            format!("{} / {}", m.win_count, m.loss_count),
        ),
        ("平均单笔盈亏".into(), format!("{:.2}", m.avg_trade_pnl)),
        ("最大单笔盈利".into(), format!("{:.2}", m.best_trade)),
        ("最大单笔亏损".into(), format!("{:.2}", m.worst_trade)),
        (
            "最长连胜 / 连亏".into(),
            format!("{} / {}", m.max_consecutive_wins, m.max_consecutive_losses),
        ),
        (
            "最大回撤金额".into(),
            format!("{:.2}", m.max_drawdown_amount),
        ),
        (
            "最大回撤持续".into(),
            format!("{} 根 bar", m.max_drawdown_days),
        ),
        ("平均保证金占用".into(), fmt_pct(m.exposure_pct)),
        ("手续费合计".into(), format!("{:.2}", m.commission_total)),
        ("滑点合计".into(), format!("{:.2}", m.slippage_total)),
        ("换手额".into(), format!("{:.2}", m.turnover)),
        ("手续费率".into(), format!("{:.4}%", m.fee_ratio_pct)),
        ("滑点率".into(), format!("{:.4}%", m.slippage_ratio_pct)),
    ]
}

fn card(html: &mut String, label: &str, value: String, cls: &str) {
    let _ = write!(
        html,
        "<div class=\"card\"><span>{}</span><strong class=\"{}\">{}</strong></div>",
        escape(label),
        cls,
        escape(&value)
    );
}

fn tone(v: f64) -> &'static str {
    if v > 0.0 {
        "pos"
    } else if v < 0.0 {
        "neg"
    } else {
        "neutral"
    }
}

fn fmt_pct(v: f64) -> String {
    format!("{v:.2}%")
}

fn fmt_opt(v: Option<f64>) -> String {
    match v {
        Some(x) if x.is_finite() => format!("{x:.2}"),
        Some(_) => "∞".into(),
        None => "—".into(),
    }
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// 把权益序列映射到 SVG 坐标。
fn series_points(points: &[EquityPoint], width: f64, height: f64) -> (Vec<(f64, f64)>, f64, f64) {
    let n = points.len();
    if n == 0 {
        return (Vec::new(), 0.0, 0.0);
    }
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in points {
        lo = lo.min(p.equity);
        hi = hi.max(p.equity);
    }
    if (hi - lo).abs() < 1e-9 {
        hi += 1.0;
        lo -= 1.0;
    }
    let pad = (hi - lo) * 0.08;
    let (lo, hi) = (lo - pad, hi + pad);
    let xs = |i: usize| {
        if n <= 1 {
            width / 2.0
        } else {
            i as f64 / (n - 1) as f64 * width
        }
    };
    let ys = |v: f64| height - (v - lo) / (hi - lo) * height;
    let pts = points
        .iter()
        .enumerate()
        .map(|(i, p)| (xs(i), ys(p.equity)))
        .collect();
    (pts, lo, hi)
}

fn equity_chart(points: &[EquityPoint]) -> String {
    let (w, h) = (720.0, 240.0);
    let (pts, lo, hi) = series_points(points, w, h);
    if pts.is_empty() {
        return "<p class=\"empty\">无权益数据</p>".into();
    }
    let line = pts
        .iter()
        .map(|(x, y)| format!("{x:.1},{y:.1}"))
        .collect::<Vec<_>>()
        .join(" ");
    let last = pts[pts.len() - 1];
    let area = format!("0,{h:.0} {line} {},{}", last.0, h);
    let mut out = String::new();
    let _ = write!(
        out,
        "<svg viewBox=\"0 0 {w} {h}\" preserveAspectRatio=\"none\" class=\"chart\">\
         <defs><linearGradient id=\"eq\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\">\
         <stop offset=\"0%\" stop-color=\"#22c55e\" stop-opacity=\".35\"/>\
         <stop offset=\"100%\" stop-color=\"#22c55e\" stop-opacity=\"0\"/></linearGradient></defs>\
         <path d=\"M {area} Z\" fill=\"url(#eq)\"/>\
         <polyline points=\"{line}\" fill=\"none\" stroke=\"#22c55e\" stroke-width=\"2\"/>"
    );
    let _ = write!(
        out,
        "<text x=\"4\" y=\"12\" class=\"axis\">{hi:.0}</text>\
         <text x=\"4\" y=\"{:.0}\" class=\"axis\">{lo:.0}</text></svg>",
        h - 4.0
    );
    out
}

fn drawdown_chart(points: &[EquityPoint]) -> String {
    let (w, h) = (720.0, 180.0);
    if points.is_empty() {
        return "<p class=\"empty\">无回撤数据</p>".into();
    }
    let mut peak = f64::NEG_INFINITY;
    let mut dd = Vec::with_capacity(points.len());
    let mut worst: f64 = 0.0;
    for p in points {
        peak = peak.max(p.equity);
        let v = if peak > 0.0 {
            (p.equity / peak - 1.0) * 100.0
        } else {
            0.0
        };
        worst = worst.min(v);
        dd.push(v);
    }
    if worst >= 0.0 {
        worst = -1.0;
    }
    let n = dd.len();
    let line = dd
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = if n <= 1 {
                w / 2.0
            } else {
                i as f64 / (n - 1) as f64 * w
            };
            let y = -v / worst.abs() * h;
            format!("{x:.1},{y:.1}")
        })
        .collect::<Vec<_>>()
        .join(" ");
    let area = format!("0,0 {line} {w},0");
    let mut out = String::new();
    let _ = write!(
        out,
        "<svg viewBox=\"0 0 {w} {h}\" preserveAspectRatio=\"none\" class=\"chart\">\
         <path d=\"M {area} Z\" fill=\"#ef444455\"/>\
         <polyline points=\"{line}\" fill=\"none\" stroke=\"#ef4444\" stroke-width=\"1.5\"/>\
         <text x=\"4\" y=\"12\" class=\"axis\">0%</text>\
         <text x=\"4\" y=\"{:.0}\" class=\"axis\">{worst:.2}%</text></svg>",
        h - 4.0
    );
    out
}

/// 一条指标序列：`(时间, 数值)`，缺失的 bar 已在采集侧跳过。
type Series = Vec<(NaiveDateTime, f64)>;

/// 抽取某个变量名的序列（价差、z、持仓手数等）。
fn series_of(points: &[IndicatorPoint], key: &str) -> Series {
    points
        .iter()
        .filter_map(|p| p.values.get(key).map(|v| (p.dt, *v)))
        .collect()
}

/// 等间隔降采样下标（保留末点），把内联 SVG 控制在可读体积。
fn downsample_indices(n: usize, max: usize) -> Vec<usize> {
    if n <= max {
        return (0..n).collect();
    }
    let step = (n as f64 / max as f64).ceil() as usize;
    let mut idx: Vec<usize> = (0..n).step_by(step.max(1)).collect();
    if idx.last() != Some(&(n - 1)) {
        idx.push(n - 1);
    }
    idx
}

/// 序列的时间跨度说明，顺带标注降采样情况。
fn series_caption(series: &Series, drawn: usize) -> String {
    let (Some((first, _)), Some((last, _))) = (series.first(), series.last()) else {
        return String::new();
    };
    let sampled = if drawn < series.len() {
        format!("，绘图降采样到 {drawn} 点")
    } else {
        String::new()
    };
    format!(
        "<p class=\"cap\">{} ~ {} · {} 个采样点{}</p>",
        first.format("%Y-%m-%d %H:%M"),
        last.format("%Y-%m-%d %H:%M"),
        series.len(),
        sampled
    )
}

/// 单条指标折线；`guides` 是横参考线（0、±2σ 等）。
fn indicator_chart(series: &Series, color: &str, height: f64, guides: &[f64]) -> String {
    let w = 720.0;
    let h = height;
    if series.is_empty() {
        return "<p class=\"empty\">无数据</p>".into();
    }
    let idx = downsample_indices(series.len(), 600);
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for &i in &idx {
        lo = lo.min(series[i].1);
        hi = hi.max(series[i].1);
    }
    for g in guides {
        lo = lo.min(*g);
        hi = hi.max(*g);
    }
    if (hi - lo).abs() < 1e-9 {
        hi += 1.0;
        lo -= 1.0;
    }
    let pad = (hi - lo) * 0.08;
    let (lo, hi) = (lo - pad, hi + pad);
    let n = series.len();
    let xs = |i: usize| {
        if n <= 1 {
            w / 2.0
        } else {
            i as f64 / (n - 1) as f64 * w
        }
    };
    let ys = |v: f64| h - (v - lo) / (hi - lo) * h;
    let line = idx
        .iter()
        .map(|&i| format!("{:.1},{:.1}", xs(i), ys(series[i].1)))
        .collect::<Vec<_>>()
        .join(" ");
    let mut out = String::new();
    let _ = write!(
        out,
        "<svg viewBox=\"0 0 {w} {h}\" preserveAspectRatio=\"none\" class=\"chart\">"
    );
    for g in guides {
        let y = ys(*g);
        let _ = write!(
            out,
            "<line x1=\"0\" y1=\"{y:.1}\" x2=\"{w}\" y2=\"{y:.1}\" stroke=\"#ffffff22\" stroke-dasharray=\"4 4\"/>\
             <text x=\"{:.0}\" y=\"{:.0}\" class=\"axis\">{g:.0}</text>",
            w - 20.0,
            (y - 3.0).max(10.0)
        );
    }
    let _ = write!(
        out,
        "<polyline points=\"{line}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"1.6\"/>\
         <text x=\"4\" y=\"12\" class=\"axis\">{hi:.1}</text>\
         <text x=\"4\" y=\"{:.0}\" class=\"axis\">{lo:.1}</text></svg>",
        h - 4.0
    );
    out
}

/// 双腿净持仓阶梯图：绿 = A 腿，红 = B 腿。
fn position_chart(a: &Series, b: &Series) -> String {
    let (w, h) = (720.0, 160.0);
    let n = a.len().max(b.len());
    if n == 0 {
        return "<p class=\"empty\">无持仓数据</p>".into();
    }
    let (mut lo, mut hi) = (0.0f64, 0.0f64);
    for (_, v) in a.iter().chain(b.iter()) {
        lo = lo.min(*v);
        hi = hi.max(*v);
    }
    if (hi - lo).abs() < 1e-9 {
        hi += 1.0;
        lo -= 1.0;
    }
    let pad = (hi - lo) * 0.1;
    let (lo, hi) = (lo - pad, hi + pad);
    let xs = |i: usize| {
        if n <= 1 {
            w / 2.0
        } else {
            i as f64 / (n - 1) as f64 * w
        }
    };
    let ys = |v: f64| h - (v - lo) / (hi - lo) * h;
    let zero_y = ys(0.0);
    let mut out = String::new();
    let _ = write!(
        out,
        "<svg viewBox=\"0 0 {w} {h}\" preserveAspectRatio=\"none\" class=\"chart\">\
         <line x1=\"0\" y1=\"{zero_y:.1}\" x2=\"{w}\" y2=\"{zero_y:.1}\" stroke=\"#ffffff22\"/>"
    );
    for (series, color) in [(a, "#22c55e"), (b, "#ef4444")] {
        if series.is_empty() {
            continue;
        }
        let idx = downsample_indices(series.len(), 600);
        // 持仓是离散变化：先横后竖画阶梯，避免斜线造成「仓位渐变」的错觉。
        let mut pts: Vec<(f64, f64)> = Vec::with_capacity(idx.len() * 2);
        let mut prev = series[idx[0]].1;
        for &i in &idx {
            let x = xs(i);
            pts.push((x, ys(prev)));
            let v = series[i].1;
            pts.push((x, ys(v)));
            prev = v;
        }
        let line = pts
            .iter()
            .map(|(x, y)| format!("{x:.1},{y:.1}"))
            .collect::<Vec<_>>()
            .join(" ");
        let _ = write!(
            out,
            "<polyline points=\"{line}\" fill=\"none\" stroke=\"{color}\" stroke-width=\"1.6\"/>"
        );
    }
    let _ = write!(
        out,
        "<text x=\"4\" y=\"12\" class=\"axis\">{hi:.0}</text>\
         <text x=\"4\" y=\"{:.0}\" class=\"axis\">{lo:.0}</text></svg>",
        h - 4.0
    );
    out
}

/// 从日志里提取换月移仓事件（同一时刻同一合约对只留一条）。
fn roll_events(result: &BacktestResult) -> Vec<(NaiveDateTime, String)> {
    let mut out: Vec<(NaiveDateTime, String)> = Vec::new();
    for log in &result.logs {
        let Some(rest) = log.message.split("换月移仓 ").nth(1) else {
            continue;
        };
        let pair = rest.split_whitespace().next().unwrap_or("");
        if pair.is_empty() {
            continue;
        }
        if !out.iter().any(|(ts, p)| *ts == log.ts && p == pair) {
            out.push((log.ts, pair.to_string()));
        }
    }
    out
}

/// 套利专用面板：价差/残差曲线、z-score、双腿持仓、换月移仓。
///
/// 非套利策略（没有 `variables`）或未开启指标采集时整段省略，
/// 报告保持原样，不出现空面板。
fn arbitrage_panels(result: &BacktestResult) -> String {
    // 价差策略的残差口径在不同实现里叫「价差」或「残差」，取先出现的那个。
    let spread_key = ["价差", "残差"]
        .into_iter()
        .find(|k| result.indicators.iter().any(|p| p.values.contains_key(*k)));
    let spread = spread_key
        .map(|k| series_of(&result.indicators, k))
        .unwrap_or_default();
    let z = series_of(&result.indicators, "z");
    let leg_a = series_of(&result.indicators, "A腿");
    let leg_b = series_of(&result.indicators, "B腿");
    let rolls = roll_events(result);
    if spread.is_empty() && z.is_empty() && leg_a.is_empty() && rolls.is_empty() {
        return String::new();
    }

    let mut html = String::new();
    if !spread.is_empty() || !z.is_empty() {
        html.push_str("<section class=\"panel\"><h2>价差与 z-score</h2>");
        if !spread.is_empty() {
            let label = spread_key.unwrap_or("价差");
            let _ = write!(html, "<h3>{}</h3>", escape(label));
            html.push_str(&indicator_chart(&spread, "#38bdf8", 170.0, &[0.0]));
            html.push_str(&series_caption(&spread, 600));
        }
        if !z.is_empty() {
            html.push_str("<h3>z-score</h3>");
            html.push_str(&indicator_chart(&z, "#a78bfa", 150.0, &[-2.0, 0.0, 2.0]));
            html.push_str(&series_caption(&z, 600));
        }
        html.push_str(
            "<p class=\"cap\">读法：z 越过 ±2 是开仓信号，价差回到均值附近（z 趋近 0）平仓；\
             |z| 长期不回归说明协整关系可能已断裂。</p></section>",
        );
    }

    if !leg_a.is_empty() || !leg_b.is_empty() {
        html.push_str("<section class=\"panel\"><h2>双腿持仓（净手数）</h2>");
        html.push_str(&position_chart(&leg_a, &leg_b));
        html.push_str(
            "<p class=\"cap\">绿 = A 腿，红 = B 腿。两腿方向相反才是对冲状态；\
             任一腿单独归零即断腿，报告末尾的成交与日志可复查补单过程。</p></section>",
        );
    }

    if !rolls.is_empty() {
        html.push_str(
            "<section class=\"panel\"><h2>换月移仓</h2>\
             <table class=\"trades\"><thead><tr><th>时间</th><th>合约对</th></tr></thead><tbody>",
        );
        for (ts, pair) in &rolls {
            let _ = write!(
                html,
                "<tr><td>{}</td><td>{}</td></tr>",
                ts.format("%Y-%m-%d %H:%M"),
                escape(pair)
            );
        }
        html.push_str(
            "</tbody></table><p class=\"cap\">移仓按「旧合约平仓 + 新合约同向开仓」两笔市价单执行，\
             两边各计一次滑点与手续费；换月缺口由真实价差自然产生，不做二次调整。</p></section>",
        );
    }
    html
}

/// 成本拆解：收益与成本分开看，才能判断价差收益是不是被腿差吃掉。
fn cost_panel(result: &BacktestResult, initial_balance: f64) -> String {
    let m = &result.metrics;
    let net = m.final_equity - initial_balance;
    let fees = m.commission_total;
    let slip = m.slippage_total;
    let cost = fees + slip;
    let gross = net + cost;
    let per_trade = if m.trade_count > 0 {
        cost / m.trade_count as f64
    } else {
        0.0
    };
    let pct_of = |v: f64, base: f64| {
        if base.abs() > 1e-9 {
            v / base * 100.0
        } else {
            0.0
        }
    };

    let mut html = String::from("<section class=\"panel\"><h2>成本拆解</h2>");
    html.push_str(&cost_chart(&[
        ("毛收益（收益+成本）", gross),
        ("手续费", -fees),
        ("滑点", -slip),
        ("净收益", net),
    ]));
    html.push_str("<table class=\"kv\"><tbody>");
    let mut row = |label: &str, value: String| {
        let _ = write!(
            html,
            "<tr><td>{}</td><td>{}</td></tr>",
            escape(label),
            value
        );
    };
    row("手续费合计", format!("{fees:.2} 元"));
    row(
        "手续费占换手额",
        format!("{:.3}%（换手额 {:.0} 元）", m.fee_ratio_pct, m.turnover),
    );
    row("滑点合计", format!("{slip:.2} 元"));
    row("滑点占换手额", format!("{:.3}%", m.slippage_ratio_pct));
    row(
        "成本合计",
        format!(
            "{cost:.2} 元（占初始资金 {:.2}%）",
            pct_of(cost, initial_balance)
        ),
    );
    row("单笔平均成本", format!("{per_trade:.2} 元"));
    row("毛收益", format!("{gross:.2} 元"));
    row(
        "净收益",
        format!("{net:.2} 元（{:.2}%）", m.total_return_pct),
    );
    html.push_str("</tbody></table>");
    html.push_str(
        "<p class=\"cap\">成本按绝对值显示（手续费/滑点取负号表示从权益扣除）。\
         双腿套利的成本主要在开平各一次的双边手续费，腿差越大滑点占比越高。</p></section>",
    );
    html
}

/// 横向条形：收益/成本量级对比，条长按绝对值缩放，颜色标注成本与盈亏。
fn cost_chart(rows: &[(&str, f64)]) -> String {
    let (w, h) = (720.0, 24.0 * rows.len() as f64 + 12.0);
    let label_w = 132.0;
    let plot_w = w - label_w - 78.0;
    let max_abs = rows
        .iter()
        .map(|(_, v)| v.abs())
        .fold(0.0f64, f64::max)
        .max(1.0);
    let mut out = String::new();
    let _ = write!(
        out,
        "<svg viewBox=\"0 0 {w} {h}\" preserveAspectRatio=\"none\" class=\"chart\">"
    );
    for (i, (label, v)) in rows.iter().enumerate() {
        let y = i as f64 * 24.0 + 7.0;
        let bw = (v.abs() / max_abs * plot_w).max(1.5);
        let color = if *v < 0.0 {
            "#ef4444"
        } else if label.starts_with("毛收益") || *label == "净收益" {
            "#22c55e"
        } else {
            "#f59e0b"
        };
        let _ = write!(
            out,
            "<text x=\"0\" y=\"{:.1}\" class=\"axis\">{}</text>\
             <rect x=\"{label_w:.0}\" y=\"{y:.1}\" width=\"{bw:.1}\" height=\"10\" rx=\"2\" fill=\"{color}\"/>\
             <text x=\"{:.1}\" y=\"{:.1}\" class=\"axis\">{v:.2}</text>",
            y + 9.0,
            escape(label),
            label_w + bw + 6.0,
            y + 9.0
        );
    }
    out.push_str("</svg>");
    out
}

fn monthly_chart(months: &[crate::metrics::MonthlyReturn]) -> String {
    if months.is_empty() {
        return "<p class=\"empty\">无月度数据</p>".into();
    }
    let (w, h) = (720.0, 160.0);
    let n = months.len();
    let max_abs = months
        .iter()
        .map(|m| m.return_pct.abs())
        .fold(0.0f64, f64::max)
        .max(1.0);
    let slot = w / n as f64;
    let bar_w = (slot * 0.62).max(2.0);
    let zero = h / 2.0;
    let mut out = String::new();
    let _ = write!(
        out,
        "<svg viewBox=\"0 0 {w} {h}\" preserveAspectRatio=\"none\" class=\"chart\">\
         <line x1=\"0\" y1=\"{zero}\" x2=\"{w}\" y2=\"{zero}\" stroke=\"#ffffff22\"/>"
    );
    for (i, m) in months.iter().enumerate() {
        let x = i as f64 * slot + (slot - bar_w) / 2.0;
        let hgt = (m.return_pct.abs() / max_abs * (h / 2.0 - 6.0)).max(0.5);
        let (y, color) = if m.return_pct >= 0.0 {
            (zero - hgt, "#22c55e")
        } else {
            (zero, "#ef4444")
        };
        let _ = write!(
            out,
            "<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{bar_w:.1}\" height=\"{hgt:.1}\" rx=\"1.5\" fill=\"{color}\"><title>{} {:.2}%</title></rect>",
            escape(&m.month),
            m.return_pct
        );
    }
    out.push_str("</svg>");
    out
}

const STYLE: &str = r#"<style>
:root{color-scheme:dark}
*{box-sizing:border-box}
body{margin:0;background:#0b0e14;color:#e6e9ef;font-family:"Segoe UI",system-ui,-apple-system,"Microsoft YaHei",sans-serif}
main{max-width:1180px;margin:0 auto;padding:36px 24px 64px}
header{margin-bottom:26px}
.eyebrow{letter-spacing:.22em;font-size:11px;color:#7c8798;margin:0 0 6px}
h1{font-size:26px;margin:0 0 8px;font-weight:650}
h2{font-size:15px;margin:0 0 14px;font-weight:600;color:#c8cfdb}
.sub{margin:0;color:#98a3b3;font-size:13px}
.cards{display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:12px;margin-bottom:18px}
.card{background:#121722;border:1px solid #1e2634;border-radius:10px;padding:14px 16px;display:flex;flex-direction:column;gap:8px}
.card span{font-size:12px;color:#8a95a7}
.card strong{font-size:22px;font-weight:650;font-variant-numeric:tabular-nums}
.pos{color:#22c55e}.neg{color:#ef4444}.neutral{color:#e6e9ef}
.grid{display:grid;grid-template-columns:1fr;gap:14px;margin-bottom:14px}
.panel{background:#121722;border:1px solid #1e2634;border-radius:10px;padding:18px;margin-bottom:14px;overflow:auto}
.chart{width:100%;height:auto;display:block}
.axis{fill:#6b7688;font-size:10px}
table{width:100%;border-collapse:collapse;font-size:12.5px;font-variant-numeric:tabular-nums}
th{text-align:left;color:#8a95a7;font-weight:500;padding:7px 10px;border-bottom:1px solid #1e2634;position:sticky;top:0;background:#121722}
td{padding:7px 10px;border-bottom:1px solid #171d28;white-space:nowrap}
.months{margin-top:12px}
.kv td:first-child{color:#8a95a7;width:42%}
.trades td,.trades th{font-size:12px}
.empty{color:#6b7688;font-size:13px}
.cap{color:#7c8798;font-size:12px;line-height:1.7;margin:8px 0 0}
.notes{color:#98a3b3;font-size:13px;line-height:1.8;margin:0;padding-left:18px}
h3{font-size:13px;color:#c8cfdb;margin:18px 0 8px}
footer{margin-top:26px;color:#66707f;font-size:12px;text-align:center}
</style>"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{DailyEquity, EquityPoint};
    use chrono::NaiveDate;
    use yixin_core::{Account, Money};

    fn point(day: u32, equity: f64) -> EquityPoint {
        let d = NaiveDate::from_ymd_opt(2026, 11, day).unwrap();
        EquityPoint {
            dt: d.and_hms_opt(15, 0, 0).unwrap(),
            trading_day: d,
            equity,
            balance: equity,
            unrealized: 0.0,
            margin: 0.0,
            available: equity,
        }
    }

    fn result() -> BacktestResult {
        let equity = vec![point(10, 100.0), point(11, 130.0), point(12, 110.0)];
        let daily = vec![
            DailyEquity {
                trading_day: NaiveDate::from_ymd_opt(2026, 11, 10).unwrap(),
                equity: 100.0,
                pnl: 0.0,
                commission: 0.0,
                trade_count: 0,
            },
            DailyEquity {
                trading_day: NaiveDate::from_ymd_opt(2026, 11, 11).unwrap(),
                equity: 130.0,
                pnl: 30.0,
                commission: 0.0,
                trade_count: 1,
            },
            DailyEquity {
                trading_day: NaiveDate::from_ymd_opt(2026, 11, 12).unwrap(),
                equity: 110.0,
                pnl: -20.0,
                commission: 0.0,
                trade_count: 1,
            },
        ];
        let metrics = Metrics::compute(
            Money::from_yuan(100.0),
            &equity,
            &daily,
            &[],
            Money::ZERO,
            Money::ZERO,
            Money::ZERO,
        );
        BacktestResult {
            metrics,
            equity,
            daily,
            trades: Vec::new(),
            orders: Vec::new(),
            logs: Vec::new(),
            risk_rejects: Vec::new(),
            final_account: Account::new(Money::from_yuan(110.0)),
            bars_processed: 3,
            confidence: None,
            monte_carlo: None,
            indicators: Vec::new(),
        }
    }

    #[test]
    fn html_contains_core_sections_and_escapes() {
        let html = render_html(
            &result(),
            &ReportMeta {
                instrument: "rb2601".into(),
                period: "2026-11-10 ~ 2026-11-12".into(),
                strategy: "ma_cross <x>".into(),
                initial_balance: 100.0,
                ..ReportMeta::default()
            },
        );
        assert!(html.contains("权益曲线"));
        assert!(html.contains("回撤曲线"));
        assert!(html.contains("绩效明细"));
        assert!(html.contains("月度收益"));
        assert!(html.contains("2026-11"));
        assert!(html.contains("ma_cross &lt;x&gt;"));
        assert!(!html.contains("ma_cross <x>"));
        // 单腿策略没有指标序列，套利面板整体省略，但成本拆解照常给。
        assert!(!html.contains("价差与 z-score"));
        assert!(!html.contains("双腿持仓"));
        assert!(html.contains("成本拆解"));
    }

    #[test]
    fn arbitrage_panels_draw_spread_z_and_positions() {
        let mut r = result();
        let base = NaiveDate::from_ymd_opt(2026, 11, 10)
            .unwrap()
            .and_hms_opt(15, 0, 0)
            .unwrap();
        for i in 0..5i64 {
            let mut values = std::collections::BTreeMap::new();
            values.insert("价差".to_string(), 10.0 + i as f64);
            values.insert("z".to_string(), -2.5 + i as f64);
            values.insert("A腿".to_string(), 1.0);
            values.insert("B腿".to_string(), -1.0);
            r.indicators.push(IndicatorPoint {
                dt: base + chrono::Duration::hours(i),
                values,
            });
        }
        r.logs.push(crate::config::LogEntry {
            ts: base,
            level: "INFO".into(),
            message: "换月移仓 rb2601→rb2605 BuyOpen 2手 @ 3010".into(),
        });

        let html = render_html(
            &r,
            &ReportMeta {
                instrument: "rb2601/rb2605".into(),
                initial_balance: 100.0,
                ..ReportMeta::default()
            },
        );
        assert!(html.contains("价差与 z-score"));
        assert!(html.contains("<h3>价差</h3>"));
        assert!(html.contains("双腿持仓（净手数）"));
        assert!(html.contains("换月移仓"));
        assert!(html.contains("rb2601→rb2605"));
        // 报告必须自包含：不引用外部脚本/样式/图片。
        assert!(!html.contains("<script"));
        assert!(!html.contains("http://"));
        assert!(!html.contains("https://"));
    }
}
