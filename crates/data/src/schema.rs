use std::path::PathBuf;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum DataError {
    #[error("I/O error on {path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("CSV error in {path}: {source}")]
    Csv { path: PathBuf, source: csv::Error },
    #[error("malformed record in {path} at row {row}: {reason}")]
    Malformed { path: PathBuf, row: usize, reason: String },
    #[error("no data found in {0}")]
    Empty(PathBuf),
    #[error("{0}")]
    Invalid(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BarFrequency {
    Daily,
    EightHour,
}

impl BarFrequency {
    pub fn bucket_ms(self) -> i64 {
        match self {
            BarFrequency::Daily => 86_400_000,
            BarFrequency::EightHour => 28_800_000,
        }
    }

    pub fn bars_per_day(self) -> f64 {
        match self {
            BarFrequency::Daily => 1.0,
            BarFrequency::EightHour => 3.0,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct DataConfig {
    pub futures_dir: PathBuf,
    /// Optional merged-kline cache (see `KlineCache`).
    pub cache_path: Option<PathBuf>,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub frequency: BarFrequency,
    pub annualisation_days: f64,
}

/// One Binance USD-M futures kline (only the columns the study uses).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Kline {
    pub open_time_ms: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum OptionKind {
    #[serde(alias = "C", alias = "call", alias = "CALL")]
    Call,
    #[serde(alias = "P", alias = "put", alias = "PUT")]
    Put,
}

#[derive(Debug, Clone)]
pub struct OptionQuote {
    pub expiry_ms: i64,
    pub strike: f64,
    /// Years to expiry.
    pub maturity: f64,
    pub forward: f64,
    pub rate: f64,
    pub kind: OptionKind,
    pub bid: f64,
    pub ask: f64,
}

impl OptionQuote {
    pub fn mid(&self) -> f64 {
        0.5 * (self.bid + self.ask)
    }

    pub fn spread(&self) -> f64 {
        self.ask - self.bid
    }

    /// Put mids are mapped to calls via put-call parity on the forward.
    pub fn call_equivalent_mid(&self) -> f64 {
        match self.kind {
            OptionKind::Call => self.mid(),
            OptionKind::Put => {
                self.mid() + (-self.rate * self.maturity).exp() * (self.forward - self.strike)
            }
        }
    }
}
