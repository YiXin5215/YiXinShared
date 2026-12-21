use std::collections::BTreeMap;

use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use yixin_core::{Money, TradingCalendar};
use yixin_risk::RiskLimits;

/// 回测配置。
#[derive(Debug, Clone)]
pub struct BacktestConfig {
    pub initial_balance: Money,
    /// 市价单滑点（tick），默认 1。
    pub slippage_ticks: i64,
    /// 平仓默认先平今（上期所/能源中心更常见）。
    pub close_today_first: bool,
    /// 是否启用事前风控。
    pub risk: Option<RiskLimits>,
    /// 回测结束时按最后收盘价强平，保证绩效口径完整。
    pub close_positions_at_end: bool,
    pub calendar: TradingCalendar,
    /// 单根 bar 的最大成交比例（占该 bar 成交量）。
    ///
    /// 0 表示不限制（全部成交，旧行为）。套利双腿流动性差异大，
    /// 全额成交会高估价差收益；设为 0.1 表示最多吃掉十分之一成交量。
    pub max_fill_participation: f64,
    /// 对锁保证金优惠比例（0~1）：期货多空对冲部分按比例减免，0 双边足额。
    ///
    /// 只影响本地账户（回测/模拟）；实盘 CTP 由交易所结算组合保证金。
    pub margin_discount: f64,
    /// 蒙特卡洛鲁棒性检验配置；`None` 表示不计算（默认关闭，避免无谓开销）。
    pub monte_carlo: Option<crate::monte_carlo::MonteCarloConfig>,
    /// 换月移仓计划（主连回测用），空表示不换月。
    pub rolls: Vec<RollPlan>,
    /// 双腿时序偏差：同一批订单里的「后一腿」比前一腿晚成交的撮合次数。
    ///
    /// 实盘两腿不是同时成交：先发的腿立刻吃到盘口，后发的腿往往要等下一个
    /// 价位甚至下一根 bar。回测里两腿同价同根成交，会系统性低估腿差成本，
    /// 价差策略的收益曲线因此偏乐观。0 表示关闭（旧行为）。
    pub leg_delay_bars: u32,
    /// 后一腿的额外滑点（tick）：叠加在全局 `slippage_ticks` 之上，
    /// 用来刻画「追价成交」的成本。0 表示不叠加。
    pub leg_delay_slip_ticks: i64,
    /// 是否采集策略运行期变量（价差/z/双腿持仓等），供报告绘图。
    ///
    /// 默认关闭：逐 bar 采集会有额外分配开销，只有导出报告时才需要。
    pub collect_indicators: bool,
}

/// 一次换月移仓：在 `trading_day` 当天开盘前把持仓从旧合约搬到新合约。
///
/// 主连 bar 已归一到品种代码（如 `rb`），引擎无法从 bar 本身分辨新旧合约，
/// 换月日只能由数据层给（`yixin_data::ContinuousResult::rolls`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollPlan {
    /// 换月发生的交易日：该日第一根 bar 之前执行移仓。
    pub trading_day: NaiveDate,
    /// 旧合约，如 `rb2601`（只用于日志与成交备注）。
    pub from: String,
    /// 新合约，如 `rb2605`。
    pub to: String,
    /// 换月缺口（tick），只用于日志：盈亏由真实平旧开新自然产生，不做二次调整。
    pub gap_ticks: i64,
}

impl Default for BacktestConfig {
    fn default() -> Self {
        BacktestConfig {
            initial_balance: Money::from_yuan(1_000_000.0),
            slippage_ticks: 1,
            close_today_first: true,
            risk: Some(RiskLimits {
                // 回测按 bar 时间判定，历史数据可能不在 session 内，默认不校验时段。
                enforce_sessions: false,
                ..RiskLimits::default()
            }),
            close_positions_at_end: true,
            calendar: TradingCalendar::default(),
            max_fill_participation: 0.0,
            margin_discount: 0.0,
            monte_carlo: None,
            rolls: Vec::new(),
            leg_delay_bars: 0,
            leg_delay_slip_ticks: 0,
            collect_indicators: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct EquityPoint {
    pub dt: NaiveDateTime,
    pub trading_day: NaiveDate,
    /// 动态权益（元）。
    pub equity: f64,
    pub balance: f64,
    pub unrealized: f64,
    pub margin: f64,
    pub available: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct DailyEquity {
    pub trading_day: NaiveDate,
    pub equity: f64,
    pub pnl: f64,
    pub commission: f64,
    pub trade_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct LogEntry {
    pub ts: NaiveDateTime,
    pub level: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
pub struct RiskRejectRecord {
    pub ts: NaiveDateTime,
    pub instrument: String,
    pub reason: String,
}

/// 一根 bar 上的策略运行期变量采样（报告绘图用）。
///
/// 只采集能解析成数值的变量（价差、z、双腿持仓等），
/// 「状态」这类文本变量不进序列，避免报告里出现无法成图的空洞。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
pub struct IndicatorPoint {
    pub dt: NaiveDateTime,
    /// 变量名 → 数值；按名称有序，便于前端与报告稳定取用。
    pub values: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub processed: usize,
    pub total: usize,
    pub current: Option<NaiveDateTime>,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
pub struct BacktestResult {
    pub metrics: crate::Metrics,
    pub equity: Vec<EquityPoint>,
    pub daily: Vec<DailyEquity>,
    pub trades: Vec<yixin_core::Trade>,
    pub orders: Vec<yixin_core::Order>,
    pub logs: Vec<LogEntry>,
    pub risk_rejects: Vec<RiskRejectRecord>,
    pub final_account: yixin_core::Account,
    pub bars_processed: usize,
    /// Sharpe / 年化收益的 95% bootstrap 置信区间（样本不足时为空）。
    #[serde(default)]
    pub confidence: Option<crate::stats::BootstrapCI>,
    /// 蒙特卡洛鲁棒性检验（未启用时为空）。
    #[serde(default)]
    pub monte_carlo: Option<crate::monte_carlo::MonteCarloStats>,
    /// 策略运行期变量序列（仅 `collect_indicators` 打开时非空）。
    ///
    /// 价差策略的「价差/残差」「z」「A腿」「B腿」都在这里，
    /// 报告用它画价差曲线、z-score 与双腿持仓图。
    #[serde(default)]
    pub indicators: Vec<IndicatorPoint>,
}
