use std::{fs, path::{Path, PathBuf}};

use anyhow::{Context, Result};
use btc_calibration::{DifferentialEvolution, HybridOptimizer, NelderMead};
use btc_data::DataConfig;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct AppConfig {
    pub data: DataConfig,
    pub optimiser: OptimiserConfig,
    pub likelihood: LikelihoodConfig,
    pub options: Option<OptionsConfig>,
    pub output: OutputConfig,
}

impl AppConfig {
    pub fn load(path: &Path) -> Result<Self> {
        let text = fs::read_to_string(path)
            .with_context(|| format!("reading config {}", path.display()))?;
        toml::from_str(&text).with_context(|| format!("parsing config {}", path.display()))
    }
}

#[derive(Deserialize)]
pub struct OptimiserConfig {
    pub seed: u64,
    pub population: usize,
    pub generations: usize,
    pub mutation: f64,
    pub crossover: f64,
    pub tolerance: f64,
    pub polish_iterations: usize,
    pub enforce_feller: bool,
}

impl OptimiserConfig {
    pub fn build(&self) -> HybridOptimizer {
        HybridOptimizer {
            global: DifferentialEvolution {
                population: self.population,
                generations: self.generations,
                mutation: self.mutation,
                crossover: self.crossover,
                tolerance: self.tolerance,
                seed: self.seed,
            },
            local: NelderMead {
                max_iterations: self.polish_iterations,
                tolerance: 1e-10,
                initial_step: 0.02,
            },
        }
    }
}

#[derive(Deserialize)]
pub struct LikelihoodConfig {
    pub max_jumps: usize,
    pub particles: usize,
    pub filter_seed: u64,
}

#[derive(Deserialize)]
pub struct OptionsConfig {
    pub risk_free_rate: f64,
    pub min_maturity_days: f64,
}

#[derive(Deserialize)]
pub struct OutputConfig {
    pub dir: PathBuf,
}
