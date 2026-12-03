use std::collections::BTreeMap;

use crate::schema::{DataError, OptionQuote};

/// All quotes sharing one expiry, as call-equivalent prices.
#[derive(Debug, Clone)]
pub struct MaturitySlice {
    pub maturity: f64,
    pub forward: f64,
    pub rate: f64,
    pub strikes: Vec<f64>,
    pub prices: Vec<f64>,
    /// Inverse bid-ask spread, normalised to mean 1 over the whole surface (Eq. 3.10).
    pub weights: Vec<f64>,
}

/// A single-date options snapshot grouped by maturity.
#[derive(Debug, Clone)]
pub struct VolSurface {
    slices: Vec<MaturitySlice>,
}

fn inv_spread(q: &OptionQuote) -> f64 {
    1.0 / q.spread().max(1e-8)
}

impl VolSurface {
    pub fn from_quotes(quotes: &[OptionQuote], min_maturity: f64) -> Result<Self, DataError> {
        let mut grouped: BTreeMap<i64, Vec<&OptionQuote>> = BTreeMap::new();
        for q in quotes
            .iter()
            .filter(|q| q.bid > 0.0 && q.ask >= q.bid && q.maturity >= min_maturity)
        {
            grouped.entry(q.expiry_ms).or_default().push(q);
        }
        if grouped.is_empty() {
            return Err(DataError::Invalid("no usable option quotes after filtering".into()));
        }

        let total: f64 = grouped.values().flatten().map(|q| inv_spread(q)).sum();
        let count: usize = grouped.values().map(Vec::len).sum();
        let scale = count as f64 / total;

        let slices = grouped
            .into_values()
            .map(|qs| MaturitySlice {
                maturity: qs[0].maturity,
                forward: qs.iter().map(|q| q.forward).sum::<f64>() / qs.len() as f64,
                rate: qs[0].rate,
                strikes: qs.iter().map(|q| q.strike).collect(),
                prices: qs.iter().map(|q| q.call_equivalent_mid()).collect(),
                weights: qs.iter().map(|q| inv_spread(q) * scale).collect(),
            })
            .collect();
        Ok(Self { slices })
    }

    pub fn slices(&self) -> &[MaturitySlice] {
        &self.slices
    }

    pub fn quote_count(&self) -> usize {
        self.slices.iter().map(|s| s.strikes.len()).sum()
    }
}
