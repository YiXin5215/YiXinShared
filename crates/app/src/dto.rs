//! 前后端共用的请求/响应结构。

use std::collections::HashMap;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use yixin_core::AccountId;
use yixin_core::ParamValue;
use yixin_engine::{OptResult, ParamGrid};

fn default_period() -> String {
    "1d".into()
}

/// 断腿补单次数的缺省值：1 根 bar（与策略层默认一致）。
fn default_repair_bars() -> usize {
    1
}

/// Diff 口径 B 腿对冲比例的缺省值（1 = 经典 A−B）。
fn default_hedge_ratio() -> f64 {
    1.0
}

/// 回测请求。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct BacktestRequest {
    pub instrument: String,
    /// 多品种组合回测的合约列表（含 `instrument`）。为空时退化为单合约回测。
    #[serde(default)]
    pub instruments: Vec<String>,
    #[serde(default = "default_period")]
    pub period: String,
    pub strategy: StrategyRef,
    #[serde(default)]
    pub from: Option<NaiveDate>,
    #[serde(default)]
    pub to: Option<NaiveDate>,
    #[serde(default)]
    pub initial_balance: Option<f64>,
    #[serde(default)]
    pub slippage_ticks: Option<i64>,
    /// 单根 bar 的最大成交比例（占该 bar 成交量），0/None 表示不限量。
    ///
    /// 多合约组合下各标的流动性差异大，全额成交会系统性高估收益；
    /// 0.1 表示最多吃掉该 bar 十分之一成交量。
    #[serde(default)]
    pub max_fill_participation: Option<f64>,
    /// 双腿时序偏差：同一批订单里后一腿比前一腿晚成交的撮合次数。
    ///
    /// 单位是「撮合机会」：K 线回测为 bar 数，tick 回测为 tick 数。
    /// 实盘两腿不会同时成交，回测同价同根成交会低估腿差成本；0/缺省为关闭。
    #[serde(default)]
    pub leg_delay_bars: Option<u32>,
    /// 后一腿额外滑点（tick），叠加在全局滑点之上；0/缺省为不叠加。
    #[serde(default)]
    pub leg_delay_slip_ticks: Option<i64>,
    /// 对锁保证金优惠比例（0~1）：期货多空对冲部分按比例减免，0/缺省为双边足额。
    ///
    /// 回测不计优惠会低估资金效率与收益率。只影响本地账户口径；实盘 CTP 由交易所结算。
    #[serde(default)]
    pub margin_discount: Option<f64>,
    /// 传给脚本策略的参数覆盖（也会覆盖双均线参数）。
    ///
    /// 数字参数参与归一化与扫参，文本参数（合约代码、方向）原样透传给脚本。
    #[serde(default)]
    #[ts(type = "Record<string, number | string>")]
    pub params: HashMap<String, ParamValue>,
    /// 是否使用 tick 级回测：读取 `ticks/` 落盘数据逐 tick 回放，
    /// 在 bar 边界（按 `period` 折算秒数）合成 K 线驱动 on_bar，tick 之间驱动 on_tick。
    #[serde(default)]
    #[ts(optional)]
    pub tick: Option<bool>,
    /// 是否附带蒙特卡洛鲁棒性检验（block bootstrap 重采样；默认关闭）。
    #[serde(default)]
    #[ts(optional)]
    pub monte_carlo: Option<bool>,
}

impl BacktestRequest {
    /// 是否走 tick 级回测通道（缺省 false，保持 K 线回测行为不变）。
    pub fn is_tick(&self) -> bool {
        self.tick.unwrap_or(false)
    }

    /// 回测涉及的合约列表：`instruments` 非空则用之，否则退化为单合约 `instrument`。
    pub fn instruments(&self) -> Vec<String> {
        if self.instruments.is_empty() {
            vec![self.instrument.clone()]
        } else {
            self.instruments.clone()
        }
    }

    /// 实际要加载/订阅的合约：显式列表 + 价差策略两腿（去重）。
    ///
    /// 回测的数据加载与实盘的行情订阅必须用同一份合约清单，
    /// 否则实盘只会订阅 A 腿，B 腿永远没有行情，套利策略在 `legs_in_sync`
    /// 处被永久挡住（表现为"策略跑着但一单不发"）。
    pub fn all_instruments(&self) -> Vec<String> {
        let mut instruments = self.instruments();
        if let Some((leg_a, leg_b)) = self.strategy.legs() {
            for leg in [leg_a, leg_b] {
                if !instruments.iter().any(|i| i == leg) {
                    instruments.push(leg.to_string());
                }
            }
        }
        instruments
    }
}

