use crate::params::ModelError;

/// A model that can price European options on a futures price.
pub trait PricingModel {
    fn name(&self) -> &'static str;

    fn call_price(&self, forward: f64, strike: f64, maturity: f64, rate: f64) -> f64;

    /// Prices one maturity slice. Models may override this to share per-maturity work.
    fn call_prices(&self, forward: f64, strikes: &[f64], maturity: f64, rate: f64) -> Vec<f64> {
        strikes
            .iter()
            .map(|&k| self.call_price(forward, k, maturity, rate))
            .collect()
    }

    /// Put-call parity on the forward.
    fn put_price(&self, forward: f64, strike: f64, maturity: f64, rate: f64) -> f64 {
        self.call_price(forward, strike, maturity, rate)
            - (-rate * maturity).exp() * (forward - strike)
    }
}

/// A model described by a flat, box-bounded parameter vector (what optimisers work with).
pub trait ParametricModel: Sized {
    const PARAM_NAMES: &'static [&'static str];

    fn bounds() -> Vec<(f64, f64)>;
    fn from_params(p: &[f64]) -> Result<Self, ModelError>;
    fn params(&self) -> Vec<f64>;

    /// Extra structural constraints (e.g. the Feller condition).
    fn is_admissible(&self) -> bool {
        true
    }
}
