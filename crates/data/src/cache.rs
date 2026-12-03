use std::fs;
use std::path::{Path, PathBuf};

use crate::loader::FuturesCsvLoader;
use crate::schema::{DataError, Kline};

/// Single-file cache of the merged kline series, so ~1,800 daily files are not re-parsed on
/// every run. The cache is stale (and rebuilt) when any source CSV is newer than it.
pub struct KlineCache {
    path: PathBuf,
}

impl KlineCache {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load_or_build(&self, loader: &FuturesCsvLoader) -> Result<Vec<Kline>, DataError> {
        if self.is_fresh(loader)? {
            return self.read();
        }
        let klines = loader.load_all()?;
        self.write(&klines)?;
        Ok(klines)
    }

    /// Removes the cache file (a missing file is not an error).
    pub fn clear(&self) -> Result<(), DataError> {
        match fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(source) => Err(DataError::Io { path: self.path.clone(), source }),
        }
    }

    fn is_fresh(&self, loader: &FuturesCsvLoader) -> Result<bool, DataError> {
        let Ok(cache_time) = fs::metadata(&self.path).and_then(|m| m.modified()) else {
            return Ok(false);
        };
        for file in loader.csv_files()? {
            let modified = fs::metadata(&file)
                .and_then(|m| m.modified())
                .map_err(|source| DataError::Io { path: file.clone(), source })?;
            if modified > cache_time {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn read(&self) -> Result<Vec<Kline>, DataError> {
        let csv_err = |source| DataError::Csv { path: self.path.clone(), source };
        let mut reader = csv::Reader::from_path(&self.path).map_err(csv_err)?;
        let mut out = Vec::new();
        for record in reader.deserialize::<Kline>() {
            out.push(record.map_err(csv_err)?);
        }
        Ok(out)
    }

    fn write(&self, klines: &[Kline]) -> Result<(), DataError> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .map_err(|source| DataError::Io { path: parent.to_path_buf(), source })?;
        }
        let csv_err = |source| DataError::Csv { path: self.path.clone(), source };
        let mut writer = csv::Writer::from_path(&self.path).map_err(csv_err)?;
        for k in klines {
            writer.serialize(k).map_err(csv_err)?;
        }
        writer
            .flush()
            .map_err(|source| DataError::Io { path: self.path.clone(), source })?;
        Ok(())
    }
}