/// 交易会话启动请求：只含通道/回放与订阅参数，不含策略。
///
/// 会话不再自动创建策略：所有策略实例在会话启动后手动添加并持久化到
/// `config/instances.json`；这里的合约清单同时充当实例合约白名单。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct SessionRequest {
    /// 主合约：模拟盘的回放标的，也是 CTP 模式下的校验/断流监测标的。
    pub instrument: String,
    /// 自选行情合约：由 UI 从自选列表自动带入，与主合约一并回放/订阅；
    /// 已保存实例的合约由后端启动会话时再自动并入。
    #[serde(default)]
    pub instruments: Vec<String>,
    #[serde(default = "default_period")]
    pub period: String,
    #[serde(default)]
    pub from: Option<NaiveDate>,
    #[serde(default)]
    pub to: Option<NaiveDate>,
    #[serde(default)]
    pub initial_balance: Option<f64>,
    #[serde(default)]
    pub slippage_ticks: Option<i64>,
}

impl SessionRequest {
    /// 会话订阅/回放涉及的合约：主合约在前，其余按输入顺序去重。
    pub fn all_instruments(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for code in std::iter::once(&self.instrument).chain(self.instruments.iter()) {
            let code = code.trim();
            if !code.is_empty() && !out.iter().any(|c| c == code) {
                out.push(code.to_string());
            }
        }
        out
    }
}

/// 价差监控请求：与回测使用同一套数据加载与日期口径。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct SpreadPreviewRequest {
    pub leg_a: String,
    pub leg_b: String,
    #[serde(default = "default_period")]
    pub period: String,
    pub window: usize,
    #[serde(default)]
    pub from: Option<NaiveDate>,
    #[serde(default)]
    pub to: Option<NaiveDate>,
    /// 返回的尾部点数上限，默认 800。
    #[serde(default)]
    pub limit: Option<usize>,
    /// 价差口径：`diff`（默认）= A-B 固定 1:1；`ols` = 协整残差 A-βB。
    #[serde(default)]
    pub mode: Option<String>,
    /// 价格空间：留空或 `linear` 用 A-B；`log` 用 ln A - ln B（比值口径）。
    #[serde(default)]
    pub price_space: Option<String>,
    /// diff 口径的 B 腿对冲比例（价差 = A − 比例×B）；None = 1。
    #[serde(default)]
    pub hedge_ratio: Option<f64>,
    /// ols 口径的 Kalman 过程噪声（>0 启用流式 β）；None = 滚动 OLS。
    #[serde(default)]
    pub kalman_q: Option<f64>,
}

/// 单根对齐后的价差。`z` 为使用历史窗口（不含当前样本）计算的标准分。
/// `open/high/low/close` 为两腿 OHLC 合成的价差 K 线，`spread` 与 `close` 同值。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct SpreadPoint {
    pub dt: String,
    pub spread: f64,
    pub z: Option<f64>,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    /// A 腿该时刻收盘价（真实报价，未做价格空间变换）；双腿价格副图用。
    #[serde(default)]
    pub a: Option<f64>,
    /// B 腿该时刻收盘价（真实报价，未做价格空间变换）。
    #[serde(default)]
    pub b: Option<f64>,
}

/// 最新一根对齐价差的统计；窗口标准差为 0 时 `z` 为空，策略会跳过该点。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct SpreadLatest {
    pub dt: String,
    pub spread: f64,
    pub mean: f64,
    /// 历史窗口样本标准差（分母 n-1），与策略同口径。
    pub std: f64,
    pub z: Option<f64>,
    /// 对冲比率：`diff` 口径为 1 或自定义比例，`ols` 口径为滚动/Kalman 估计值。
    pub beta: f64,
    /// 均值回归半衰期（bar 数）；无法估计（价差不回归）时为空。
    pub half_life: Option<f64>,
    /// 残差 ADF t 值（协整检验）：越负越像均值回归，5% 临界约 -2.86，1% 约 -3.43。
    pub coint_t: Option<f64>,
}

