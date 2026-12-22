//! 策略源码管理与数据质量检查。

use std::collections::HashMap;

use yixin_app::{ScriptParamSpec, StrategyInfo, StrategyVersion};
use yixin_data::QualityReport;

use crate::{CoreState, err};

pub fn list_strategies(state: &CoreState) -> Result<Vec<StrategyInfo>, String> {
    state.strategies().list().map_err(err)
}

pub fn param_defaults(state: &CoreState, name: String) -> Result<HashMap<String, f64>, String> {
    state.strategies().param_defaults(&name).map_err(err)
}

/// 参数声明（名称/类型/默认值）：参数表单据此决定数字框还是文本框。
pub fn param_schema(state: &CoreState, name: String) -> Result<Vec<ScriptParamSpec>, String> {
    state.strategies().param_schema(&name).map_err(err)
}

pub fn read_strategy(state: &CoreState, name: String) -> Result<String, String> {
    state.strategies().source(&name).map_err(err)
}

pub fn save_strategy(
    state: &CoreState,
    name: String,
    source: String,
) -> Result<StrategyVersion, String> {
    state.strategies().save(&name, &source).map_err(err)
}

pub fn check_quality(
    state: &CoreState,
    instrument: String,
    period: String,
) -> Result<QualityReport, String> {
    state.data().quality(&instrument, &period).map_err(err)
}
