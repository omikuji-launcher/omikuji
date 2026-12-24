use anyhow::{Context, Result, anyhow, bail};
use indexmap::IndexMap;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use toml::{Table, Value};

use super::art;
use super::index::GachaIndex;
use super::module::Effect;
use super::strategies;
use crate::archive_source;
use crate::fs_util::write_atomic;
use crate::gachas_dir;
use crate::library::{CompanionWhen, LaunchConfig};
use crate::settings;
use crate::store::StoreGame;

pub const SCHEMA_VERSION: u32 = 2;
pub const MANIFEST_FILE: &str = "manifest.toml";
const COMPANION_REVISION: &str = "revision";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GachaManifest {
    pub schema_version: u32,

    pub id: String,

    pub game_slug: String,

    pub display_name: String,
    pub publisher: String,

    pub module: String,

    pub app_id_prefix: String,

    #[serde(default)]
    pub exe_name: String,
    #[serde(default)]
    pub data_folder: String,
    pub editions: Vec<ManifestEdition>,

    #[serde(default)]
    pub category: String,

    #[serde(default)]
    pub anti_cheat: String,
    #[serde(default)]
    pub runner: String,
    #[serde(default)]
    pub telemetry_block: Vec<String>,
    #[serde(default)]
    pub options: Vec<ManifestOption>,
    #[serde(default)]
    pub env: IndexMap<String, String>,
    #[serde(default)]
    pub args: Vec<String>,

    #[serde(default)]
    pub letter_fallback: String,

    #[serde(default = "default_true")]
    pub uses_temp_dir: bool,

    #[serde(default)]
    pub strategy_config: Table,
}

impl GachaManifest {
    pub fn companion_at(&self, exe: &Path) -> Option<&ManifestCompanion> {
        self.options
            .iter()
            .filter_map(|option| option.companion.as_ref())
            .find(|companion| companion.exe_path() == exe)
    }

    pub fn parse(text: &str) -> Result<Self> {
        let mut manifest: Self = toml::from_str(text)?;
        if manifest.schema_version != SCHEMA_VERSION {
            bail!("unsupported schema_version {}", manifest.schema_version);
        }
        for edition in &mut manifest.editions {
            inherit(&mut edition.exe_name, &manifest.exe_name);
            inherit(&mut edition.data_folder, &manifest.data_folder);
            inherit(&mut edition.module, &manifest.module);
            edition.uses_temp_dir.get_or_insert(manifest.uses_temp_dir);
            if edition.exe_name.is_empty() || edition.data_folder.is_empty() {
                bail!("edition {} has no exe_name or data_folder", edition.id);
            }
        }
        for edition in &manifest.editions {
            for source in [&edition.background_edition, &edition.news_edition] {
                if !source.is_empty() {
                    manifest.require_edition(source)?;
                }
            }
        }
        Ok(manifest)
    }

    pub fn strategy_config<T: DeserializeOwned>(&self, edition: &ManifestEdition) -> Result<T> {
        let mut merged = self.strategy_config.clone();
        merged.extend(edition.strategy_config.clone());
        Value::Table(merged)
            .try_into()
            .with_context(|| format!("strategy_config of {} {}", self.id, edition.id))
    }

    pub fn primary_app_id(&self) -> String {
        let edition = self.editions.first().map_or("global", |e| e.id.as_str());
        strategies::build_app_id(self, edition)
    }

    pub fn store_game(&self) -> StoreGame {
        StoreGame {
            app_name: self.id.clone(),
            title: self.display_name.clone(),
            banner: art::cached_art(self, art::BANNER),
            coverart: art::cached_art(self, art::POSTER),
            icon: Some(art::resolve_art(self, art::ICON)).filter(|url| !url.is_empty()),
            is_installed: false,
            install_path: None,
        }
    }

    pub fn display_name_for(&self, edition: &ManifestEdition) -> String {
        format!("{} ({})", self.display_name, edition.label)
    }

    pub fn edition(&self, id: &str) -> Option<&ManifestEdition> {
        self.editions.iter().find(|e| e.id == id)
    }

    pub fn require_edition(&self, id: &str) -> Result<&ManifestEdition> {
        self.edition_index(id).map(|index| &self.editions[index])
    }