/// 价差监控结果。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct SpreadPreview {
    pub leg_a: String,
    pub leg_b: String,
    pub period: String,
    pub window: usize,
    /// 两腿按时间戳对齐后的样本数。
    pub aligned: usize,
    /// 生效的价格空间：`linear` 或 `log`（比值口径下 `spread` 是 ln A - ln B）。
    pub price_space: String,
    pub bars_a: usize,
    pub bars_b: usize,
    pub first: Option<String>,
    pub last: Option<String>,
    pub latest: Option<SpreadLatest>,
    pub points: Vec<SpreadPoint>,
}

/// 脚本参数的声明（脚本顶层 `params` 的名称、类型与默认值），供参数表单生成控件。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct ScriptParamSpec {
    pub name: String,
    /// 参数类型：`number`（参与扫参）或 `text`（原样透传）。
    pub kind: String,
    /// 数字参数的默认值。
    pub default_number: Option<f64>,
    /// 文本参数的默认值。
    pub default_text: Option<String>,
}

/// 实盘策略实例配置：持久化到 `config/instances.json`，会话启动时自动恢复。
///
/// 多实例共享同一账户与风控；单实例出错只停用自身，不影响其他实例。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct StrategyInstanceSpec {
    /// 实例名（UI 展示与日志定位）。
    pub name: String,
    /// 策略：脚本名或内置策略及其参数。
    pub strategy: StrategyRef,
    /// 该实例交易的合约；必须都在会话订阅清单内，否则收不到行情。
    #[serde(default)]
    pub instruments: Vec<String>,
    /// 传给策略的参数覆盖；数字参数参与扫参，文本参数原样透传给脚本。
    #[serde(default)]
    #[ts(type = "Record<string, number | string>")]
    pub params: HashMap<String, ParamValue>,
    /// 是否参与事件驱动；出错自动停用后可重新启用。
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    /// 组合预算组名（与 `AppConfig.groups[].name` 对应）；空表示不归组。
    #[serde(default)]
    pub group: Option<String>,
}

fn default_enabled() -> bool {
    true
}

/// 策略引用：内置双均线，或 `strategies/<name>.rhai`。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StrategyRef {
    SmaCross {
        fast: usize,
        slow: usize,
        lots: i64,
    },
    /// 唐奇安通道突破。
    Breakout {
        entry: usize,
        exit: usize,
        lots: i64,
    },
    /// 跨品种套利：双腿价差 z-score 均值回归（需配合 `instruments` 传两腿合约）。
    Spread {
        leg_a: String,
        leg_b: String,
        window: usize,
        entry_z: f64,
        exit_z: f64,
        lots: i64,
        /// 价格空间：`linear`（默认）或 `log`（比值口径）。
        #[serde(default)]
        price_space: Option<String>,
        /// 反向止损 |z|，0 关闭。
        #[serde(default)]
        stop_z: f64,
        /// 最大持仓 bar 数，0 不限。
        #[serde(default)]
        max_hold: usize,
        /// 最小回归空间（价格单位），0 不检查。
        #[serde(default)]
        min_edge: f64,
        /// 半衰期上限（bar 数），0 不检查。
        #[serde(default)]
        max_half_life: usize,
        /// 止损后冷却（bar 数），0 不冷却。
        #[serde(default)]
        cooldown: usize,
        /// 断腿补单次数（bar），0 表示不补直接强平。
        #[serde(default = "default_repair_bars")]
        repair_bars: usize,
        /// 对冲比率相对漂移上限（0.3 = 30%），超过暂停开新仓；0 不检查。
        #[serde(default)]
        beta_drift: f64,
        /// 协整门禁：残差 ADF t 需 <= 该值才开仓（负数，5% 临界约 -2.86）；0 关闭。
        #[serde(default)]
        coint_t: f64,
        /// 单组合最大浮亏（元）：两腿浮动盈亏合计跌破该值立即熔断平仓；0 关闭。
        #[serde(default)]
        max_loss: f64,
    },
    /// 跨品种协整套利：滚动 OLS 对冲比率 + 残差 z-score（两腿手数按比率缩放）。
    SpreadOls {
        leg_a: String,
        leg_b: String,
        window: usize,
        entry_z: f64,
        exit_z: f64,
        /// B 腿基准手数。
        lots: i64,
        /// 单腿手数上限。
        max_lots: i64,
        #[serde(default)]
        price_space: Option<String>,
        #[serde(default)]
        stop_z: f64,
        #[serde(default)]
        max_hold: usize,
        #[serde(default)]
        min_edge: f64,
        #[serde(default)]
        max_half_life: usize,
        /// 止损后冷却（bar 数），0 不冷却。
        #[serde(default)]
        cooldown: usize,
        /// 断腿补单次数（bar），0 表示不补直接强平。
        #[serde(default = "default_repair_bars")]
        repair_bars: usize,
        /// 对冲比率相对漂移上限（0.3 = 30%），超过暂停开新仓；0 不检查。
        #[serde(default)]
        beta_drift: f64,
        /// 协整门禁：残差 ADF t 需 <= 该值才开仓（负数，5% 临界约 -2.86）；0 关闭。
        #[serde(default)]
        coint_t: f64,
        /// 单组合最大浮亏（元）：两腿浮动盈亏合计跌破该值立即熔断平仓；0 关闭。
        #[serde(default)]
        max_loss: f64,
        /// Kalman 流式 β 的过程噪声（>0 启用），0 = 滚动 OLS。
        #[serde(default)]
        kalman_q: f64,
    },
    /// 跨品种固定价差套利：价差越过绝对阈值开仓、回归平仓（无统计窗口）。
    SpreadFixed {
        leg_a: String,
        leg_b: String,
        entry_spread: f64,
        exit_spread: f64,
        lots: i64,
        /// B 腿对冲比例：价差 = A − 比例×B；1 即经典 1:1。
        #[serde(default = "default_hedge_ratio")]
        hedge_ratio: f64,
        /// 反向止损价差（价格单位），0 关闭。
        #[serde(default)]
        stop_spread: f64,
        /// 最大持仓 bar 数，0 不限。
        #[serde(default)]
        max_hold: usize,
        /// 止损后冷却（bar 数），0 不冷却。
        #[serde(default)]
        cooldown: usize,
        /// 断腿补单次数（bar），0 表示不补直接强平。
        #[serde(default = "default_repair_bars")]
        repair_bars: usize,
        /// 单组合最大浮亏（元）：两腿浮动盈亏合计跌破该值立即熔断平仓；0 关闭。
        #[serde(default)]
        max_loss: f64,
    },
    Script {
        name: String,
    },
}

