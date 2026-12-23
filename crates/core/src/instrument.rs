//! 合约标识：全项目统一使用「交易所.合约」写法，如 `SHFE.rb2601`、`CZCE.MA605`。
//!
//! - 规范化文本形态是 `交易所.合约`，[`Display`]、序列化、落盘目录、对外 DTO、
//!   前端字符串全部是这一种写法，跨交易所的同名代码不会混淆；
//! - 输入保持宽松：`rb2601`（交易所由品种前缀推断）、`RB2601`、`ma2605`
//!   都能解析，输出一律折回带交易所的规范形态；
//! - 郑商所/中金所代码大写（郑商所 4 位年份归并为 3 位），其余交易所小写；
//! - 交易所相关交易规则（市价单、平今平昨）集中在这里判断，上层不再出现
//!   交易所字符串比较。

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::error::{CoreError, Result};

/// 品种前缀 → 交易所（大小写不敏感）。
const EXCHANGE_BY_PREFIX: &[(&str, &str)] = &[
    // 上期所
    ("rb", "SHFE"),
    ("hc", "SHFE"),
    ("ru", "SHFE"),
    ("bu", "SHFE"),
    ("au", "SHFE"),
    ("ag", "SHFE"),
    ("cu", "SHFE"),
    ("al", "SHFE"),
    ("zn", "SHFE"),
    ("ni", "SHFE"),
    ("sn", "SHFE"),
    ("pb", "SHFE"),
    ("sp", "SHFE"),
    ("ss", "SHFE"),
    ("ao", "SHFE"),
    ("br", "SHFE"),
    ("fu", "SHFE"),
    // 大商所
    ("i", "DCE"),
    ("j", "DCE"),
    ("jm", "DCE"),
    ("jd", "DCE"),
    ("eg", "DCE"),
    ("pp", "DCE"),
    ("l", "DCE"),
    ("v", "DCE"),
    ("p", "DCE"),
    ("y", "DCE"),
    ("a", "DCE"),
    ("b", "DCE"),
    ("c", "DCE"),
    ("cs", "DCE"),
    ("m", "DCE"),
    ("eb", "DCE"),
    ("pg", "DCE"),
    ("lh", "DCE"),
    ("bb", "DCE"),
    ("fb", "DCE"),
    ("rr", "DCE"),
    ("lg", "DCE"),
    ("bz", "DCE"),
    // 郑商所（代码大写）
    ("MA", "CZCE"),
    ("CF", "CZCE"),
    ("SR", "CZCE"),
    ("TA", "CZCE"),
    ("FG", "CZCE"),
    ("SA", "CZCE"),
    ("ZC", "CZCE"),
    ("UR", "CZCE"),
    ("OI", "CZCE"),
    ("RM", "CZCE"),
    ("AP", "CZCE"),
    ("PK", "CZCE"),
    ("SM", "CZCE"),
    ("SF", "CZCE"),
    ("PF", "CZCE"),
    ("CY", "CZCE"),
    ("CJ", "CZCE"),
    ("JR", "CZCE"),
    ("RI", "CZCE"),
    ("LR", "CZCE"),
    ("RS", "CZCE"),
    ("PM", "CZCE"),
    ("WH", "CZCE"),
    ("SH", "CZCE"),
    ("PX", "CZCE"),
    ("PR", "CZCE"),
    ("PL", "CZCE"),
    // 中金所
    ("IF", "CFFEX"),
    ("IC", "CFFEX"),
    ("IH", "CFFEX"),
    ("IM", "CFFEX"),
    ("T", "CFFEX"),
    ("TF", "CFFEX"),
    ("TS", "CFFEX"),
    // 广期所
    ("si", "GFEX"),
    ("lc", "GFEX"),
    ("ps", "GFEX"),
    // 能源中心
    ("sc", "INE"),
    ("lu", "INE"),
    ("nr", "INE"),
    ("bc", "INE"),
    ("ec", "INE"),
];

/// 已知交易所；未知交易所不套用大小写规则。
const EXCHANGES: &[&str] = &["SHFE", "DCE", "CZCE", "CFFEX", "GFEX", "INE"];

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InstrumentId {
    exchange: Arc<str>,
    symbol: Arc<str>,
}

