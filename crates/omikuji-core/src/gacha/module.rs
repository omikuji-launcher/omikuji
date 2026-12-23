use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use omikuji_module::files::Files;
pub use omikuji_module::packs::{Effect, Pack, PackFiles, PackKind, PackSet};
use omikuji_module::pulls::{PullsHistory, SavedPulls};
use omikuji_module::showcase::{Background, News};
pub use omikuji_module::{Abilities, InstallSize};
use omikuji_module::{Call, Game, Question, Update};
use omikuji_module_host::{Module, Workshop};
use serde::de::DeserializeOwned;
use tokio::runtime::Handle;
use tokio::task;

use super::manifest::{self, GachaManifest, ManifestEdition};
use super::plan::{Job, Plan, Worker};
use super::wasm::{self, ModuleHost};
use super::{state, strategies};
use crate::library::Game as LibraryGame;
use crate::process::UpdateKind;

#[derive(Clone, Copy)]
pub struct Target<'a> {
    pub manifest: &'a GachaManifest,
    pub edition: &'a ManifestEdition,
}

impl<'a> Target<'a> {
    pub fn new(manifest: &'a GachaManifest, edition_id: &str) -> Result<Self> {
        Ok(Self {
            manifest,
            edition: manifest.require_edition(edition_id)?,
        })
    }

    pub fn background_source(self) -> Self {
        self.or_edition(&self.edition.background_edition)
    }

    pub fn news_source(self) -> Self {
        self.or_edition(&self.edition.news_edition)
    }

    fn or_edition(self, id: &str) -> Self {
        Self {
            edition: self.manifest.edition(id).unwrap_or(self.edition),
            ..self
        }
    }

    pub fn module(&self) -> GameModule<'a> {
        GameModule { target: *self }
    }

    pub fn app_id(&self) -> String {
        strategies::build_app_id(self.manifest, &self.edition.id)
    }

    fn module_name(&self) -> &'a str {
        if self.edition.module.is_empty() {
            &self.manifest.module
        } else {
            &self.edition.module
        }
    }
}

pub struct TargetBuf {
    manifest: GachaManifest,
    edition: usize,
}

impl TargetBuf {
    pub fn new(manifest: GachaManifest, edition_id: &str) -> Result<Self> {
        let edition = manifest.edition_index(edition_id)?;
        Ok(Self { manifest, edition })
    }

    pub fn find(manifest_id: &str, edition_id: &str) -> Result<Self> {
        let manifest = manifest::find(manifest_id)
            .with_context(|| format!("unknown manifest: {manifest_id}"))?;
        Self::new(manifest, edition_id)
    }

    pub fn for_app_id(app_id: &str) -> Result<Self> {
        let (prefix, edition_id) = strategies::split_app_id(app_id)
            .with_context(|| format!("{app_id} is not a gacha app id"))?;
        let manifest = manifest::load_all()
            .into_iter()
            .find(|m| m.app_id_prefix == prefix)
            .with_context(|| format!("no manifest found for app_id: {app_id}"))?;
        Self::new(manifest, edition_id)
    }

    pub fn for_game(game: &LibraryGame) -> Result<Self> {
        Self::for_app_id(&game.source.app_id)
    }

    pub fn target(&self) -> Target<'_> {
        Target {
            manifest: &self.manifest,
            edition: &self.manifest.editions[self.edition],
        }
    }

    pub fn manifest(&self) -> &GachaManifest {
        &self.manifest
    }
}

pub struct GameModule<'a> {
    target: Target<'a>,
}