impl StrategyRef {
    /// 策略种类标识，与 serde 的 `kind` 标签保持一致，供模块工厂注册表分发。
    pub fn kind(&self) -> &'static str {
        match self {
            StrategyRef::SmaCross { .. } => "sma_cross",
            StrategyRef::Breakout { .. } => "breakout",
            StrategyRef::Spread { .. } => "spread",
            StrategyRef::SpreadOls { .. } => "spread_ols",
            StrategyRef::SpreadFixed { .. } => "spread_fixed",
            StrategyRef::Script { .. } => "script",
        }
    }

    /// 价差类策略的两腿（A 腿在前）；单腿策略返回 `None`。
    ///
    /// 数据加载、行情订阅与报告元信息都依赖这份映射，集中在此避免各模块
    /// 各自 match 策略变体、新增价差策略时漏改。
    pub fn legs(&self) -> Option<(&str, &str)> {
        match self {
            StrategyRef::Spread { leg_a, leg_b, .. }
            | StrategyRef::SpreadOls { leg_a, leg_b, .. }
            | StrategyRef::SpreadFixed { leg_a, leg_b, .. } => Some((leg_a, leg_b)),
            _ => None,
        }
    }
}

/// 参数优化请求：在 `base` 之上扫 `grid`。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct OptimizeRequest {
    pub base: BacktestRequest,
    pub grid: ParamGrid,
    /// 样本内比例（0~1）。设置后启用 walk-forward：前 `split` 段调参，
    /// 后段做样本外验证，并用样本外表现排序。
    #[serde(default)]
    pub split: Option<f64>,
    /// walk-forward 折数：缺省 1（等价于旧的一刀切 split）。
    ///
    /// 大于 1 时走锚定多折：样本内从历史起点逐步扩张，剩余的样本外区间等分成
    /// 若干折，每折单独验证并聚合，能看出参数在「不同时间段」是否都成立。
    #[serde(default)]
    #[ts(optional)]
    pub folds: Option<usize>,
    /// 优化方式：`grid`（默认，网格全扫）或 `random`（随机搜索，按各参数轴
    /// 的候选值区间均匀采样，确定性可复现）。
    #[serde(default)]
    #[ts(optional)]
    pub mode: Option<String>,
    /// 随机搜索的采样次数（`mode = "random"` 时生效，默认 128）。
    #[serde(default)]
    #[ts(optional)]
    pub samples: Option<usize>,
    /// 随机搜索的随机种子（默认 42；同一种子在任何机器上产生同一参数组合）。
    #[serde(default)]
    #[ts(optional)]
    pub seed: Option<u64>,
    /// 遗传算法：种群规模（默认 32）。
    #[serde(default)]
    #[ts(optional)]
    pub population_size: Option<usize>,
    /// 遗传算法：迭代代数（默认 10）。
    #[serde(default)]
    #[ts(optional)]
    pub generations: Option<usize>,
    /// 遗传算法：交叉概率（默认 0.8）。
    #[serde(default)]
    #[ts(optional)]
    pub crossover_rate: Option<f64>,
    /// 遗传算法：变异概率（默认 0.1）。
    #[serde(default)]
    #[ts(optional)]
    pub mutation_rate: Option<f64>,
}

