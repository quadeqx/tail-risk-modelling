use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::schema::{DataError, Kline, OptionKind, OptionQuote};

/// Anything above this is a microsecond timestamp (ms timestamps stay below it until year 5138).
const MICROS_THRESHOLD: i64 = 100_000_000_000_000;
const MS_PER_YEAR: f64 = 365.0 * 86_400_000.0;

/// Reads every `*.csv` kline file in a directory (one file per day, no header or with one).
///
/// Column order: open_time, open, high, low, close, volume, close_time, ...
pub struct FuturesCsvLoader {
    dir: PathBuf,
}

impl FuturesCsvLoader {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// All `*.csv` files in the directory, sorted by name.
    pub fn csv_files(&self) -> Result<Vec<PathBuf>, DataError> {
        let io_err = |source| DataError::Io { path: self.dir.clone(), source };
        let mut out = Vec::new();
        for entry in fs::read_dir(&self.dir).map_err(io_err)? {
            let path = entry.map_err(io_err)?.path();
            if path.extension().and_then(|e| e.to_str()) == Some("csv") {
                out.push(path);
            }
        }
        out.sort();
        Ok(out)
    }

    /// Every kline in the directory, sorted by time and de-duplicated.
    pub fn load_all(&self) -> Result<Vec<Kline>, DataError> {
        let mut klines = Vec::new();
        for path in self.csv_files()? {
            klines.extend(Self::read_file(&path)?);
        }
        klines.sort_by_key(|k| k.open_time_ms);
        klines.dedup_by_key(|k| k.open_time_ms);
        if klines.is_empty() {
            return Err(DataError::Empty(self.dir.clone()));
        }
        Ok(klines)
    }

    fn read_file(path: &Path) -> Result<Vec<Kline>, DataError> {
        let mut reader = csv::ReaderBuilder::new()
            .has_headers(false)
            .flexible(true)
            .from_path(path)
            .map_err(|source| DataError::Csv { path: path.to_path_buf(), source })?;

        let mut out = Vec::new();
        for (row, record) in reader.records().enumerate() {
            let record =
                record.map_err(|source| DataError::Csv { path: path.to_path_buf(), source })?;

            // A header row (present in some Binance files) fails the integer parse and is skipped.
            let Some(Ok(mut open_time_ms)) = record.get(0).map(|s| s.trim().parse::<i64>()) else {
                continue;
            };
            if open_time_ms > MICROS_THRESHOLD {
                open_time_ms /= 1000;
            }
            out.push(Kline {
                open_time_ms,
                open: Self::field(&record, path, row, 1)?,
                high: Self::field(&record, path, row, 2)?,
                low: Self::field(&record, path, row, 3)?,
                close: Self::field(&record, path, row, 4)?,
                volume: Self::field(&record, path, row, 5)?,
            });
        }
        Ok(out)
    }

    fn field(
        record: &csv::StringRecord,
        path: &Path,
        row: usize,
        idx: usize,
    ) -> Result<f64, DataError> {
        record
            .get(idx)
            .and_then(|s| s.trim().parse::<f64>().ok())
            .ok_or_else(|| DataError::Malformed {
                path: path.to_path_buf(),
                row,
                reason: format!("column {idx} missing or not numeric"),
            })
    }
}

// ------------------------------------------------------------------ options

#[derive(Debug, Deserialize)]
struct RawQuote {
    quote_time_ms: i64,
    expiry_ms: i64,
    strike: f64,
    kind: OptionKind,
    bid: f64,
    ask: f64,
    forward: f64,
}

/// Loads an options snapshot CSV with header
/// `quote_time_ms,expiry_ms,strike,kind,bid,ask,forward` (kind = C or P).
pub struct OptionQuoteLoader;

impl OptionQuoteLoader {
    pub fn load(path: &Path, rate: f64) -> Result<Vec<OptionQuote>, DataError> {
        let csv_err = |source| DataError::Csv { path: path.to_path_buf(), source };
        let mut reader = csv::Reader::from_path(path).map_err(csv_err)?;
        let mut out = Vec::new();
        for record in reader.deserialize::<RawQuote>() {
            let raw = record.map_err(csv_err)?;
            out.push(OptionQuote {
                expiry_ms: raw.expiry_ms,
                strike: raw.strike,
                maturity: (raw.expiry_ms - raw.quote_time_ms) as f64 / MS_PER_YEAR,
                forward: raw.forward,
                rate,
                kind: raw.kind,
                bid: raw.bid,
                ask: raw.ask,
            });
        }
        Ok(out)
    }
}