impl InstrumentId {
    pub fn new(exchange: impl Into<Arc<str>>, symbol: impl Into<Arc<str>>) -> Self {
        let symbol: Arc<str> = symbol.into();
        let exchange: Arc<str> = exchange.into();
        let mut exchange: Arc<str> = Arc::from(exchange.trim().to_ascii_uppercase());
        // 网关回报偶尔交易所字段为空（如 CTP 部分行情 tick）：回退到按品种推断，
        // 否则 Display 会拼出前导点的畸形标识（`.RM701`），前端当成新合约混进自选。
        if exchange.is_empty() {
            if let Some(inferred) = infer_exchange(&symbol) {
                exchange = Arc::from(inferred);
            }
        }
        let symbol = normalize_code(&exchange, &symbol);
        InstrumentId {
            exchange,
            symbol: Arc::from(symbol),
        }
    }

    /// 解析合约标识：规范写法 `SHFE.rb2601`，或裸代码 `rb2601`（由品种推断交易所）。
    pub fn parse(s: &str) -> Result<Self> {
        s.parse()
    }

    /// 交易所与合约代码的分隔符；全项目字符串形态统一用它。
    pub const SEPARATOR: char = '.';

    #[inline]
    pub fn exchange(&self) -> &str {
        &self.exchange
    }

    #[inline]
    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    /// 品种代码（去掉月份），如 `rb2601` → `rb`、`MA605` → `MA`。
    pub fn product(&self) -> String {
        self.symbol
            .chars()
            .take_while(|c| c.is_ascii_alphabetic())
            .collect()
    }

    /// 是否为主力连续序列（品种代码不带数字，如 `rb`）。
    pub fn is_continuous(&self) -> bool {
        !self.symbol.chars().any(|c| c.is_ascii_digit())
    }

    /// 是否中金所合约。
    pub fn is_cffex(&self) -> bool {
        self.exchange.eq_ignore_ascii_case("CFFEX")
    }

    /// 交易所是否支持 CTP 原生市价单（AnyPrice）。
    ///
    /// 目前仅中金所支持；其余交易所直接发市价会被以「不支持的报单类型」拒单，
    /// 调用方应先转换为带保护的限价单。
    pub fn supports_market_order(&self) -> bool {
        self.is_cffex()
    }

    /// 平仓是否需要区分今仓/昨仓（上期所、能源中心）。
    pub fn splits_close_offsets(&self) -> bool {
        matches!(self.exchange.as_ref(), "SHFE" | "INE")
    }
}

impl fmt::Display for InstrumentId {
    /// 规范形态：`交易所.合约`，如 `SHFE.rb2601`。
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}{}{}",
            self.exchange,
            InstrumentId::SEPARATOR,
            self.symbol
        )
    }
}

impl FromStr for InstrumentId {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self> {
        let raw = s.trim();
        if raw.is_empty() {
            return Err(CoreError::InvalidInstrument(s.to_string()));
        }
        // 规范形态：显式交易所前缀。裸代码仍可解析，交易所由品种前缀推断。
        if let Some((exchange, symbol)) = raw.split_once(InstrumentId::SEPARATOR) {
            let (exchange, symbol) = (exchange.trim(), symbol.trim());
            if exchange.is_empty() || symbol.is_empty() {
                return Err(CoreError::InvalidInstrument(s.to_string()));
            }
            return Ok(InstrumentId::new(exchange, symbol));
        }
        let exchange =
            infer_exchange(raw).ok_or_else(|| CoreError::InvalidInstrument(s.to_string()))?;
        Ok(InstrumentId::new(exchange, raw))
    }
}

impl Serialize for InstrumentId {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for InstrumentId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// 从品种前缀推断交易所。
fn infer_exchange(code: &str) -> Option<&'static str> {
    let prefix = alpha_prefix(code);
    if prefix.is_empty() {
        return None;
    }
    EXCHANGE_BY_PREFIX
        .iter()
        .find(|(p, _)| p.eq_ignore_ascii_case(prefix))
        .map(|(_, exchange)| *exchange)
}