/// 参数优化响应。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct OptimizeResponse {
    pub combos: usize,
    pub results: Vec<OptResult>,
    pub elapsed_ms: u64,
    /// 参数敏感性：按参数轴聚合评分（best/mean/std），判断结果对参数的稳健性。
    #[serde(default)]
    #[ts(optional)]
    pub sensitivity: Option<Vec<yixin_engine::AxisSensitivity>>,
}

/// 数据集信息。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct DataResponse {
    pub dataset: String,
    pub bars: usize,
    pub first: Option<String>,
    pub last: Option<String>,
    pub missing_weekdays: usize,
}

/// 用新浪行情增量更新数据集的结果。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct SinaUpdate {
    pub dataset: String,
    /// 新增的 K 线数量（时间戳严格大于更新前最后一根）。
    pub added: usize,
    pub last_before: Option<String>,
    pub last_after: Option<String>,
    /// 新浪本次返回的最早一根，用于判断缺口是否超出源覆盖范围。
    pub source_from: Option<String>,
    /// 缺口超出新浪覆盖范围时的提示。
    pub warning: Option<String>,
}

/// 东财合约清单条目。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct ContractRow {
    pub exchange: String,
    pub code: String,
    /// 合约标识（`交易所.合约`，如 `SHFE.rb2601`）。
    #[serde(default)]
    pub instrument: String,
    pub name: String,
}

/// 数据集详情（数据管理页一次性拉取，避免逐个数据集请求）。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct DatasetDetail {
    pub dataset: String,
    pub instrument: String,
    /// 合约名称（品种中文名，取自合约规格；未知时为空串）。
    #[serde(default)]
    pub name: String,
    pub period: String,
    pub bars: usize,
    pub trading_days: usize,
    pub first: Option<String>,
    pub last: Option<String>,
    pub missing_weekdays: usize,
    /// 连续缺失的工作日区间。
    pub gaps: Vec<yixin_data::Gap>,
    pub files: usize,
    pub bytes: u64,
    pub years: Vec<i32>,
}

/// 数据集就绪度：回测 / 模拟盘开工前的统一预检结果。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct DatasetReadiness {
    /// 数据集标识 `<instrument>/<period>`。
    pub dataset: String,
    pub instrument: String,
    /// 合约名称（品种中文名，取自合约规格；未知时为空串）。
    #[serde(default)]
    pub name: String,
    /// 请求周期（可能是合成周期）。
    pub period: String,
    /// 实际读取的落盘周期：1m / 1d。
    pub source_period: String,
    pub exists: bool,
    pub bars: usize,
    pub trading_days: usize,
    pub first: Option<String>,
    pub last: Option<String>,
    /// 连续缺失的工作日区间数量（未扣节假日）。
    pub gaps: usize,
    pub missing_weekdays: usize,
    /// 请求起始日是否被数据覆盖。
    pub covers_from: bool,
    /// 请求结束日是否被数据覆盖。
    pub covers_to: bool,
    /// `ok` / `warning` / `error`。
    pub level: String,
    pub messages: Vec<String>,
}

/// 实时 tick 采集统计：一个交易日、一个合约一行。
///
/// tick 是独立于 K 线的原始数据，落在 `<数据目录>/ticks/<YYYYMMDD>/`；
/// 这里只统计文件与条数，不返回逐笔明细。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct TickDayInfo {
    /// 交易日 `YYYY-MM-DD`。
    pub day: String,
    pub instrument: String,
    /// 该日该合约的 Parquet 文件数（含未合并小文件）。
    pub files: usize,
    /// tick 条数（读 Parquet 元数据）。
    pub ticks: usize,
    pub bytes: u64,
}

