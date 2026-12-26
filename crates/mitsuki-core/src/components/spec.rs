use crate::archive::ArchiveKind;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct ComponentSpec {
    pub name: &'static str,
    pub source: Source,
    pub extract: ExtractStrategy,
    pub dest: &'static str,
    pub settings_key: SettingsKey,
    pub system_probe: Option<fn() -> Option<PathBuf>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsKey {
    UmuRun,
    Hpatchz,
    Legendary,
    Gogdl,
    Nile,
    EglDummy,
    Comet,
    GalaxyDummy,
    Noisette,
}

#[derive(Debug, Clone, Copy)]
pub enum Source {
    GithubRelease { asset_matcher: fn(&str) -> bool },
    // marker is a static sentinel so teh version check can distinguish installed vs missing
    DirectUrl { marker: &'static str },
}

#[derive(Debug, Clone, Copy)]
pub enum ExtractStrategy {
    Raw,
    Archive {
        kind: ArchiveKind,
        inner_path: &'static str,
    },
}

#[derive(Debug, Clone)]
pub enum ComponentStatus {
    Installed { version: String, path: PathBuf },
    Custom { path: PathBuf },
    System { path: PathBuf },
    Missing,
}

impl ComponentStatus {
    pub fn into_path(self) -> Option<PathBuf> {
        match self {
            Self::Installed { path, .. } | Self::Custom { path } | Self::System { path } => {
                Some(path)
            }
            Self::Missing => None,
        }
    }

    pub fn version_label(&self) -> String {
        match self {
            Self::Installed { version, .. } => version.clone(),
            Self::Custom { .. } => "custom".into(),
            Self::System { .. } => "system".into(),
            Self::Missing => "not installed".into(),
        }
    }
}