impl GameModule<'_> {
    pub async fn install_size(&self, packs: &[String]) -> Result<InstallSize> {
        let packs = packs.to_vec();
        self.ask(Question::InstallSize { packs }, None).await
    }

    pub async fn pack_sizes(&self) -> Result<HashMap<String, u64>> {
        self.ask(Question::PackSizes, None).await
    }

    pub async fn check_for_update(&self, root: &Path) -> Result<Option<UpdateCheck>> {
        let Target { manifest, edition } = self.target;
        let Some(installed) = state::read_installed_version(&manifest.game_slug, &edition.id)
        else {
            return Ok(None);
        };
        let question = Question::CheckForUpdate {
            installed: installed.clone(),
        };
        let update: Option<Update> = self.ask(question, Some(root)).await?;
        Ok(update.map(|update| UpdateCheck {
            from_version: installed,
            to_version: update.version,
            download_size: update.download_bytes,
            can_diff: update.can_diff,
            delta_supported: update.delta_supported,
            kind: if update.pre_download {
                UpdateKind::PreDownload
            } else {
                UpdateKind::Required
            },
        }))
    }

    pub async fn launch_params(&self, root: &Path, game_dir: String) -> Result<Effect> {
        self.ask(Question::LaunchParams { game_dir }, Some(root))
            .await
    }

    pub async fn background(&self, language: String) -> Result<Option<Background>> {
        self.ask(Question::Background { language }, None).await
    }

    pub async fn news(&self, language: String) -> Result<News> {
        self.ask(Question::News { language }, None).await
    }

    pub async fn pulls_history(
        &self,
        root: &Path,
        user_folder: Option<PathBuf>,
        saved: SavedPulls,
    ) -> Result<Option<PullsHistory>> {
        let mut caller = self.caller(Some(root), Some(Handle::current()))?;
        caller.host = caller.host.with_user_folder(user_folder);
        caller.ask_blocking(Question::PullsHistory { saved }).await
    }

    pub async fn plan(&self, job: &Job, root: &Path, round: u32) -> Result<Option<Plan>> {
        let question = Question::Plan {
            job: job.clone(),
            round,
        };
        self.ask(question, Some(root)).await
    }

    pub fn worker(&self) -> Result<Arc<dyn Worker>> {
        Ok(Arc::new(self.caller(None, Handle::try_current().ok())?))
    }

    pub fn pack_set(&self) -> Result<Option<PackSet>> {
        self.ask_here(Question::Packs, None)
    }

    pub fn pack_files(&self, root: &Path) -> Result<Vec<PackFiles>> {
        self.ask_here(Question::PackFiles, Some(root))
    }

    pub fn installed_version(&self, root: &Path) -> Result<Option<String>> {
        self.ask_here(Question::InstalledVersion, Some(root))
    }

    pub fn owns_install(&self, root: &Path) -> Result<bool> {
        self.ask_here(Question::OwnsInstall, Some(root))
    }

    pub fn abilities(&self) -> Result<Abilities> {
        self.ask_here(Question::Abilities, None)
    }

    fn caller(&self, root: Option<&Path>, runtime: Option<Handle>) -> Result<Caller> {
        let Target { manifest, edition } = self.target;
        let name = self.target.module_name();
        if name.is_empty() {
            bail!("{} names no module", manifest.display_name);
        }
        Ok(Caller {
            game: Game {
                slug: manifest.game_slug.clone(),
                edition: edition.id.clone(),
                data_folder: edition.data_folder.clone(),
                exe: edition.exe_name.clone(),
                config: manifest.strategy_config(edition)?,
            },
            module: wasm::load(name).with_context(|| format!("module {name}"))?,
            host: ModuleHost::new(name, root, runtime),
        })
    }

    async fn ask<T: DeserializeOwned + Send + 'static>(
        &self,
        question: Question,
        root: Option<&Path>,
    ) -> Result<T> {
        self.caller(root, Some(Handle::current()))?
            .ask_blocking(question)
            .await
    }

    fn ask_here<T: DeserializeOwned>(&self, question: Question, root: Option<&Path>) -> Result<T> {
        self.caller(root, None)?.ask(question)
    }
}

struct Caller {
    game: Game,
    module: Arc<Module>,
    host: ModuleHost,
}

impl Caller {
    fn call(&self, question: Question) -> Call {
        Call {
            game: self.game.clone(),
            question,
        }
    }

    fn ask<T: DeserializeOwned>(&self, question: Question) -> Result<T> {
        self.module
            .ask(Arc::new(self.host.clone()), &self.call(question))
            .with_context(|| format!("module {}", self.host.name()))
    }

    async fn ask_blocking<T: DeserializeOwned + Send + 'static>(
        self,
        question: Question,
    ) -> Result<T> {
        task::spawn_blocking(move || self.ask(question)).await?
    }
}

impl Worker for Caller {
    fn unpack(&self, chunk: &str, packed: Vec<u8>) -> Result<Vec<u8>> {
        let call = self.call(Question::Unpack {
            chunk: chunk.to_string(),
        });
        self.module
            .unpack(Arc::new(self.host.clone()), &call, &packed)
    }

    fn build(&self, id: &str, files: Files, workshop: Workshop) -> Result<()> {
        let call = self.call(Question::Build {
            id: id.to_string(),
            files,
        });
        self.module
            .build(Arc::new(self.host.clone()), &call, workshop)
    }
}

#[derive(Debug, Clone)]
pub struct UpdateCheck {
    pub from_version: String,
    pub to_version: String,
    pub download_size: u64,
    pub can_diff: bool,
    pub delta_supported: bool,
    pub kind: UpdateKind,
}
