use serde::Serialize;
use statrs::function::erf::erfc;

use crate::{
    params::{check_len, require_positive, ModelError},
    traits::{ParametricModel, PricingModel},
};

pub fn norm_cdf(x: f64) -> f64 {
    0.5 * erfc(-x / std::f64::consts::SQRT_2)
}

/// Black (1976) call on a forward given total variance `sigma^2 T` and discount factor.
pub fn black76_call_total_variance(forward: f64, strike: f64, total_var: f64, discount: f64) -> f64 {
    if total_var <= 0.0 {
        return discount * (forward - strike).max(0.0);
    }
    let s = total_var.sqrt();
    let d1 = ((forward / strike).ln() + 0.5 * total_var) / s;
    let d2 = d1 - s;
    discount * (forward * norm_cdf(d1) - strike * norm_cdf(d2))
}

/// Eq. 3.4.
pub fn black76_call(forward: f64, strike: f64, maturity: f64, rate: f64, sigma: f64) -> f64 {
    black76_call_total_variance(forward, strike, sigma * sigma * maturity, (-rate * maturity).exp())
}

/// dF = σ F dW  (Eq. 3.2), annualised σ.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Black {
    pub sigma: f64,
}

impl Black {
    pub fn new(sigma: f64) -> Result<Self, ModelError> {
        require_positive("sigma", sigma)?;
        Ok(Self { sigma })
    }
}

impl PricingModel for Black {
    fn name(&self) -> &'static str {
        "Black"
    }

    fn call_price(&self, forward: f64, strike: f64, maturity: f64, rate: f64) -> f64 {
        black76_call(forward, strike, maturity, rate, self.sigma)
    }
}

impl ParametricModel for Black {
    const PARAM_NAMES: &'static [&'static str] = &["sigma"];

    fn bounds() -> Vec<(f64, f64)> {
        vec![(0.05, 3.0)]
    }

    fn from_params(p: &[f64]) -> Result<Self, ModelError> {
        check_len(p, 1)?;
        Self::new(p[0])
    }

    fn params(&self) -> Vec<f64> {
        vec![self.sigma]
    }
}
