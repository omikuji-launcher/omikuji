use anyhow::{Context, Result, anyhow, bail};
use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use toml::{Table, Value};

use super::art;
use super::index::GachaIndex;
use super::module::Effect;
use super::strategies;
use crate::archive_source;
use crate::fs_util::{is_windows_executable, set_executable, write_atomic};
use crate::gachas_dir;
use crate::i18n::Localized;
use crate::library::{CompanionWhen, LaunchConfig};
use crate::settings;
use crate::store::StoreGame;
use crate::string_enum::string_enum;

const SCHEMA_VERSION: i64 = 3;
const VERSION_FIELD: &str = "schema_version";
const EXTENDS: &str = "extends";
pub const MANIFEST_FILE: &str = "manifest.toml";
const COMPANION_REVISION: &str = "revision";

#[derive(Debug, Clone, Serialize)]
pub struct GachaManifest {
    pub id: String,
    pub display_name: String,
    pub app_id_prefix: String,
    pub editions: Vec<ManifestEdition>,
}

#[derive(Deserialize)]
struct ManifestFile {
    id: String,
    display_name: String,
    #[serde(default)]
    app_id_prefix: Option<String>,
    editions: IndexMap<String, Table>,
    #[serde(flatten)]
    shared: Table,
}

impl ManifestFile {
    fn parse(text: &str) -> Result<Self> {
        let table: Table = toml::from_str(text)?;
        let version = table.get(VERSION_FIELD).and_then(Value::as_integer);
        if version != Some(SCHEMA_VERSION) {
            bail!("unsupported schema_version {}", version.unwrap_or_default());
        }
        Ok(table.try_into()?)
    }
}

fn merge_editions(
    shared: &Table,
    editions: IndexMap<String, Table>,
) -> Result<IndexMap<String, Table>> {
    let mut resolved: IndexMap<String, Table> = IndexMap::new();
    for (id, own) in editions {
        let base = match own.get(EXTENDS) {
            Some(base) => base
                .as_str()
                .and_then(|base| resolved.get(base))
                .with_context(|| format!("edition {id} extends {base} which isn't above it"))?,
            None => shared,
        };
        let mut table = base.clone();
        overlay(&mut table, own);
        resolved.insert(id, table);
    }
    Ok(resolved)
}

fn read_edition(id: String, table: Table) -> Result<ManifestEdition> {
    let edition: ManifestEdition = table.try_into().with_context(|| format!("edition {id}"))?;
    Ok(ManifestEdition { id, ..edition })
}

pub fn unknown_fields(text: &str) -> Result<IndexMap<String, Vec<String>>> {
    let file = ManifestFile::parse(text)?;
    let mut unknown: IndexMap<String, Vec<String>> = IndexMap::new();
    for (id, mut written) in merge_editions(&file.shared, file.editions)? {
        written.retain(|key, _| key != VERSION_FIELD && key != EXTENDS);
        let understood = read_edition(id.clone(), written.clone())?.to_table()?;
        for field in fields_missing_from(&understood, &written) {
            unknown.entry(field).or_default().push(id.clone());
        }
    }
    Ok(unknown)
}

fn fields_missing_from(understood: &Table, written: &Table) -> Vec<String> {
    written
        .iter()
        .flat_map(|(key, value)| match (understood.get(key), value) {
            (None, _) => vec![key.clone()],
            (Some(Value::Table(understood)), Value::Table(written)) => {
                fields_missing_from(understood, written)
                    .into_iter()
                    .map(|field| format!("{key}.{field}"))
                    .collect()
            }
            _ => Vec::new(),
        })
        .collect()
}

