use std::f64::consts::PI;

use num_complex::Complex64;
use serde::Serialize;

use crate::{
    params::{check_len, require_positive, ModelError},
    traits::{ParametricModel, PricingModel},
};

/// dF = √v F dW1,  dv = κ(θ - v)dt + ξ√v dW2,  d<W1,W2> = ρ dt  (Eqs. 3.5-3.6).
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Heston {
    pub kappa: f64,
    pub theta: f64,
    pub xi: f64,
    pub rho: f64,
    pub v0: f64,
}

/// Simpson integration settings for the Fourier integral.
const U_MAX: f64 = 200.0;
const STEPS: usize = 2000; // must be even

impl Heston {
    pub fn new(kappa: f64, theta: f64, xi: f64, rho: f64, v0: f64) -> Result<Self, ModelError> {
        require_positive("kappa", kappa)?;
        require_positive("theta", theta)?;
        require_positive("xi", xi)?;
        require_positive("v0", v0)?;
        if !(rho > -1.0 && rho < 1.0) {
            return Err(ModelError::invalid("rho", "must lie in (-1, 1)"));
        }
        Ok(Self { kappa, theta, xi, rho, v0 })
    }

    pub fn satisfies_feller(&self) -> bool {
        2.0 * self.kappa * self.theta > self.xi * self.xi
    }

    /// E[exp(w · ln(F_T/F_0))] with w = i·z, "little Heston trap" form (Albrecher et al. 2007).
    /// w = 1 gives 1 (martingale); the Lewis integral evaluates it at w = 1/2 + iu.
    fn mgf(&self, w: Complex64, t: f64) -> Complex64 {
        let xi2 = self.xi * self.xi;
        let b = Complex64::new(self.kappa, 0.0) - self.rho * self.xi * w;
        let d = (b * b + xi2 * (w - w * w)).sqrt();
        let g = (b - d) / (b + d);
        let e = (-d * t).exp();
        let big_d = (b - d) / xi2 * (1.0 - e) / (1.0 - g * e);
        let big_c = self.kappa * self.theta / xi2
            * ((b - d) * t - 2.0 * ((1.0 - g * e) / (1.0 - g)).ln());
        (big_c + big_d * self.v0).exp()
    }
}

impl PricingModel for Heston {
    fn name(&self) -> &'static str {
        "Heston"
    }

    fn call_price(&self, forward: f64, strike: f64, maturity: f64, rate: f64) -> f64 {
        self.call_prices(forward, &[strike], maturity, rate)[0]
    }

    /// Lewis (2001): C = e^{-rT}[F - √(FK)/π ∫₀^∞ Re(e^{iuk} φ(u - i/2)) / (u² + 1/4) du],
    /// k = ln(F/K). The kernel does not depend on K, so it is computed once per maturity.
    fn call_prices(&self, forward: f64, strikes: &[f64], maturity: f64, rate: f64) -> Vec<f64> {
        let disc = (-rate * maturity).exp();
        let h = U_MAX / STEPS as f64;

        let kernel: Vec<Complex64> = (0..=STEPS)
            .map(|j| {
                let u = j as f64 * h;
                self.mgf(Complex64::new(0.5, u), maturity) / (u * u + 0.25)
            })
            .collect();

        strikes
            .iter()
            .map(|&k| {
                let log_m = (forward / k).ln();
                let mut sum = 0.0;
                for (j, z) in kernel.iter().enumerate() {
                    let u = j as f64 * h;
                    let (s, c) = (u * log_m).sin_cos();
                    let val = c * z.re - s * z.im;
                    let weight = if j == 0 || j == STEPS {
                        1.0
                    } else if j % 2 == 1 {
                        4.0
                    } else {
                        2.0
                    };
                    sum += weight * val;
                }
                let integral = sum * h / 3.0;
                let price = disc * (forward - (forward * k).sqrt() / PI * integral);
                price.max(disc * (forward - k).max(0.0))
            })
            .collect()
    }
}

impl ParametricModel for Heston {
    const PARAM_NAMES: &'static [&'static str] = &["kappa", "theta", "xi", "rho", "v0"];

    fn bounds() -> Vec<(f64, f64)> {
        vec![(0.1, 20.0), (0.01, 3.0), (0.05, 3.0), (-0.99, 0.99), (0.01, 3.0)]
    }

    fn from_params(p: &[f64]) -> Result<Self, ModelError> {
        check_len(p, 5)?;
        Self::new(p[0], p[1], p[2], p[3], p[4])
    }

    fn params(&self) -> Vec<f64> {
        vec![self.kappa, self.theta, self.xi, self.rho, self.v0]
    }

    fn is_admissible(&self) -> bool {
        self.satisfies_feller()
    }
}