    pub fn edition_index(&self, id: &str) -> Result<usize> {
        self.editions
            .iter()
            .position(|e| e.id == id)
            .ok_or_else(|| anyhow!("edition '{}' not found in manifest '{}'", id, self.id))
    }

    pub fn apply_options(
        &self,
        accepted: &[String],
        launch: &mut LaunchConfig,
    ) -> Option<&ManifestCompanion> {
        let mut companion = None;
        for opt in self
            .options
            .iter()
            .filter(|o| o.required || accepted.iter().any(|a| a == &o.id))
        {
            opt.effect.apply(launch);

            let Some(spec) = &opt.companion else { continue };
            if companion.is_some() {
                tracing::warn!(
                    "manifest '{}': option '{}' brings a second companion, only one is supported",
                    self.id,
                    opt.id
                );
                continue;
            }
            spec.apply_to(launch);
            companion = Some(spec);
        }
        companion
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestOption {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(flatten)]
    pub effect: LaunchEffect,
    #[serde(default)]
    pub companion: Option<ManifestCompanion>,
    #[serde(default = "default_true")]
    pub at_install: bool,
    #[serde(default)]
    pub required: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LaunchEffect {
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: IndexMap<String, String>,
}

impl From<Effect> for LaunchEffect {
    fn from(effect: Effect) -> Self {
        Self {
            args: effect.args,
            env: effect.env,
        }
    }
}

impl LaunchEffect {
    pub fn is_empty(&self) -> bool {
        self.args.is_empty() && self.env.is_empty()
    }

    pub fn is_applied(&self, launch: &LaunchConfig) -> bool {
        !self.is_empty()
            && self.args.iter().all(|a| launch.args.contains(a))
            && self.env.iter().all(|(k, v)| launch.env.get(k) == Some(v))
    }

    pub fn apply_under(&self, launch: &mut LaunchConfig) {
        let args: Vec<String> = self
            .args
            .iter()
            .filter(|arg| !launch.args.contains(arg))
            .cloned()
            .collect();
        launch.args.splice(0..0, args);
        for (key, value) in &self.env {
            launch
                .env
                .entry(key.clone())
                .or_insert_with(|| value.clone());
        }
    }

    pub fn apply(&self, launch: &mut LaunchConfig) {
        for arg in &self.args {
            if !launch.args.contains(arg) {
                launch.args.push(arg.clone());
            }
        }
        launch
            .env
            .extend(self.env.iter().map(|(k, v)| (k.clone(), v.clone())));
    }

    pub fn strip(&self, launch: &mut LaunchConfig) {
        launch.args.retain(|a| !self.args.contains(a));
        launch
            .env
            .retain(|k, v| self.env.get(k).is_none_or(|ours| ours != v));
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CompanionSource {
    Release { repo: String },
    Assets { file: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestCompanion {
    pub name: String,
    #[serde(flatten)]
    pub source: CompanionSource,
    pub exe: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub when: CompanionWhen,
    #[serde(default)]
    pub delay: u32,
}

impl ManifestCompanion {
    pub fn install_dir(&self) -> PathBuf {
        crate::tools_dir().join(&self.name)
    }

    pub fn exe_path(&self) -> PathBuf {
        self.install_dir().join(&self.exe)
    }

    pub fn apply_to(&self, launch: &mut LaunchConfig) {
        launch.companion = self.exe_path().to_string_lossy().into_owned();
        launch.companion_args = self.args.clone();
        launch.companion_when = self.when;
        launch.companion_delay = self.delay;
    }

    pub async fn ensure(&self) -> Result<PathBuf> {
        let exe = self.exe_path();
        let revision_file = self.install_dir().join(COMPANION_REVISION);
        let installed = archive_source::stored_revision(&exe, &revision_file);
        let fresh = match &self.source {
            CompanionSource::Release { repo } => {
                let link = archive_source::RepoLink::parse(repo)
                    .ok_or_else(|| anyhow!("unusable repo link: {repo}"))?;
                let (tag, url) =
                    archive_source::latest_asset(&link.releases_api_url(), &self.exe).await?;
                if installed.as_deref() == Some(tag.as_str()) {
                    None
                } else {
                    archive_source::download_if_changed(&url, &exe, None).await?;
                    Some(tag)
                }
            }
            CompanionSource::Assets { file } => {
                let url = settings::get()
                    .assets
                    .url(file)
                    .ok_or_else(|| anyhow!("assets.fetch_url in settings.toml is empty"))?;
                archive_source::download_if_changed(&url, &exe, installed.as_deref()).await?
            }
        };
        if let Some(revision) = fresh {
            write_atomic(&revision_file, revision)?;
        }
        Ok(exe)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestEdition {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub exe_name: String,
    #[serde(default)]
    pub data_folder: String,

    #[serde(default)]
    pub module: String,
    #[serde(default)]
    pub uses_temp_dir: Option<bool>,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub background_edition: String,
    #[serde(default)]
    pub news_edition: String,
    #[serde(flatten)]
    pub effect: LaunchEffect,

    #[serde(default)]
    pub strategy_config: Table,
}

fn inherit(own: &mut String, fallback: &str) {
    if own.is_empty() {
        fallback.clone_into(own);
    }
}

pub fn load_all() -> Vec<GachaManifest> {
    let index = GachaIndex::saved();
    let mut found = walk_manifests(&gachas_dir());
    found.sort_by_cached_key(|(game, m)| {
        let rank = index.as_ref().map(|index| index.rank(game));
        (rank, m.publisher.clone(), m.display_name.clone())
    });
    let mut seen = HashSet::new();
    found
        .into_iter()
        .map(|(_, m)| m)
        .filter(|m| seen.insert(m.id.clone()))
        .collect()
}

pub fn find(id: &str) -> Option<GachaManifest> {
    load_all().into_iter().find(|m| m.id == id)
}

fn walk_manifests(root: &Path) -> Vec<(String, GachaManifest)> {
    let Ok(games) = fs_err::read_dir(root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for game in games.flatten() {
        let manifest_path = game.path().join(MANIFEST_FILE);
        let Ok(data) = fs_err::read_to_string(&manifest_path) else {
            continue;
        };
        match GachaManifest::parse(&data) {
            Ok(m) => out.push((game.file_name().to_string_lossy().into_owned(), m)),
            Err(e) => tracing::warn!("skipping {}: {:#}", manifest_path.display(), e),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs_err as fs;
    use tempfile::tempdir;

    fn example_manifest() -> GachaManifest {
        GachaManifest {
            schema_version: SCHEMA_VERSION,
            id: "test.game".into(),
            game_slug: "game".into(),
            display_name: "Test Game".into(),
            publisher: "Test Publisher".into(),
            module: "test".into(),
            app_id_prefix: "game".into(),
            exe_name: String::new(),
            data_folder: String::new(),
            editions: vec![ManifestEdition {
                id: "global".into(),
                label: "Global".into(),
                exe_name: "Game.exe".into(),
                data_folder: "Game_Data".into(),
                module: String::new(),
                uses_temp_dir: None,
                icon: String::new(),
                background_edition: String::new(),
                news_edition: String::new(),
                effect: LaunchEffect::default(),
                strategy_config: Table::new(),
            }],
            category: "Test".into(),
            anti_cheat: String::new(),
            runner: String::new(),
            telemetry_block: vec![],
            options: vec![],
            env: IndexMap::new(),
            args: vec![],
            letter_fallback: "T".into(),
            uses_temp_dir: true,
            strategy_config: Table::new(),
        }
    }

    fn write_manifest(root: &Path, m: &GachaManifest) {
        let dir = root.join(&m.game_slug);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(MANIFEST_FILE), toml::to_string_pretty(m).unwrap()).unwrap();
    }

    #[test]
    fn walks_flat_layout() {
        let tmp = tempdir().unwrap();
        write_manifest(tmp.path(), &example_manifest());

        let found = walk_manifests(tmp.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1.id, "test.game");
    }

    #[test]
    fn skips_wrong_schema_version() {
        let tmp = tempdir().unwrap();
        let mut m = example_manifest();
        m.schema_version = 99;
        write_manifest(tmp.path(), &m);

        assert!(walk_manifests(tmp.path()).is_empty());
    }

    #[test]
    fn missing_dir_returns_empty() {
        let tmp = tempdir().unwrap();
        let missing = tmp.path().join("does_not_exist");
        assert!(walk_manifests(&missing).is_empty());
    }
}
