//! `BacktestEngine` 的log、flush_strategy_logs职责。

use super::*;

impl BacktestEngine {
    pub(super) fn log(&mut self, level: &str, ts: NaiveDateTime, message: impl Into<String>) {
        let message = message.into();
        match level {
            "ERROR" => tracing::error!(%ts, "{}", message),
            "WARN" => tracing::warn!(%ts, "{}", message),
            _ => tracing::debug!(%ts, "{}", message),
        }
        self.logs.push(LogEntry {
            ts,
            level: level.to_string(),
            message,
        });
    }

    pub(super) fn flush_strategy_logs(&mut self) {
        let logs = self.ctx.take_logs();
        let ts = self.ctx.now();
        for m in logs {
            self.log("INFO", ts, m);
        }
    }

    /// 采集策略运行期变量（只保留可解析为有限数值的项）。
    ///
    /// 价差策略的「价差/残差」「z」「A腿」「B腿」都是数值字符串；
    /// 「状态」这类文本变量会被跳过——报告只画能成图的序列。
    pub(super) fn collect_indicators(&mut self, dt: NaiveDateTime) {
        if !self.config.collect_indicators {
            return;
        }
        let mut values = std::collections::BTreeMap::new();
        for (key, raw) in self.strategy.variables() {
            if let Ok(v) = raw.trim().parse::<f64>() {
                if v.is_finite() {
                    values.insert(key, v);
                }
            }
        }
        if !values.is_empty() {
            self.indicators.push(IndicatorPoint { dt, values });
        }
    }
}
