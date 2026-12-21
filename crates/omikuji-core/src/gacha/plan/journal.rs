use std::collections::HashSet;
use std::fmt::Display;
use std::hash::Hash;
use std::io::{self, Write};
use std::path::PathBuf;
use std::str::FromStr;

use fs_err::OpenOptions;

pub struct Journal(PathBuf);

impl Journal {
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
    }

    pub fn entries<T: FromStr + Eq + Hash>(&self) -> HashSet<T> {
        fs_err::read_to_string(&self.0)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| line.trim().parse().ok())
            .collect()
    }

    pub fn record(&self, entry: impl Display) -> io::Result<()> {
        let mut log = OpenOptions::new().create(true).append(true).open(&self.0)?;
        writeln!(log, "{entry}")
    }

    pub fn exists(&self) -> bool {
        self.0.exists()
    }

    pub fn start(&self) -> io::Result<()> {
        OpenOptions::new().create(true).append(true).open(&self.0)?;
        Ok(())
    }

    pub fn restart(&self) -> io::Result<()> {
        fs_err::File::create(&self.0)?;
        Ok(())
    }

    pub fn clear(&self) {
        let _ = fs_err::remove_file(&self.0);
    }
}
