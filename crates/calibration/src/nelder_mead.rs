use std::cmp::Ordering;

use crate::{
    differential_evolution::DifferentialEvolution,
    traits::{sanitise, Objective, OptimResult, Optimizer},
};

/// Box-constrained (by clamping) Nelder–Mead, used to polish the DE solution.
#[derive(Debug, Clone)]
pub struct NelderMead {
    pub max_iterations: usize,
    pub tolerance: f64,
    /// Initial simplex step as a fraction of each parameter's range.
    pub initial_step: f64,
}

impl NelderMead {
    pub fn minimize_from(&self, objective: &Objective, bounds: &[(f64, f64)], x0: &[f64]) -> OptimResult {
        let n = x0.len();
        let eval = |x: &[f64]| sanitise(objective(x));
        let clamp = |mut x: Vec<f64>| {
            for (v, &(lo, hi)) in x.iter_mut().zip(bounds) {
                *v = v.clamp(lo, hi);
            }
            x
        };
        // c + t·(p - c)
        let along = |c: &[f64], p: &[f64], t: f64| -> Vec<f64> {
            clamp(c.iter().zip(p).map(|(ci, pi)| ci + t * (pi - ci)).collect())
        };

        let mut simplex: Vec<Vec<f64>> = vec![x0.to_vec()];
        for i in 0..n {
            let mut p = x0.to_vec();
            let step = self.initial_step * (bounds[i].1 - bounds[i].0);
            p[i] = if p[i] + step <= bounds[i].1 { p[i] + step } else { p[i] - step };
            simplex.push(p);
        }
        let mut f: Vec<f64> = simplex.iter().map(|p| eval(p)).collect();
        let mut evaluations = n + 1;

        for _ in 0..self.max_iterations {
            let mut order: Vec<usize> = (0..=n).collect();
            order.sort_by(|&a, &b| f[a].partial_cmp(&f[b]).unwrap_or(Ordering::Equal));
            simplex = order.iter().map(|&i| simplex[i].clone()).collect();
            f = order.iter().map(|&i| f[i]).collect();

            if f[0].is_finite()
                && (f[n] - f[0]).abs() <= self.tolerance * (f[0].abs() + f[n].abs() + 1e-12)
            {
                break;
            }

            let centroid: Vec<f64> = (0..n)
                .map(|j| simplex[..n].iter().map(|p| p[j]).sum::<f64>() / n as f64)
                .collect();
            let worst = simplex[n].clone();

            let xr = along(&centroid, &worst, -1.0);
            let fr = eval(&xr);
            evaluations += 1;

            if fr < f[0] {
                let xe = along(&centroid, &worst, -2.0);
                let fe = eval(&xe);
                evaluations += 1;
                if fe < fr { simplex[n] = xe; f[n] = fe; } else { simplex[n] = xr; f[n] = fr; }
            } else if fr < f[n - 1] {
                simplex[n] = xr;
                f[n] = fr;
            } else {
                let outside = fr < f[n];
                let xc = if outside { along(&centroid, &worst, -0.5) } else { along(&centroid, &worst, 0.5) };
                let fc = eval(&xc);
                evaluations += 1;
                if fc < fr.min(f[n]) {
                    simplex[n] = xc;
                    f[n] = fc;
                } else {
                    let best = simplex[0].clone();
                    for i in 1..=n {
                        simplex[i] = along(&best, &simplex[i], 0.5);
                        f[i] = eval(&simplex[i]);
                    }
                    evaluations += n;
                }
            }
        }

        let best = (0..=n)
            .min_by(|&a, &b| f[a].partial_cmp(&f[b]).unwrap_or(Ordering::Equal))
            .expect("simplex is non-empty");
        OptimResult { x: simplex[best].clone(), fx: f[best], evaluations }
    }
}

/// Global search (DE) followed by local polish (Nelder–Mead).
#[derive(Debug, Clone)]
pub struct HybridOptimizer {
    pub global: DifferentialEvolution,
    pub local: NelderMead,
}

impl Optimizer for HybridOptimizer {
    fn minimize(&self, objective: &Objective, bounds: &[(f64, f64)]) -> OptimResult {
        let g = self.global.minimize(objective, bounds);
        let l = self.local.minimize_from(objective, bounds, &g.x);
        let evaluations = g.evaluations + l.evaluations;
        if l.fx < g.fx {
            OptimResult { evaluations, ..l }
        } else {
            OptimResult { evaluations, ..g }
        }
    }
}
