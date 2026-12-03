use std::path::Path;

use anyhow::{Context, Result};
use btc_calibration::{
    BlackMomentCalibrator, CalibrationReport, Calibrator, HestonParticleFilter,
    ImpliedCalibrator, MertonMixtureLikelihood, TimeSeriesMleCalibrator,
};
use btc_data::{DescriptiveStats, OptionQuoteLoader, VolSurface};
use btc_models::{Black, Heston, Merton, ParametricModel};
use serde::Serialize;

use crate::{config::AppConfig, output, pipeline};

#[derive(Serialize)]
struct TimeSeriesOutput {
    observations: usize,
    filled_gaps: usize,
    dt_years: f64,
    stats: DescriptiveStats,
    black: CalibrationReport<Black>,
    merton: CalibrationReport<Merton>,
    heston: CalibrationReport<Heston>,
}

#[derive(Serialize)]
struct ImpliedOutput {
    quotes: usize,
    black: CalibrationReport<Black>,
    merton: CalibrationReport<Merton>,
    heston: CalibrationReport<Heston>,
}

fn print_report<M: ParametricModel>(name: &str, r: &CalibrationReport<M>) {
    println!("\n{name}  [{:?}]  objective = {:.6}  evals = {}", r.method, r.objective, r.evaluations);
    for (n, v) in M::PARAM_NAMES.iter().zip(r.model.params()) {
        println!("  {n:<8} = {v:.6}");
    }
}

pub fn run(cfg: &AppConfig, options: Option<&Path>, rebuild_cache: bool) -> Result<()> {
    // ---- data
    let data = pipeline::build_dataset(&cfg.data, rebuild_cache)?;
    let returns = &data.returns;
    let stats = returns.stats().context("too few returns for descriptive statistics")?;
    println!(
        "{} klines -> {} bars ({} forward-filled), {} returns, dt = {:.6} y",
        data.kline_count,
        data.prices.len(),
        data.prices.filled_count(),
        returns.len(),
        returns.dt
    );
    println!(
        "mean {:.3e}  sd {:.5}  skew {:.3}  ex.kurt {:.3}  JB {:.1}",
        stats.mean, stats.std_dev, stats.skewness, stats.excess_kurtosis, stats.jarque_bera
    );

    let run_dir = output::create_run_dir(&cfg.output.dir, "calibration")?;

    // ---- time-series calibration
    let black = BlackMomentCalibrator::new(returns).calibrate()?;
    let merton = TimeSeriesMleCalibrator::new(
        returns,
        MertonMixtureLikelihood { max_jumps: cfg.likelihood.max_jumps },
        cfg.optimiser.build(),
    )
    .calibrate()?;
    let heston = TimeSeriesMleCalibrator::new(
        returns,
        HestonParticleFilter { particles: cfg.likelihood.particles, seed: cfg.likelihood.filter_seed },
        cfg.optimiser.build(),
    )
    .enforce_admissibility(cfg.optimiser.enforce_feller)
    .calibrate()?;

    print_report("Black", &black);
    print_report("Merton", &merton);
    print_report("Heston", &heston);

    let ts = TimeSeriesOutput {
        observations: returns.len(),
        filled_gaps: data.prices.filled_count(),
        dt_years: returns.dt,
        stats,
        black,
        merton,
        heston,
    };
    output::write_json(&run_dir, "calibration_timeseries.json", &ts)?;

    // ---- market-implied calibration (needs an options snapshot)
    match options {
        Some(path) => {
            let ocfg = cfg.options.as_ref().context("missing [options] section in config")?;
            let quotes = OptionQuoteLoader::load(path, ocfg.risk_free_rate)?;
            let surface = VolSurface::from_quotes(&quotes, ocfg.min_maturity_days / 365.0)?;
            let feller = cfg.optimiser.enforce_feller;

            let black = ImpliedCalibrator::<Black, _>::new(&surface, cfg.optimiser.build()).calibrate()?;
            let merton = ImpliedCalibrator::<Merton, _>::new(&surface, cfg.optimiser.build()).calibrate()?;
            let heston = ImpliedCalibrator::<Heston, _>::new(&surface, cfg.optimiser.build())
                .enforce_admissibility(feller)
                .calibrate()?;

            print_report("Black (implied)", &black);
            print_report("Merton (implied)", &merton);
            print_report("Heston (implied)", &heston);

            let out = ImpliedOutput { quotes: surface.quote_count(), black, merton, heston };
            output::write_json(&run_dir, "calibration_implied.json", &out)?;
        }
        None => println!("\nNo --options file given: skipping market-implied calibration."),
    }

    println!("\nresults written to {}", run_dir.display());
    Ok(())
}
