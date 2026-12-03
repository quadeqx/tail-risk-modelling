mod calibrate_cmd;
mod config;
mod output;
mod pipeline;
mod validate_cmd;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};

use config::AppConfig;

#[derive(Parser)]
#[command(name = "risk", version, about = "Tail risk and hedging error in Bitcoin futures derivatives")]
struct Cli {
    #[arg(long, global = true, default_value = "config/default.toml")]
    config: PathBuf,

    /// Delete and rebuild the merged kline cache before running.
    #[arg(long, global = true)]
    rebuild_cache: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check the raw kline files for gaps, duplicates, bad OHLC rows and outlier returns.
    Validate,
    /// Objective 1: calibrate Black, Merton and Heston (time-series; plus market-implied with --options).
    Calibrate {
        /// Options snapshot CSV: quote_time_ms,expiry_ms,strike,kind,bid,ask,forward
        #[arg(long)]
        options: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let cfg = AppConfig::load(&cli.config)?;
    match cli.command {
        Command::Validate => validate_cmd::run(&cfg, cli.rebuild_cache),
        Command::Calibrate { options } => {
            calibrate_cmd::run(&cfg, options.as_deref(), cli.rebuild_cache)
        }
    }
}
