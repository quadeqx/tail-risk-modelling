use anyhow::{ensure, Result};
use btc_data::{
    filter_range, DataConfig, FuturesCsvLoader, Kline, KlineCache, PriceSeries, ReturnSeries,
};

/// Klines inside the configured date range, via the merged cache when one is configured.
pub fn load_klines(cfg: &DataConfig, rebuild_cache: bool) -> Result<Vec<Kline>> {
    let loader = FuturesCsvLoader::new(&cfg.futures_dir);
    let all = match &cfg.cache_path {
        Some(path) => {
            let cache = KlineCache::new(path);
            if rebuild_cache {
                cache.clear()?;
            }
            cache.load_or_build(&loader)?
        }
        None => loader.load_all()?,
    };
    let in_range = filter_range(&all, cfg.start, cfg.end);
    ensure!(!in_range.is_empty(), "no klines between {} and {}", cfg.start, cfg.end);
    Ok(in_range)
}

pub struct Dataset {
    pub kline_count: usize,
    pub prices: PriceSeries,
    pub returns: ReturnSeries,
}

pub fn build_dataset(cfg: &DataConfig, rebuild_cache: bool) -> Result<Dataset> {
    let klines = load_klines(cfg, rebuild_cache)?;
    let prices = PriceSeries::from_klines(&klines, cfg.frequency, cfg.annualisation_days)?;
    let returns = prices.log_returns();
    Ok(Dataset { kline_count: klines.len(), prices, returns })
}
