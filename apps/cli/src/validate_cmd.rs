use anyhow::Result;
use btc_data::{BarFrequency, KlineValidator};

use crate::{config::AppConfig, output, pipeline};

pub fn run(cfg: &AppConfig, rebuild_cache: bool) -> Result<()> {
    let klines = pipeline::load_klines(&cfg.data, rebuild_cache)?;
    // Source files are native 8h bars; 0.5 log-return is a very generous outlier threshold.
    let validator = KlineValidator::new(BarFrequency::EightHour.bucket_ms(), 0.5);
    let report = validator.validate(&klines);

    println!("{}", report.summary());
    for issue in report.issues.iter().take(10) {
        println!("  {issue:?}");
    }
    if report.issues.len() > 10 {
        println!("  ... and {} more (see validation.json)", report.issues.len() - 10);
    }

    let dir = output::create_run_dir(&cfg.output.dir, "validate")?;
    output::write_json(&dir, "validation.json", &report)?;
    println!("report written to {}", dir.display());
    Ok(())
}
