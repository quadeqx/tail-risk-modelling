//! Objective functions: return-series likelihoods (time-series) and the surface loss (implied).

use std::f64::consts::PI;

use btc_data::VolSurface;
use btc_models::{Heston, Merton, PricingModel};
use rand::{rngs::StdRng, Rng, SeedableRng};
use rand_distr::StandardNormal;

use crate::traits::CalibrationMethod;

/// Negative log-likelihood of a return series (per-period increments over `dt` years).
pub trait ReturnLikelihood {
    type Model;
    const METHOD: CalibrationMethod;

    fn neg_log_likelihood(&self, model: &Self::Model, returns: &[f64], dt: f64) -> f64;
}

// ---------------------------------------------------------------- Merton (Eq. 3.9)

/// Poisson mixture of normals truncated at `max_jumps`, evaluated with log-sum-exp.
#[derive(Debug, Clone)]
pub struct MertonMixtureLikelihood {
    pub max_jumps: usize,
}

impl ReturnLikelihood for MertonMixtureLikelihood {
    type Model = Merton;
    const METHOD: CalibrationMethod = CalibrationMethod::TimeSeriesMle;

    fn neg_log_likelihood(&self, m: &Merton, returns: &[f64], dt: f64) -> f64 {
        let jmax = self.max_jumps;
        let lam_dt = m.lambda * dt;
        let drift = (-m.lambda * m.jump_compensator() - 0.5 * m.sigma * m.sigma) * dt;

        let mut log_w = Vec::with_capacity(jmax + 1);
        let mut lw = -lam_dt;
        log_w.push(lw);
        for j in 1..=jmax {
            lw += lam_dt.ln() - (j as f64).ln();
            log_w.push(lw);
        }
        let means: Vec<f64> = (0..=jmax).map(|j| drift + j as f64 * m.mu_j).collect();
        let vars: Vec<f64> = (0..=jmax)
            .map(|j| m.sigma * m.sigma * dt + j as f64 * m.sigma_j * m.sigma_j)
            .collect();

        let mut terms = vec![0.0; jmax + 1];
        let mut total = 0.0;
        for &x in returns {
            for j in 0..=jmax {
                let z = x - means[j];
                terms[j] = log_w[j] - 0.5 * ((2.0 * PI * vars[j]).ln() + z * z / vars[j]);
            }
            let mx = terms.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            let s: f64 = terms.iter().map(|t| (t - mx).exp()).sum();
            total += mx + s.ln();
        }
        -total
    }
}

// ---------------------------------------------------------------- Heston (particle filter)

/// Bootstrap particle filter on the latent variance (full-truncation Euler transition).
///
/// Given r_t, the price shock z1 is known, so the variance step is propagated conditionally on
/// it: z2 = ρ z1 + √(1-ρ²) ε. That keeps the leverage effect in the likelihood. Random numbers
/// come from a fixed seed so the objective is deterministic across parameter evaluations.
#[derive(Debug, Clone)]
pub struct HestonParticleFilter {
    pub particles: usize,
    pub seed: u64,
}

impl ReturnLikelihood for HestonParticleFilter {
    type Model = Heston;
    const METHOD: CalibrationMethod = CalibrationMethod::TimeSeriesFilteredMle;

    fn neg_log_likelihood(&self, m: &Heston, returns: &[f64], dt: f64) -> f64 {
        const V_FLOOR: f64 = 1e-10;
        let n = self.particles;
        let nf = n as f64;
        let mut rng = StdRng::seed_from_u64(self.seed);
        let sqrt_dt = dt.sqrt();
        let rho_c = (1.0 - m.rho * m.rho).sqrt();

        let mut v = vec![m.v0; n];
        let mut next = vec![0.0; n];
        let mut log_w = vec![0.0; n];
        let mut ancestor = vec![0usize; n];
        let mut loglik = 0.0;

        for &x in returns {
            // Weight by p(r_t | v_{t-1}) = N(-v dt / 2, v dt).
            let mut max_lw = f64::NEG_INFINITY;
            for i in 0..n {
                let var = v[i].max(V_FLOOR) * dt;
                let z = x + 0.5 * var;
                log_w[i] = -0.5 * ((2.0 * PI * var).ln() + z * z / var);
                max_lw = max_lw.max(log_w[i]);
            }
            let sum: f64 = log_w.iter().map(|lw| (lw - max_lw).exp()).sum();
            if !(max_lw.is_finite() && sum > 0.0) {
                return f64::INFINITY;
            }
            loglik += max_lw + (sum / nf).ln();

            // Systematic resampling.
            let u0 = rng.gen::<f64>() / nf;
            let mut src = 0usize;
            let mut cum = (log_w[0] - max_lw).exp() / sum;
            for k in 0..n {
                let target = u0 + k as f64 / nf;
                while cum < target && src + 1 < n {
                    src += 1;
                    cum += (log_w[src] - max_lw).exp() / sum;
                }
                ancestor[k] = src;
            }

            // Propagate conditional on the observed return.
            for k in 0..n {
                let vi = v[ancestor[k]].max(0.0);
                let vp = vi.max(V_FLOOR);
                let z1 = (x + 0.5 * vp * dt) / (vp * dt).sqrt();
                let eps: f64 = rng.sample(StandardNormal);
                let z2 = m.rho * z1 + rho_c * eps;
                next[k] = vi + m.kappa * (m.theta - vi) * dt + m.xi * vi.sqrt() * sqrt_dt * z2;
            }
            std::mem::swap(&mut v, &mut next);
        }
        -loglik
    }
}

// ---------------------------------------------------------------- Surface loss (Eq. 3.10)

/// Σ w_ij (C_model - C_market)² over a single-date surface snapshot.
#[derive(Clone, Copy)]
pub struct SurfaceLoss<'a> {
    surface: &'a VolSurface,
}

impl<'a> SurfaceLoss<'a> {
    pub fn new(surface: &'a VolSurface) -> Self {
        Self { surface }
    }

    pub fn observations(&self) -> usize {
        self.surface.quote_count()
    }

    pub fn weighted_sse<M: PricingModel>(&self, model: &M) -> f64 {
        let mut sse = 0.0;
        for s in self.surface.slices() {
            let prices = model.call_prices(s.forward, &s.strikes, s.maturity, s.rate);
            for ((model_p, market_p), w) in prices.iter().zip(&s.prices).zip(&s.weights) {
                let e = model_p - market_p;
                sse += w * e * e;
            }
        }
        sse
    }
}