/// 按交易所规则统一大小写与月份位数。
fn normalize_code(exchange: &str, symbol: &str) -> String {
    let symbol = symbol.trim();
    let prefix = alpha_prefix(symbol);
    if prefix.is_empty() {
        return symbol.to_string();
    }
    let mut name = prefix.to_ascii_uppercase();
    let mut digits = &symbol[prefix.len()..];
    match exchange {
        // 郑商所/中金所大写；郑商所 4 位年份归并为 3 位（MA2605 → MA605）。
        "CZCE" | "CFFEX" => {
            if exchange == "CZCE" && digits.len() == 4 {
                digits = &digits[digits.len() - 3..];
            }
        }
        ex if EXCHANGES.contains(&ex) => name = name.to_ascii_lowercase(),
        _ => name = prefix.to_string(),
    }
    format!("{name}{digits}")
}

fn alpha_prefix(code: &str) -> &str {
    let end = code
        .char_indices()
        .find(|(_, c)| !c.is_ascii_alphabetic())
        .map(|(i, _)| i)
        .unwrap_or(code.len());
    &code[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_display() {
        let id: InstrumentId = "rb2601".parse().unwrap();
        assert_eq!(id.exchange(), "SHFE");
        assert_eq!(id.symbol(), "rb2601");
        assert_eq!(id.to_string(), "SHFE.rb2601");

        // 显式写法与裸代码解析为同一个标识，输出统一为带交易所的规范形态。
        let explicit: InstrumentId = "SHFE.rb2601".parse().unwrap();
        assert_eq!(explicit, id);
        assert_eq!(explicit.to_string(), "SHFE.rb2601");

        // 规范形态可往返（落盘目录名、DTO 字符串都依赖这一点）。
        let round_trip: InstrumentId = id.to_string().parse().unwrap();
        assert_eq!(round_trip, id);
    }

    #[test]
    fn case_and_month_are_normalized() {
        let rb: InstrumentId = "RB2601".parse().unwrap();
        assert_eq!(rb.to_string(), "SHFE.rb2601");
        let ma: InstrumentId = "ma2605".parse().unwrap();
        assert_eq!(ma.exchange(), "CZCE");
        assert_eq!(ma.to_string(), "CZCE.MA605");
        let if_: InstrumentId = "if2611".parse().unwrap();
        assert_eq!(if_.to_string(), "CFFEX.IF2611");
    }

    #[test]
    fn invalid_is_rejected() {
        assert!("".parse::<InstrumentId>().is_err());
        assert!("xx2601".parse::<InstrumentId>().is_err());
        assert!("SHFE.".parse::<InstrumentId>().is_err());
        assert!(".rb2601".parse::<InstrumentId>().is_err());
    }

    #[test]
    fn empty_exchange_falls_back_to_inference() {
        // 网关回报交易所字段为空时按品种推断，不产生前导点的畸形标识。
        let id = InstrumentId::new("", "RM701");
        assert_eq!(id.exchange(), "CZCE");
        assert_eq!(id.to_string(), "CZCE.RM701");
        // 与裸代码解析结果一致，避免实盘 tick 混进一条重复的自选行。
        assert_eq!(id, "RM701".parse::<InstrumentId>().unwrap());
    }

    #[test]
    fn product_and_continuous() {
        let id = InstrumentId::parse("rb2601").unwrap();
        assert_eq!(id.product(), "rb");
        assert!(!id.is_continuous());
        let c = InstrumentId::parse("rb").unwrap();
        assert!(c.is_continuous());
        assert_eq!(c.exchange(), "SHFE");
    }

    #[test]
    fn explicit_exchange_allows_unknown_prefix() {
        let id: InstrumentId = "SHFE.xx2601".parse().unwrap();
        assert_eq!(id.exchange(), "SHFE");
        assert_eq!(id.to_string(), "SHFE.xx2601");
    }

    #[test]
    fn exchange_trading_rules() {
        let if_: InstrumentId = "IF2611".parse().unwrap();
        assert!(if_.is_cffex());
        assert!(if_.supports_market_order());
        assert!(!if_.splits_close_offsets());

        let rb: InstrumentId = "rb2601".parse().unwrap();
        assert!(!rb.is_cffex());
        assert!(!rb.supports_market_order());
        assert!(rb.splits_close_offsets());

        let sc: InstrumentId = "sc2601".parse().unwrap();
        assert!(sc.splits_close_offsets());

        let ma: InstrumentId = "MA605".parse().unwrap();
        assert!(!ma.splits_close_offsets());
    }
}
