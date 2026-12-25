use anyhow::{Result, anyhow, bail};
use serde::Serialize;
use std::path::{Path, PathBuf};

use super::art;
use super::manifest::{GachaManifest, LaunchEffect};
use super::module::{Abilities, Pack, PackFiles, PackKind, PackSet, Target, TargetBuf};
use super::plan::{self, scratch::Scratch};
use crate::background;
use crate::downloads::{self, DownloadKind, DownloadRequest};
use crate::fs_util;
use crate::fs_util::sanitize_rel;
use crate::library::{Game, LaunchConfig};
use crate::process::UpdateKind;
use crate::{launch, prefixes, updates};

pub use omikuji_module::normalize_version;

#[derive(Debug, Clone, Serialize)]
pub struct PackInfo {
    #[serde(flatten)]
    pub pack: Pack,
    pub installed: bool,
    pub downloading: bool,
    pub disk_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PackGroup<P> {
    pub kind: PackKind,
    pub single: bool,
    pub exclusive: bool,
    pub defaults: Vec<String>,
    pub packs: Vec<P>,
}

impl<P> PackGroup<P> {
    fn new(set: PackSet, listed: impl FnMut(Pack) -> P) -> Self {
        Self {
            kind: set.kind,
            single: set.kind.is_single(),
            exclusive: set.exclusive,
            defaults: set.defaults,
            packs: set.packs.into_iter().map(listed).collect(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ExistingInstallInfo {
    pub scratch_bytes: u64,
    pub segments: u32,
    pub has_install: bool,
    pub installed_version: Option<String>,
    pub installed_packs: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct GachaUpdateInfo {
    pub manifest_id: String,
    pub edition_id: String,
    pub from_version: String,
    pub to_version: String,
    pub download_size: u64,
    pub can_diff: bool,
    pub delta_supported: bool,
    pub kind: UpdateKind,
}

impl GachaUpdateInfo {
    pub fn is_muted_for(&self, game: &Game) -> bool {
        self.kind == UpdateKind::PreDownload
            && (game.source.predownload_dismissed == self.to_version
                || downloads::manager().has_active_for_game(&game.metadata.id))
    }
}

fn quiet<T>(what: &str, target: Target, answer: Result<T>) -> Option<T> {
    answer
        .inspect_err(|e| tracing::warn!("{what} of {}: {e:#}", target.app_id()))
        .ok()
}

pub fn pack_sets(target: Target) -> Vec<PackSet> {
    quiet("packs", target, target.module().pack_sets()).unwrap_or_default()
}

fn pack_files(target: Target, root: &Path) -> Vec<PackFiles> {
    quiet("pack files", target, target.module().pack_files(root)).unwrap_or_default()
}

pub fn abilities(target: Target) -> Abilities {
    quiet("abilities", target, target.module().abilities()).unwrap_or_default()
}

pub fn installed_packs(target: Target, root: &Path) -> Vec<String> {
    pack_files(target, root)
        .into_iter()
        .filter(|pack| pack.installed)
        .map(|pack| pack.id)
        .collect()
}

pub fn delete_pack(target: Target, pack: &str, root: &Path) -> Result<()> {
    let files = target.module().pack_files(root)?;
    let Some(files) = files.into_iter().find(|files| files.id == pack) else {
        bail!("unknown pack: {pack}");
    };
    for path in &files.paths {
        fs_util::remove_all(&root.join(sanitize_rel(path)))?;
    }
    Ok(())
}

fn disk_bytes(root: &Path, paths: &[String]) -> u64 {
    let paths: Vec<PathBuf> = paths.iter().map(|path| sanitize_rel(path)).collect();
    paths
        .iter()
        .filter(|path| {
            !paths
                .iter()
                .any(|outer| outer != *path && path.starts_with(outer))
        })
        .map(|path| {
            let path = root.join(path);
            match fs_err::metadata(&path) {
                Ok(meta) if meta.is_file() => meta.len(),
                _ => fs_util::dir_size(&path),
            }
        })
        .sum()
}

pub fn build_app_id(manifest: &GachaManifest, edition_id: &str) -> String {
    format!("{}:{}", manifest.app_id_prefix, edition_id)
}

pub fn split_app_id(app_id: &str) -> Option<(&str, &str)> {
    let mut parts = app_id.split(':');
    parts.next().zip(parts.next())
}

pub fn install_root_for(app_id: &str, exe: &Path) -> Option<PathBuf> {
    let owned = TargetBuf::for_app_id(app_id).ok()?;
    let rel = Path::new(&owned.target().edition.exe);
    if rel.as_os_str().is_empty() || !exe.ends_with(rel) {
        return None;
    }
    exe.ancestors()
        .nth(rel.components().count())
        .map(Path::to_path_buf)
}

pub fn build_install_request(
    target: Target,
    packs: Vec<String>,
    install_path: PathBuf,
    prefix_path: Option<PathBuf>,
    runner_version: String,
    temp_dir: Option<PathBuf>,
) -> DownloadRequest {
    let banner_url = resolve_poster(target.manifest);
    DownloadRequest {
        source: plan::SOURCE.to_string(),
        app_id: target.app_id(),
        game_id: String::new(),
        display_name: target.manifest.display_name_for(target.edition),
        banner_url: (!banner_url.is_empty()).then_some(banner_url),
        install_path,
        prefix_path,
        runner_version,
        temp_dir,
        kind: DownloadKind::Install,
        destructive_cleanup: true,
        start_paused: false,
        dlcs: Vec::new(),
        options: Vec::new(),
        packs,
        merge_with: String::new(),
    }
}

pub fn detect_edition(manifest: &GachaManifest, install_path: &Path) -> Option<String> {
    manifest
        .editions
        .iter()
        .filter_map(|edition| Target::new(manifest, &edition.id).ok())
        .find(|target| {
            quiet(
                "edition check",
                *target,
                target.module().owns_install(install_path),
            )
            .unwrap_or(false)
        })
        .map(|target| target.edition.id.clone())
}

pub async fn check_game_for_update(game: &Game) -> Option<GachaUpdateInfo> {
    let owned = TargetBuf::for_game(game).ok()?;
    let target = owned.target();
    let root = game_install_root(game);
    let check = target
        .module()
        .check_for_update(&root)
        .await
        .inspect_err(|e| tracing::warn!("update check for {}: {e:#}", target.app_id()))
        .ok()??;
    let mut info = GachaUpdateInfo {
        manifest_id: target.manifest.id.clone(),
        edition_id: target.edition.id.clone(),
        from_version: check.from_version,
        to_version: check.to_version,
        download_size: check.download_size,
        can_diff: check.can_diff,
        delta_supported: check.delta_supported,
        kind: check.kind,
    };
    let staged = Scratch::new(&target.app_id(), &root, None).predownloaded_version();
    if staged.as_deref() == Some(info.to_version.as_str()) {
        match info.kind {
            UpdateKind::PreDownload => return None,
            UpdateKind::Required => info.kind = UpdateKind::PreDownloaded,
            UpdateKind::PreDownloaded => {}
        }
    }
    Some(info)
}

pub fn launch_params(game: &Game) -> LaunchEffect {
    let root = game_install_root(game);
    let game_dir = prefixes::host_path_in_prefix(&launch::resolve_prefix(game), &root);
    at_launch(game, "launch params", move |owned| async move {
        owned.target().module().launch_params(&root, game_dir).await
    })
    .map(Into::into)
    .unwrap_or_default()
}

pub fn refresh_companion(game: &Game) {
    if game.launch.companion.is_empty() {
        return;
    }
    let exe = PathBuf::from(&game.launch.companion);
    at_launch(game, "companion refresh", move |owned| async move {
        match owned.target().edition.companion_at(&exe) {
            Some(companion) => companion.ensure().await.map(drop),
            None => Ok(()),
        }
    });
}

fn at_launch<F, Fut, T>(game: &Game, what: &str, ask: F) -> Option<T>
where
    F: FnOnce(TargetBuf) -> Fut + Send + 'static,
    Fut: Future<Output = Result<T>>,
    T: Send + 'static,
{
    let asked = TargetBuf::for_game(game).and_then(|owned| {
        background::block_on(move || ask(owned))
            .map_err(|e| anyhow!(e))
            .and_then(|answer| answer)
    });
    asked
        .inspect_err(|e| tracing::warn!("{what} for {}: {e:#}", game.metadata.name))
        .ok()
}

pub fn game_install_root(game: &Game) -> PathBuf {
    let exe = &game.metadata.exe;
    install_root_for(&game.source.app_id, exe)
        .or_else(|| exe.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| exe.clone())
}

pub fn packs(game: &Game) -> Vec<PackGroup<PackInfo>> {
    let Ok(owned) = TargetBuf::for_game(game) else {
        return Vec::new();
    };
    let target = owned.target();
    let root = game_install_root(game);
    let in_queue = downloads::manager().packs_in_queue(&game.metadata.id);
    let files = pack_files(target, &root);
    let inspect = |pack: Pack| {
        let downloading = in_queue.contains(&pack.id);
        let installed = files
            .iter()
            .find(|files| files.id == pack.id && files.installed && !downloading);
        PackInfo {
            installed: installed.is_some(),
            downloading,
            disk_bytes: installed.map_or(0, |files| disk_bytes(&root, &files.paths)),
            pack,
        }
    };
    pack_sets(target)
        .into_iter()
        .map(|set| PackGroup::new(set, inspect))
        .collect()
}

// cancelling a pack job deletes that pack's files so it must never be queued over one that's already there
pub fn queue_pack(game: &Game, pack: &str) -> Result<String> {
    let groups = packs(game);
    let (group, info) = groups
        .iter()
        .find_map(|group| Some((group, group.packs.iter().find(|p| p.pack.id == pack)?)))
        .ok_or_else(|| anyhow!("unknown pack: {pack}"))?;
    if group.exclusive
        && let Some(other) = group.packs.iter().find(|p| p.downloading)
    {
        bail!("{} is already downloading", other.pack.label);
    }
    if info.installed {
        bail!("{} is already installed", info.pack.label);
    }
    let kind = DownloadKind::AddPack {
        pack: pack.to_string(),
    };
    let req = updates::download_request(game, kind)
        .ok_or_else(|| anyhow!("{} can't download packs", game.metadata.name))?;
    Ok(downloads::manager().enqueue(DownloadRequest {
        display_name: format!("{} · {}", req.display_name, info.pack.label),
        ..req
    }))
}

pub fn remove_pack(game: &Game, pack: &str) -> Result<()> {
    if downloads::manager().has_active_for_game(&game.metadata.id) {
        bail!(
            "wait for {}'s downloads to finish first",
            game.metadata.name
        );
    }
    let owned = TargetBuf::for_game(game)?;
    let target = owned.target();
    let sets = pack_sets(target);
    let Some((set, found)) = sets.iter().find_map(|set| Some((set, set.find(pack)?))) else {
        bail!("unknown pack: {pack}");
    };
    if set.exclusive {
        bail!("{} can only be replaced by another pack", found.label);
    }
    if LaunchEffect::from(found.effect.clone()).is_applied(&game.launch) {
        bail!(
            "{} is {}'s active pack, switch to another one first",
            found.label,
            game.metadata.name
        );
    }
    delete_pack(target, pack, &game_install_root(game))
}

pub fn read_install_version(target: Target, install_path: &Path) -> Option<String> {
    quiet(
        "installed version",
        target,
        target.module().installed_version(install_path),
    )
    .flatten()
}

pub fn inspect_existing(
    target: Target,
    install_path: &Path,
    temp_dir: Option<&Path>,
) -> ExistingInstallInfo {
    let partial = Scratch::new(&target.app_id(), install_path, temp_dir).inspect();
    let mut info = ExistingInstallInfo {
        scratch_bytes: partial.bytes,
        segments: partial.segments,
        has_install: install_path.join(&target.edition.exe).exists(),
        ..Default::default()
    };
    if info.has_install {
        info.installed_version = read_install_version(target, install_path);
        info.installed_packs = installed_packs(target, install_path);
    }
    info
}

pub fn pack_picker(target: Target) -> Vec<PackGroup<Pack>> {
    pack_sets(target)
        .into_iter()
        .filter(|set| !set.packs.is_empty())
        .map(|set| PackGroup::new(set, |pack| pack))
        .collect()
}

pub fn apply_pack_effects(
    target: Target,
    picked: &[String],
    launch: &mut LaunchConfig,
) -> Result<()> {
    let sets = target.module().pack_sets()?;
    if let Some(id) = picked
        .iter()
        .find(|id| sets.iter().all(|set| set.find(id).is_none()))
    {
        bail!("unknown pack: {id}");
    }
    for set in &sets {
        let mut chosen: Vec<_> = picked.iter().filter_map(|id| set.find(id)).collect();
        if chosen.is_empty() {
            chosen.extend(set.defaults.iter().filter_map(|id| set.find(id)));
        }
        for pack in chosen {
            LaunchEffect::from(pack.effect.clone()).apply(launch);
        }
    }
    Ok(())
}

pub fn resolve_poster(manifest: &GachaManifest) -> String {
    art::cached_art(manifest, art::POSTER)
        .unwrap_or_else(|| art::resolve_art(manifest, art::POSTER))
}