/// 删除数据的影响统计。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
pub struct DeleteReport {
    pub files_removed: usize,
    pub files_rewritten: usize,
    pub bars_removed: usize,
    pub bytes_freed: u64,
}

impl From<yixin_data::DeleteStat> for DeleteReport {
    fn from(s: yixin_data::DeleteStat) -> Self {
        DeleteReport {
            files_removed: s.files_removed,
            files_rewritten: s.files_rewritten,
            bars_removed: s.bars_removed,
            bytes_freed: s.bytes_freed,
        }
    }
}

/// 清空行情数据库的影响统计。
///
/// 仅涉及行情文件（K 线与 tick），订单/持仓记录不在清理范围内。
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[serde(default)]
pub struct ClearReport {
    /// 清理范围：`all` / `bars` / `ticks`。
    pub scope: String,
    /// 是否为预览：true 表示未真正删除。
    pub dry_run: bool,
    /// 涉及的数据集数量（仅 K 线）。
    pub datasets: usize,
    /// 删除的文件数（K 线 + tick）。
    pub files: usize,
    /// 删除的 K 线根数。
    pub bars: usize,
    /// 删除的 tick 条数。
    pub tick_rows: usize,
    /// 释放的字节数。
    pub bytes: u64,
}

/// 数据集导出结果。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct ExportReport {
    /// 数据集标识 `<instrument>/<period>`。
    pub dataset: String,
    /// 导出格式：`csv` 或 `parquet`。
    pub format: String,
    /// 导出文件的绝对路径。
    pub path: String,
    /// 导出的 K 线根数。
    pub bars: usize,
    /// 导出文件占用的字节数。
    pub bytes: u64,
    /// 导出数据的起止时间。
    pub first: Option<String>,
    pub last: Option<String>,
}

/// 单数据集巡检摘要。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct DatasetQualitySummary {
    /// 数据集标识 `<instrument>/<period>`。
    pub dataset: String,
    pub bars: usize,
    pub trading_days: usize,
    /// 没有 Error 级问题为 true。
    pub ok: bool,
    /// 错误条数（按问题命中数累计）。
    pub errors: usize,
    /// 警告条数（按问题命中数累计）。
    pub warnings: usize,
    /// 首条问题摘要；无问题时为空。
    pub first_issue: Option<String>,
}

/// 整库巡检报告：逐个数据集校验，单个损坏不中断整体。
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
pub struct StoreQualityReport {
    pub items: Vec<DatasetQualitySummary>,
    /// 已完成校验的数据集数。
    pub checked: usize,
    /// 读取失败被跳过的数据集数。
    pub skipped: usize,
    /// 全部数据集的错误条数合计。
    pub errors: usize,
    /// 全部数据集的警告条数合计。
    pub warnings: usize,
}

/// 数据审计拍到的可疑数据集：只做标记，不删除任何数据。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataAuditSuspect {
    /// 数据集标识 `<instrument>/<period>`。
    pub dataset: String,
    pub instrument: String,
    pub period: String,
    pub bars: usize,
    pub trading_days: usize,
    pub errors: usize,
    pub warnings: usize,
    /// 命中的问题码。
    pub codes: Vec<String>,
    /// 问题详情（人类可读，已截断）。
    pub issues: Vec<String>,
    /// 可疑区间（按该数据集在请求区间内的实际覆盖）。
    pub from: Option<String>,
    pub to: Option<String>,
}

/// tick 覆盖率：每合约一行，用来判断能否用 tick 回放。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TickCoverage {
    pub instrument: String,
    /// 1m K 线覆盖的交易日数。
    pub bar_days: usize,
    /// tick 覆盖的交易日数。
    pub tick_days: usize,
    /// 有 K 线但没有 tick 的交易日数：能回放 bar，不能回放 tick。
    pub bar_without_tick: usize,
    /// 无 K 线有 tick 的交易日：可由 tick 合成，直接 bar 回放会缺数据。
    pub tick_without_bar: Vec<String>,
    /// 区间内既无 K 线也无 tick 的工作日：完全缺数据。
    pub empty_days: Vec<String>,
}

