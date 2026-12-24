use std::path::PathBuf;

use anyhow::{Result, bail};
use serde::Deserialize;

use crate::fs_util::write_atomic;
use crate::gachas_dir;

pub const FILE: &str = "index.toml";
const SCHEMA_VERSION: u32 = 3;

#[derive(Debug, Deserialize)]
pub struct GachaIndex {
    schema_version: u32,
    pub gachas: Vec<String>,
}

impl GachaIndex {
    pub fn parse(body: &str) -> Result<Self> {
        let index: Self = toml::from_str(body)?;
        if index.schema_version != SCHEMA_VERSION {
            bail!(
                "gacha index schema_version {} not supported (expected {})",
                index.schema_version,
                SCHEMA_VERSION
            );
        }
        Ok(index)
    }

    pub fn saved() -> Option<Self> {
        let body = fs_err::read_to_string(path()).ok()?;
        Self::parse(&body)
            .inspect_err(|e| tracing::warn!("ignoring the saved gacha index: {e:#}"))
            .ok()
    }

    pub fn rank(&self, game: &str) -> usize {
        self.gachas
            .iter()
            .position(|listed| listed == game)
            .unwrap_or(self.gachas.len())
    }
}

pub fn save(body: &str) -> Result<()> {
    Ok(write_atomic(&path(), body)?)
}

fn path() -> PathBuf {
    gachas_dir().join(FILE)
}
