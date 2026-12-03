use btc_models::{ModelError, PricingModel};
use serde::Serialize;

/// Objective to minimise. Non-finite values are treated as +∞ (infeasible).
pub type Objective<'a> = dyn Fn(&[f64]) -> f64 + Sync + 'a;

#[derive(Debug, Clone)]
pub struct OptimResult {
    pub x: Vec<f64>,
    pub fx: f64,
    pub evaluations: usize,
}

pub trait Optimizer {
    fn minimize(&self, objective: &Objective, bounds: &[(f64, f64)]) -> OptimResult;
}

pub(crate) fn sanitise(v: f64) -> f64 {
    if v.is_finite() { v } else { f64::INFINITY }
}

#[derive(Debug, Clone, Copy, Serialize)]
pub enum CalibrationMethod {
    TimeSeriesMoments,
    TimeSeriesMle,
    TimeSeriesFilteredMle,
    MarketImplied,
}

#[derive(Debug, Clone, Serialize)]
pub struct CalibrationReport<M> {
    pub model: M,
    pub method: CalibrationMethod,
    /// Final objective: negative log-likelihood, or weighted SSE for market-implied.
    pub objective: f64,
    pub observations: usize,
    pub evaluations: usize,
}

pub trait Calibrator {
    type Model: PricingModel;
    fn calibrate(&self) -> Result<CalibrationReport<Self::Model>, CalibrationError>;
}

#[derive(Debug, thiserror::Error)]
pub enum CalibrationError {
    #[error("not enough data: need at least {needed} observations, found {found}")]
    InsufficientData { needed: usize, found: usize },
    #[error("optimisation failed: {0}")]
    Optimisation(String),
    #[error(transparent)]
    Model(#[from] ModelError),
}
