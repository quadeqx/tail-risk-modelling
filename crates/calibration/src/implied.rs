use std::marker::PhantomData;

use btc_data::VolSurface;
use btc_models::{ParametricModel, PricingModel};

use crate::{
    objective::SurfaceLoss,
    traits::{CalibrationError, CalibrationMethod, CalibrationReport, Calibrator, Optimizer},
};

/// Market-implied calibration (Eq. 3.10) against a single-date surface snapshot.
pub struct ImpliedCalibrator<'a, M, O> {
    surface: &'a VolSurface,
    optimizer: O,
    enforce_admissible: bool,
    _model: PhantomData<M>,
}

impl<'a, M, O> ImpliedCalibrator<'a, M, O> {
    pub fn new(surface: &'a VolSurface, optimizer: O) -> Self {
        Self { surface, optimizer, enforce_admissible: true, _model: PhantomData }
    }

    pub fn enforce_admissibility(mut self, enforce: bool) -> Self {
        self.enforce_admissible = enforce;
        self
    }
}

impl<M, O> Calibrator for ImpliedCalibrator<'_, M, O>
where
    M: ParametricModel + PricingModel,
    O: Optimizer,
{
    type Model = M;

    fn calibrate(&self) -> Result<CalibrationReport<M>, CalibrationError> {
        let loss = SurfaceLoss::new(self.surface);
        let enforce = self.enforce_admissible;
        let bounds = M::bounds();

        let objective = move |p: &[f64]| -> f64 {
            let Ok(model) = M::from_params(p) else { return f64::INFINITY };
            if enforce && !model.is_admissible() {
                return f64::INFINITY;
            }
            loss.weighted_sse(&model)
        };

        let res = self.optimizer.minimize(&objective, &bounds);
        if !res.fx.is_finite() {
            return Err(CalibrationError::Optimisation("no feasible parameter vector found".into()));
        }
        Ok(CalibrationReport {
            model: M::from_params(&res.x)?,
            method: CalibrationMethod::MarketImplied,
            objective: res.fx,
            observations: loss.observations(),
            evaluations: res.evaluations,
        })
    }
}