/// 数据审计报告。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DataAuditReport {
    pub from: Option<String>,
    pub to: Option<String>,
    /// 已审计的数据集数。
    pub scanned: usize,
    /// 读取失败被跳过的数据集数。
    pub skipped: usize,
    /// 可疑数据集清单（写入旁路清单，供回测前置提示）。
    pub suspects: Vec<DataAuditSuspect>,
    /// tick 覆盖率。
    pub coverage: Vec<TickCoverage>,
    /// 旁路清单落盘路径。
    pub manifest: Option<String>,
    pub messages: Vec<String>,
}

/// 可疑数据清理结果；`dry_run` 为 true 时只统计不删除。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AuditCleanReport {
    pub dry_run: bool,
    pub datasets: usize,
    pub bars_removed: usize,
    /// 逐数据集处理摘要。
    pub items: Vec<String>,
}

/// 批量 CSV 导入的单个文件目标（命令层从多选文件解析出合约/周期）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CsvImportItem {
    pub instrument: String,
    pub period: String,
    pub path: String,
}

/// 批量 CSV 导入的单个文件结果。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct ImportFileResult {
    /// 源文件绝对路径。
    pub path: String,
    /// 目标数据集 `<instrument>/<period>`。
    pub dataset: String,
    /// 是否导入成功。
    pub ok: bool,
    /// 成功时写入的 K 线数量。
    pub bars: usize,
    /// 失败原因；成功时为空。
    pub error: Option<String>,
}

/// 批量 CSV 导入汇总：单个文件失败不中断其余文件。
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
pub struct BatchImportReport {
    pub files: Vec<ImportFileResult>,
    /// 成功导入的文件数。
    pub succeeded: usize,
    /// 失败的文件数。
    pub failed: usize,
    /// 成功写入的 K 线合计。
    pub bars: usize,
    /// 任务是否被取消（取消后剩余文件不再处理）。
    pub cancelled: bool,
}

/// 回测概览（给列表页用，不传逐 bar 权益）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestSummary {
    pub instrument: String,
    pub period: String,
    pub bars: usize,
    pub trade_count: usize,
    pub final_equity: f64,
    pub total_return_pct: f64,
    pub max_drawdown_pct: f64,
    pub sharpe: Option<f64>,
}

/// 策略文件信息。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct StrategyInfo {
    pub name: String,
    pub path: String,
    pub bytes: usize,
}

/// 策略版本快照。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyVersion {
    pub name: String,
    pub version: u64,
    /// 源码 sha256（回测结果据此绑定到具体版本）。
    pub sha256: String,
    /// 快照创建时间（RFC 3339）。
    pub created_at: String,
    pub bytes: usize,
}

// ---- 群组下单（一带多）边界 DTO ----
//
// 请求侧形状在 `core::group`（UI 与服务层共用）；这里是服务层回推给
// 前端的进度/终态契约，事件名见架构方案 §6.4。前端只展示，不做合并计算。

/// 群组父单状态机（架构方案 §5.3）。
///
/// `Mixed` 只可能出现在父单：子单终态不一致（如部分成交 + 部分拒单）时
/// 必须人工可见，不允许静默归并成单一状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum GroupOrderState {
    Pending,
    Working,
    Filled,
    Partial,
    Cancelled,
    Rejected,
    Mixed,
}

/// 逐户拒绝来源：区分「事前预检拒绝」与「引擎本地软拒单」。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RejectSource {
    /// 逐户预检未通过（会话非 Ready、账户风控、可用资金、平今属性等）。
    Precheck,
    /// `place` 返回 `Ok(None)`：本地校验/风控软拒单（常态路径，不是异常）。
    SoftReject,
}

/// 逐户拒绝记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RejectedAccount {
    /// 被拒绝的账户。
    pub account: AccountId,
    /// 拒绝原因；软拒单取 `LiveSnapshot.last_reject` 原文。
    pub reason: String,
    /// 拒绝来源。
    pub source: RejectSource,
}

/// 群组单逐户子单进度。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GroupChildOrder {
    /// 子单所属账户。
    pub account: AccountId,
    /// 分配手数；0 表示预检未通过、未下单。
    pub qty: i64,
    /// 已成交手数。
    pub filled_qty: i64,
    /// 子单当前状态（父单独有的 `Mixed` 不适用于子单）。
    pub state: GroupOrderState,
    /// 该账户会话内订单号；预检拒绝或软拒单时为空。
    pub order_id: Option<u64>,
    /// 子单异常说明（软拒单原因、撤单失败原因等）。
    pub reason: Option<String>,
}

