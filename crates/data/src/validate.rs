use serde::Serialize;

use crate::schema::Kline;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind")]
pub enum Issue {
    DuplicateTimestamp { open_time_ms: i64 },
    Gap { after_open_time_ms: i64, missing_bars: i64 },
    InvalidOhlc { open_time_ms: i64 },
    NonPositivePrice { open_time_ms: i64 },
    OutlierReturn { open_time_ms: i64, log_return: f64 },
}

#[derive(Debug, Clone, Serialize)]
pub struct ValidationReport {
    pub bars: usize,
    pub issues: Vec<Issue>,
}

impl ValidationReport {
    pub fn is_clean(&self) -> bool {
        self.issues.is_empty()
    }

    pub fn count(&self, pred: impl Fn(&Issue) -> bool) -> usize {
        self.issues.iter().filter(|i| pred(i)).count()
    }

    pub fn summary(&self) -> String {
        format!(
            "{} bars: {} gaps, {} duplicates, {} invalid OHLC, {} non-positive prices, {} outlier returns",
            self.bars,
            self.count(|i| matches!(i, Issue::Gap { .. })),
            self.count(|i| matches!(i, Issue::DuplicateTimestamp { .. })),
            self.count(|i| matches!(i, Issue::InvalidOhlc { .. })),
            self.count(|i| matches!(i, Issue::NonPositivePrice { .. })),
            self.count(|i| matches!(i, Issue::OutlierReturn { .. })),
        )
    }
}

/// Structural checks on a time-sorted kline series.
pub struct KlineValidator {
    bar_ms: i64,
    max_abs_log_return: f64,
}

impl KlineValidator {
    /// `bar_ms`: native bar length of the source data (8h = 28_800_000).
    pub fn new(bar_ms: i64, max_abs_log_return: f64) -> Self {
        Self { bar_ms, max_abs_log_return }
    }

    pub fn validate(&self, klines: &[Kline]) -> ValidationReport {
        let mut issues = Vec::new();
        for (i, k) in klines.iter().enumerate() {
            let prices = [k.open, k.high, k.low, k.close];
            if prices.iter().any(|p| !(p.is_finite() && *p > 0.0)) {
                issues.push(Issue::NonPositivePrice { open_time_ms: k.open_time_ms });
                continue;
            }
            if k.high < k.low || k.high < k.open.max(k.close) || k.low > k.open.min(k.close) {
                issues.push(Issue::InvalidOhlc { open_time_ms: k.open_time_ms });
            }
            if i > 0 {
                let prev = &klines[i - 1];
                let diff = k.open_time_ms - prev.open_time_ms;
                if diff == 0 {
                    issues.push(Issue::DuplicateTimestamp { open_time_ms: k.open_time_ms });
                } else if diff > self.bar_ms {
                    issues.push(Issue::Gap {
                        after_open_time_ms: prev.open_time_ms,
                        missing_bars: diff / self.bar_ms - 1,
                    });
                }
                if prev.close > 0.0 {
                    let r = (k.close / prev.close).ln();
                    if r.abs() > self.max_abs_log_return {
                        issues.push(Issue::OutlierReturn {
                            open_time_ms: k.open_time_ms,
                            log_return: r,
                        });
                    }
                }
            }
        }
        ValidationReport { bars: klines.len(), issues }
    }
}
