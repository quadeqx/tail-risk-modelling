use std::cmp::Ordering;

use rand::{rngs::StdRng, Rng, SeedableRng};
use rayon::prelude::*;

use crate::traits::{sanitise, Objective, OptimResult, Optimizer};

/// DE/rand/1/bin with parallel fitness evaluation. Deterministic for a fixed seed.
#[derive(Debug, Clone)]
pub struct DifferentialEvolution {
    pub population: usize,
    pub generations: usize,
    pub mutation: f64,
    pub crossover: f64,
    pub tolerance: f64,
    pub seed: u64,
}

impl DifferentialEvolution {
    fn evaluate_all(objective: &Objective, points: &[Vec<f64>]) -> Vec<f64> {
        points.par_iter().map(|x| sanitise(objective(x))).collect()
    }
}

impl Optimizer for DifferentialEvolution {
    fn minimize(&self, objective: &Objective, bounds: &[(f64, f64)]) -> OptimResult {
        let dim = bounds.len();
        let np = self.population.max(4);
        let mut rng = StdRng::seed_from_u64(self.seed);

        let mut pop: Vec<Vec<f64>> = (0..np)
            .map(|_| bounds.iter().map(|&(lo, hi)| rng.gen_range(lo..hi)).collect())
            .collect();
        let mut fit = Self::evaluate_all(objective, &pop);
        let mut evaluations = np;

        for _ in 0..self.generations {
            let trials: Vec<Vec<f64>> = (0..np)
                .map(|i| {
                    let mut chosen = [usize::MAX; 3];
                    for s in 0..3 {
                        loop {
                            let c = rng.gen_range(0..np);
                            if c != i && !chosen[..s].contains(&c) {
                                chosen[s] = c;
                                break;
                            }
                        }
                    }
                    let [a, b, c] = chosen;
                    let j_rand = rng.gen_range(0..dim);
                    (0..dim)
                        .map(|j| {
                            if j == j_rand || rng.gen::<f64>() < self.crossover {
                                let v = pop[a][j] + self.mutation * (pop[b][j] - pop[c][j]);
                                let (lo, hi) = bounds[j];
                                if v < lo || v > hi { rng.gen_range(lo..hi) } else { v }
                            } else {
                                pop[i][j]
                            }
                        })
                        .collect()
                })
                .collect();

            let trial_fit = Self::evaluate_all(objective, &trials);
            evaluations += np;
            for i in 0..np {
                if trial_fit[i] <= fit[i] {
                    pop[i] = trials[i].clone();
                    fit[i] = trial_fit[i];
                }
            }

            // Converged when the population's fitness spread collapses.
            let finite: Vec<f64> = fit.iter().cloned().filter(|f| f.is_finite()).collect();
            if finite.len() > 1 {
                let mean = finite.iter().sum::<f64>() / finite.len() as f64;
                let var = finite.iter().map(|f| (f - mean).powi(2)).sum::<f64>()
                    / finite.len() as f64;
                if var.sqrt() <= self.tolerance * (mean.abs() + 1e-12) {
                    break;
                }
            }
        }

        let best = (0..np)
            .min_by(|&a, &b| fit[a].partial_cmp(&fit[b]).unwrap_or(Ordering::Equal))
            .expect("population is non-empty");
        OptimResult { x: pop[best].clone(), fx: fit[best], evaluations }
    }
}