/// 群组父单进度（事件 `group-progress:<group_tag>` 载荷）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GroupProgress {
    /// 父单标签。
    pub group_tag: String,
    /// 父单当前状态。
    pub state: GroupOrderState,
    /// 计划总手数（各子单 `qty` 之和，不含被拒账户）。
    pub total_qty: i64,
    /// 已成交总手数。
    pub filled_qty: i64,
    /// 逐户子单进度。
    pub children: Vec<GroupChildOrder>,
    /// 被拒账户及原因。
    pub rejected: Vec<RejectedAccount>,
}

/// 群组父单终态（事件 `group-finished:<group_tag>` 载荷）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GroupResult {
    /// 父单标签。
    pub group_tag: String,
    /// 终态（含 `Mixed`）。
    pub state: GroupOrderState,
    /// 计划总手数。
    pub total_qty: i64,
    /// 已成交总手数。
    pub filled_qty: i64,
    /// 逐户子单终态。
    pub children: Vec<GroupChildOrder>,
    /// 被拒账户及原因（预检 + 软拒单）。
    pub rejected: Vec<RejectedAccount>,
    /// 终态时间（RFC 3339）。
    pub finished_at: String,
}

#[cfg(test)]
mod tests {
    use super::{
        GroupChildOrder, GroupOrderState, GroupProgress, GroupResult, RejectSource,
        RejectedAccount, SessionRequest,
    };
    use yixin_core::AccountId;

    #[test]
    fn session_instruments_keep_primary_first_and_dedupe() {
        let req = SessionRequest {
            instrument: "SHFE.rb2601".into(),
            instruments: vec![" SHFE.hc2601 ".into(), "SHFE.rb2601".into(), "".into()],
            period: "1d".into(),
            from: None,
            to: None,
            initial_balance: None,
            slippage_ticks: None,
        };
        assert_eq!(
            req.all_instruments(),
            vec!["SHFE.rb2601".to_string(), "SHFE.hc2601".to_string()]
        );
    }

    fn account(raw: &str) -> AccountId {
        AccountId::new(raw).expect("合法账户标识")
    }

    fn sample_progress() -> GroupProgress {
        GroupProgress {
            group_tag: "grp-001".into(),
            state: GroupOrderState::Partial,
            total_qty: 6,
            filled_qty: 3,
            children: vec![
                GroupChildOrder {
                    account: account("acct-a"),
                    qty: 3,
                    filled_qty: 3,
                    state: GroupOrderState::Filled,
                    order_id: Some(11),
                    reason: None,
                },
                GroupChildOrder {
                    account: account("acct-b"),
                    qty: 3,
                    filled_qty: 0,
                    state: GroupOrderState::Rejected,
                    order_id: None,
                    reason: Some("超出账户持仓限额".into()),
                },
            ],
            rejected: vec![RejectedAccount {
                account: account("acct-b"),
                reason: "超出账户持仓限额".into(),
                source: RejectSource::SoftReject,
            }],
        }
    }

    #[test]
    fn group_progress_roundtrip() {
        let progress = sample_progress();
        let json = serde_json::to_string(&progress).expect("序列化群组进度");
        let back: GroupProgress = serde_json::from_str(&json).expect("反序列化群组进度");
        assert_eq!(back, progress);
        assert!(json.contains("\"source\":\"soft_reject\""), "{json}");
        assert!(json.contains("\"state\":\"partial\""), "{json}");
    }

    #[test]
    fn group_result_roundtrip_keeps_mixed_state() {
        let result = GroupResult {
            group_tag: "grp-001".into(),
            state: GroupOrderState::Mixed,
            total_qty: 6,
            filled_qty: 3,
            children: sample_progress().children,
            rejected: sample_progress().rejected,
            finished_at: "2026-12-13T15:00:00+08:00".into(),
        };
        let json = serde_json::to_string(&result).expect("序列化群组终态");
        assert!(json.contains("\"state\":\"mixed\""), "{json}");
        let back: GroupResult = serde_json::from_str(&json).expect("反序列化群组终态");
        assert_eq!(back, result);
    }

    #[test]
    fn rejected_account_rejects_invalid_account_id() {
        let json = r#"{"account":"a:b","reason":"x","source":"precheck"}"#;
        assert!(serde_json::from_str::<RejectedAccount>(json).is_err());
    }
}
