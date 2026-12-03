use btc_data::ReturnSeries;
use btc_models::{Black, ParametricModel, PricingModel};

use crate::{
    objective::ReturnLikelihood,
    traits::{CalibrationError, CalibrationMethod, CalibrationReport, Calibrator, Optimizer},
};

// ---------------------------------------------------------------- Black (Eq. 3.3)

pub struct BlackMomentCalibrator<'a> {
    returns: &'a ReturnSeries,
}

impl<'a> BlackMomentCalibrator<'a> {
    pub fn new(returns: &'a ReturnSeries) -> Self {
        Self { returns }
    }
}

impl Calibrator for BlackMomentCalibrator<'_> {
    type Model = Black;

    fn calibrate(&self) -> Result<CalibrationReport<Black>, CalibrationError> {
        let stats = self.returns.stats().ok_or(CalibrationError::InsufficientData {
            needed: 4,
            found: self.returns.len(),
        })?;
        let sigma = stats.std_dev / self.returns.dt.sqrt();
        Ok(CalibrationReport {
            model: Black::new(sigma)?,
            method: CalibrationMethod::TimeSeriesMoments,
            objective: 0.0,
            observations: stats.n,
            evaluations: 0,
        })
    }
}

// ---------------------------------------------------------------- Generic time-series MLE

pub struct TimeSeriesMleCalibrator<'a, L, O> {
    returns: &'a ReturnSeries,
    likelihood: L,
    optimizer: O,
    enforce_admissible: bool,
}

impl<'a, L, O> TimeSeriesMleCalibrator<'a, L, O> {
    pub fn new(returns: &'a ReturnSeries, likelihood: L, optimizer: O) -> Self {
        Self { returns, likelihood, optimizer, enforce_admissible: true }
    }

    /// Reject parameter vectors failing `ParametricModel::is_admissible` (e.g. Feller).
    pub fn enforce_admissibility(mut self, enforce: bool) -> Self {
        self.enforce_admissible = enforce;
        self
    }
}

impl<L, O> Calibrator for TimeSeriesMleCalibrator<'_, L, O>
where
    L: ReturnLikelihood + Sync,
    L::Model: ParametricModel + PricingModel,
    O: Optimizer,
{
    type Model = L::Model;

    fn calibrate(&self) -> Result<CalibrationReport<L::Model>, CalibrationError> {
        const MIN_OBS: usize = 100;
        let rets = &self.returns.values[..];
        if rets.len() < MIN_OBS {
            return Err(CalibrationError::InsufficientData { needed: MIN_OBS, found: rets.len() });
        }

        let bounds = <L::Model as ParametricModel>::bounds();
        let (likelihood, dt, enforce) = (&self.likelihood, self.returns.dt, self.enforce_admissible);
        let objective = move |p: &[f64]| -> f64 {
            match <L::Model as ParametricModel>::from_params(p) {
                Ok(m) if !enforce || m.is_admissible() => likelihood.neg_log_likelihood(&m, rets, dt),
                _ => f64::INFINITY,
            }
        };

        let res = self.optimizer.minimize(&objective, &bounds);
        if !res.fx.is_finite() {
            return Err(CalibrationError::Optimisation(
                "no feasible parameter vector found; relax constraints or widen bounds".into(),
            ));
        }
        Ok(CalibrationReport {
            model: <L::Model as ParametricModel>::from_params(&res.x)?,
            method: L::METHOD,
            objective: res.fx,
            observations: rets.len(),
            evaluations: res.evaluations,
        })
    }
}
