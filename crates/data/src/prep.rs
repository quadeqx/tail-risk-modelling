use chrono::NaiveDate;
use serde::Serialize;

use crate::schema::{BarFrequency, DataError, Kline};

const MS_PER_DAY: i64 = 86_400_000;

fn day_start_ms(date: NaiveDate) -> i64 {
    date.and_hms_opt(0, 0, 0)
        .expect("midnight is always valid")
        .and_utc()
        .timestamp_millis()
}

/// Klines with `start <= open_time < end + 1 day` (both dates inclusive, UTC).
pub fn filter_range(klines: &[Kline], start: NaiveDate, end: NaiveDate) -> Vec<Kline> {
    let from_ms = day_start_ms(start);
    let to_ms = day_start_ms(end) + MS_PER_DAY;
    klines
        .iter()
        .filter(|k| k.open_time_ms >= from_ms && k.open_time_ms < to_ms)
        .copied()
        .collect()
}

/// Regularly spaced close prices (gaps forward-filled, as in Section 3.4.2).
#[derive(Debug, Clone)]
pub struct PriceSeries {
    timestamps_ms: Vec<i64>,
    prices: Vec<f64>,
    frequency: BarFrequency,
    annualisation_days: f64,
    filled: usize,
}

impl PriceSeries {
    /// Sorted klines in, last close of each bucket out; missing buckets are forward-filled.
    pub fn from_klines(
        klines: &[Kline],
        frequency: BarFrequency,
        annualisation_days: f64,
    ) -> Result<Self, DataError> {
        if klines.len() < 2 {
            return Err(DataError::Invalid("need at least two klines".into()));
        }
        if let Some(k) = klines.iter().find(|k| !(k.close.is_finite() && k.close > 0.0)) {
            return Err(DataError::Invalid(format!(
                "non-positive close at open_time {}",
                k.open_time_ms
            )));
        }

        let bucket_ms = frequency.bucket_ms();

        let mut buckets: Vec<(i64, f64)> = Vec::new();
        for k in klines {
            let b = k.open_time_ms.div_euclid(bucket_ms);
            if let Some(last) = buckets.last_mut() {
                if last.0 == b {
                    last.1 = k.close;
                    continue;
                }
            }
            buckets.push((b, k.close));
        }

        let mut timestamps_ms = Vec::with_capacity(buckets.len());
        let mut prices = Vec::with_capacity(buckets.len());
        let mut filled = 0;
        for (i, &(b, p)) in buckets.iter().enumerate() {
            if i > 0 {
                let (prev_b, prev_p) = buckets[i - 1];
                for gap in (prev_b + 1)..b {
                    timestamps_ms.push(gap * bucket_ms);
                    prices.push(prev_p);
                    filled += 1;
                }
            }
            timestamps_ms.push(b * bucket_ms);
            prices.push(p);
        }

        Ok(Self { timestamps_ms, prices, frequency, annualisation_days, filled })
    }

    pub fn len(&self) -> usize {
        self.prices.len()
    }

    pub fn is_empty(&self) -> bool {
        self.prices.is_empty()
    }

    pub fn prices(&self) -> &[f64] {
        &self.prices
    }

    pub fn timestamps_ms(&self) -> &[i64] {
        &self.timestamps_ms
    }

    pub fn filled_count(&self) -> usize {
        self.filled
    }

    /// Year fraction of one bar.
    pub fn dt(&self) -> f64 {
        1.0 / (self.annualisation_days * self.frequency.bars_per_day())
    }

    /// r_t = ln(F_t / F_{t-1})  (Eq. 3.1)
    pub fn log_returns(&self) -> ReturnSeries {
        let values = self.prices.windows(2).map(|w| (w[1] / w[0]).ln()).collect();
        ReturnSeries { values, dt: self.dt() }
    }
}

#[derive(Debug, Clone)]
pub struct ReturnSeries {
    pub values: Vec<f64>,
    /// Year fraction per observation.
    pub dt: f64,
}

impl ReturnSeries {
    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn stats(&self) -> Option<DescriptiveStats> {
        DescriptiveStats::from_slice(&self.values)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DescriptiveStats {
    pub n: usize,
    pub mean: f64,
    /// Sample standard deviation (n - 1).
    pub std_dev: f64,
    pub skewness: f64,
    pub excess_kurtosis: f64,
    pub jarque_bera: f64,
    pub min: f64,
    pub max: f64,
}

impl DescriptiveStats {
    pub fn from_slice(x: &[f64]) -> Option<Self> {
        let n = x.len();
        if n < 4 {
            return None;
        }
        let nf = n as f64;
        let mean = x.iter().sum::<f64>() / nf;
        let (mut m2, mut m3, mut m4) = (0.0, 0.0, 0.0);
        for &v in x {
            let d = v - mean;
            m2 += d * d;
            m3 += d * d * d;
            m4 += d * d * d * d;
        }
        let (m2, m3, m4) = (m2 / nf, m3 / nf, m4 / nf);
        if m2 <= 0.0 {
            return None;
        }
        let skewness = m3 / m2.powf(1.5);
        let excess_kurtosis = m4 / (m2 * m2) - 3.0;
        Some(Self {
            n,
            mean,
            std_dev: (m2 * nf / (nf - 1.0)).sqrt(),
            skewness,
            excess_kurtosis,
            jarque_bera: nf / 6.0 * (skewness * skewness + excess_kurtosis * excess_kurtosis / 4.0),
            min: x.iter().cloned().fold(f64::INFINITY, f64::min),
            max: x.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
        })
    }
}
