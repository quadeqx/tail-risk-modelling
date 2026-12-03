use serde::Serialize;

use crate::{
    black::black76_call_total_variance,
    params::{check_len, require_positive, ModelError},
    traits::{ParametricModel, PricingModel},
};

/// dF/F = -λ k̄ dt + σ dW + (J-1) dN,  ln J ~ N(μ_J, σ_J²)  (Eq. 3.7). Rates are annualised.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Merton {
    pub sigma: f64,
    pub lambda: f64,
    pub mu_j: f64,
    pub sigma_j: f64,
}

impl Merton {
    pub fn new(sigma: f64, lambda: f64, mu_j: f64, sigma_j: f64) -> Result<Self, ModelError> {
        require_positive("sigma", sigma)?;
        require_positive("lambda", lambda)?;
        require_positive("sigma_j", sigma_j)?;
        if !mu_j.is_finite() {
            return Err(ModelError::invalid("mu_j", "must be finite"));
        }
        Ok(Self { sigma, lambda, mu_j, sigma_j })
    }

    /// k̄ = E[J] - 1
    pub fn jump_compensator(&self) -> f64 {
        (self.mu_j + 0.5 * self.sigma_j * self.sigma_j).exp() - 1.0
    }
}

impl PricingModel for Merton {
    fn name(&self) -> &'static str {
        "Merton"
    }

    /// Poisson mixture of Black prices. Conditional on n jumps the terminal log-forward is
    /// normal with variance σ²T + nσ_J² and the forward is F·exp(-λk̄T + n(μ_J + σ_J²/2)).
    fn call_price(&self, forward: f64, strike: f64, maturity: f64, rate: f64) -> f64 {
        let disc = (-rate * maturity).exp();
        let lt = self.lambda * maturity;
        let kbar = self.jump_compensator();
        let n_max = ((lt + 10.0 * lt.sqrt()).ceil() as usize + 10).min(500);
        let jump_drift = self.mu_j + 0.5 * self.sigma_j * self.sigma_j;

        let mut log_w = -lt;
        let mut price = 0.0;
        for n in 0..=n_max {
            if n > 0 {
                log_w += lt.ln() - (n as f64).ln();
            }
            let nf = n as f64;
            let fwd = forward * (-self.lambda * kbar * maturity + nf * jump_drift).exp();
            let var = self.sigma * self.sigma * maturity + nf * self.sigma_j * self.sigma_j;
            price += log_w.exp() * black76_call_total_variance(fwd, strike, var, disc);
        }
        price
    }
}

impl ParametricModel for Merton {
    const PARAM_NAMES: &'static [&'static str] = &["sigma", "lambda", "mu_j", "sigma_j"];

    fn bounds() -> Vec<(f64, f64)> {
        vec![(0.05, 3.0), (0.01, 200.0), (-0.5, 0.5), (0.005, 0.5)]
    }

    fn from_params(p: &[f64]) -> Result<Self, ModelError> {
        check_len(p, 4)?;
        Self::new(p[0], p[1], p[2], p[3])
    }

    fn params(&self) -> Vec<f64> {
        vec![self.sigma, self.lambda, self.mu_j, self.sigma_j]
    }
}