fn overlay(base: &mut Table, own: Table) {
    for (key, value) in own {
        match (base.get_mut(&key), value) {
            (Some(Value::Table(base)), Value::Table(own)) => overlay(base, own),
            (Some(inherited), Value::Boolean(false)) if !inherited.is_bool() => {
                base.retain(|k, _| *k != key);
            }
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

impl GachaManifest {
    pub fn parse(text: &str) -> Result<Self> {
        let file = ManifestFile::parse(text)?;
        let manifest = Self {
            app_id_prefix: file.app_id_prefix.unwrap_or_else(|| file.id.clone()),
            id: file.id,
            display_name: file.display_name,
            editions: merge_editions(&file.shared, file.editions)?
                .into_iter()
                .map(|(id, table)| read_edition(id, table))
                .collect::<Result<_>>()?,
        };
        for edition in &manifest.editions {
            for source in [&edition.background_edition, &edition.news_edition] {
                if !source.is_empty() {
                    manifest.require_edition(source)?;
                }
            }
        }
        Ok(manifest)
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

    pub fn folder_name_for(&self, edition: &ManifestEdition) -> String {
        format!("{} ({})", self.display_name, edition.label.source())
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
}

impl ManifestEdition {
    fn to_table(&self) -> Result<Table> {
        let mut table = Table::try_from(self)?;
        let options = self
            .options
            .iter()
            .map(|option| Ok((option.id.clone(), Value::try_from(option)?)))
            .collect::<Result<Table>>()?;
        table.insert("options".into(), options.into());
        Ok(table)
    }

    pub fn companion_at(&self, exe: &Path) -> Option<&ManifestCompanion> {
        self.options
            .iter()
            .filter_map(|option| option.companion.as_ref())
            .find(|companion| companion.exe_path() == exe)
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
                    "edition '{}': option '{}' brings a second companion, only one is supported",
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

fn options_by_id<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<ManifestOption>, D::Error> {
    let options = IndexMap::<String, ManifestOption>::deserialize(deserializer)?;
    Ok(options
        .into_iter()
        .map(|(id, option)| ManifestOption { id, ..option })
        .collect())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestOption {
    #[serde(skip_deserializing)]
    pub id: String,
    pub label: Localized,
    #[serde(default)]
    pub description: Localized,
    #[serde(flatten)]
    pub effect: LaunchEffect,
    #[serde(default)]
    pub companion: Option<ManifestCompanion>,
    #[serde(default = "default_true")]
    pub at_install: bool,
    #[serde(default)]
    pub default: bool,
    #[serde(default)]
    pub required: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ActionColor {
    #[default]
    Text,
    Accent,
    Secondary,
    Error,
}

string_enum!(ActionColor {
    Text => "text",
    Accent => "accent",
    Secondary => "secondary",
    Error => "error",
});

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestAction {
    pub label: Localized,
    #[serde(default)]
    pub color: ActionColor,
    pub companion: ManifestCompanion,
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
        if !is_windows_executable(&exe) {
            set_executable(&exe)?;
        }
        Ok(exe)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestEdition {
    #[serde(skip_deserializing)]
    pub id: String,
    pub label: Localized,
    #[serde(default)]
    pub publisher: String,

    pub module: String,
    pub exe: String,
    pub data_folder: String,
    #[serde(default)]
    pub uses_temp_dir: bool,

    #[serde(default)]
    pub runner: String,
    #[serde(flatten)]
    pub effect: LaunchEffect,
    #[serde(default, deserialize_with = "options_by_id")]
    pub options: Vec<ManifestOption>,
    #[serde(default)]
    pub actions: IndexMap<String, ManifestAction>,

    #[serde(default)]
    pub art: IndexMap<String, String>,
    #[serde(default)]
    pub background_edition: String,
    #[serde(default)]
    pub news_edition: String,

    #[serde(default)]
    pub config: Table,
}

pub fn load_all() -> Vec<GachaManifest> {
    let index = GachaIndex::saved();
    let mut found = walk_manifests(&gachas_dir());
    found.sort_by_cached_key(|(game, m)| {
        let rank = index.as_ref().map(|index| index.rank(game));
        (rank, m.display_name.clone())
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

    fn write_manifest(root: &Path, schema_version: i64) {
        let dir = root.join("game");
        fs::create_dir_all(&dir).unwrap();
        let text = format!(
            r#"
            schema_version = {schema_version}
            id = "game"
            display_name = "Test Game"
            module = "test"
            exe = "Game.exe"
            data_folder = "Game_Data"

            [editions.global]
            label = "Global"
            "#
        );
        fs::write(dir.join(MANIFEST_FILE), text).unwrap();
    }

    #[test]
    fn walks_flat_layout() {
        let tmp = tempdir().unwrap();
        write_manifest(tmp.path(), SCHEMA_VERSION);

        let found = walk_manifests(tmp.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1.id, "game");
    }

    #[test]
    fn skips_wrong_schema_version() {
        let tmp = tempdir().unwrap();
        write_manifest(tmp.path(), 99);

        assert!(walk_manifests(tmp.path()).is_empty());
    }

    #[test]
    fn missing_dir_returns_empty() {
        let tmp = tempdir().unwrap();
        let missing = tmp.path().join("does_not_exist");
        assert!(walk_manifests(&missing).is_empty());
    }
}
