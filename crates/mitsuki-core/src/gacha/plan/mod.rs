mod archive;
mod build;
mod install;
mod journal;
mod patch;
pub mod scratch;

use std::collections::HashSet;
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{Result, bail};
use async_trait::async_trait;
use mitsuki_module::files::Files;
pub use mitsuki_module::plan::{Job, Plan};
use mitsuki_module_host::Workshop;

use crate::downloads::throttle;
use crate::downloads::{
    ControlSignal, DownloadEntry, DownloadKind, DownloadSource, DownloadStatus, check_control,
    report_progress, set_status,
};
use crate::fs_util::{create_parent, move_dir_all, move_file, remove_all, sanitize_rel};
use crate::gacha::module::{Target, TargetBuf};
use crate::gacha::state;
use crate::gacha::strategies::{self, normalize_version};
use install::Existing;
use mitsuki_module::plan::{File, Move, TextFile, Unpack};
use patch::{CancelFn, ProgressFn, Stage};
use scratch::Scratch;

pub trait Worker: Send + Sync {
    fn unpack(&self, chunk: &str, packed: Vec<u8>) -> Result<Vec<u8>>;

    fn build(&self, id: &str, files: Files, workshop: Workshop) -> Result<()>;
}

pub const SOURCE: &str = "module";

const MAX_ROUNDS: u32 = 8;

pub struct PlanSource;

#[async_trait]
impl DownloadSource for PlanSource {
    fn cleanup_state(&self, entry: &DownloadEntry) {
        Scratch::of(entry).cleanup();
        if let DownloadKind::AddPack { pack } = &entry.kind {
            discard_partial_pack(entry, pack);
        }
    }

    fn reset_for_retry(&self, entry: &DownloadEntry) {
        match entry.kind {
            DownloadKind::Update { .. } | DownloadKind::PreDownload { .. } => {
                Scratch::of(entry).cleanup_temp()
            }
            _ => self.cleanup_state(entry),
        }
    }

    async fn install(&self, entry: &DownloadEntry) -> Result<()> {
        let owned = TargetBuf::for_app_id(&entry.app_id)?;
        let target = owned.target();
        let manifest = target.manifest;
        let packs = wanted_packs(target, entry);
        let job = match entry.kind {
            DownloadKind::Repair => Job::Repair { packs },
            DownloadKind::ImportExisting => Job::Import { packs },
            _ => Job::Install { packs },
        };
        fs_err::create_dir_all(&entry.install_path)?;
        let Some(version) = run_job(target, entry, &job, |_| Ok(())).await? else {
            bail!("nothing to download for {}", manifest.display_name);
        };
        if interrupted(&entry.id) {
            return Ok(());
        }
        finish(target, entry, &version);
        tracing::info!(
            "installed {} v{version}",
            manifest.display_name_for(target.edition)
        );
        Ok(())
    }

    async fn update(&self, entry: &DownloadEntry) -> Result<()> {
        let DownloadKind::Update { from_version } = &entry.kind else {
            bail!("update() called on a non-update entry");
        };
        let owned = TargetBuf::for_app_id(&entry.app_id)?;
        let target = owned.target();
        let manifest = target.manifest;
        let job = update_job(target, entry, from_version, false);
        let Some(version) = run_job(target, entry, &job, |_| Ok(())).await? else {
            tracing::warn!(
                "no diff path from {from_version} for {}, falling back to full reinstall",
                manifest.display_name
            );
            return self.install(entry).await;
        };
        if !interrupted(&entry.id) {
            finish(target, entry, &version);
        }
        Ok(())
    }

    async fn pre_download(&self, entry: &DownloadEntry) -> Result<()> {
        let DownloadKind::PreDownload { from_version, .. } = &entry.kind else {
            bail!("pre_download() called on a non-pre-download entry");
        };
        let owned = TargetBuf::for_app_id(&entry.app_id)?;
        let target = owned.target();
        let manifest = target.manifest;
        let job = update_job(target, entry, from_version, true);
        let Some(plan) = ask(target, entry, &job, 0).await? else {
            bail!(
                "no pre-download patch from {from_version} for {}",
                manifest.display_name
            );
        };
        let scratch = Scratch::of(entry);

        run_patches(entry, &plan, PatchMode::DownloadOnly).await?;
        if !interrupted(&entry.id) && !plan.archives.is_empty() {
            archive_stage(target, entry, &plan, scratch.update_dir())?
                .fetch(&plan.archives)
                .await?;
        }
        if !interrupted(&entry.id) && !plan.files.is_empty() {
            let callbacks = callbacks(&entry.id);
            install::apply_install(
                plan.files.clone(),
                plan.sources.clone(),
                scratch.staged_files(),
                Existing::TrustSize,
                worker(target, &plan)?,
                callbacks.on_progress,
                callbacks.is_cancelled,
            )
            .await?;
        }
        if !interrupted(&entry.id) && !plan.builds.is_empty() {
            let callbacks = callbacks(&entry.id);
            build::fetch(
                &plan.builds,
                plan.sources.clone(),
                &scratch.build_staging(),
                target.module().worker()?,
                callbacks.on_progress,
                callbacks.is_cancelled,
            )
            .await?;
        }
        if interrupted(&entry.id) {
            return Ok(());
        }
        let marker = scratch.update_dir().join(scratch::PREDOWNLOAD_MARKER);
        fs_err::write(marker, &plan.version)?;
        Ok(())
    }

    async fn add_pack(&self, entry: &DownloadEntry, pack: &str) -> Result<()> {
        let owned = TargetBuf::for_app_id(&entry.app_id)?;
        let target = owned.target();
        let manifest = target.manifest;
        let module = target.module();
        let known = module
            .pack_sets()?
            .iter()
            .any(|set| set.find(pack).is_some());
        if !known {
            bail!("unknown pack: {pack}");
        }
        let job = Job::AddPack {
            pack: pack.to_string(),
        };
        let installed = module.installed_version(&entry.install_path)?;
        let current = |plan: &Plan| match &installed {
            Some(installed) if normalize_version(installed) != normalize_version(&plan.version) => {
                bail!(
                    "update {} to {} before adding packs",
                    manifest.display_name,
                    plan.version
                )
            }
            _ => Ok(()),
        };
        if run_job(target, entry, &job, current).await?.is_none() {
            bail!("nothing to download for {}", manifest.display_name);
        }
        Ok(())
    }

    fn supports_repair(&self) -> bool {
        true
    }

    async fn repair(&self, entry: &DownloadEntry) -> Result<()> {
        self.install(entry).await
    }

    fn supports_import(&self) -> bool {
        true
    }

    async fn import_existing(&self, entry: &DownloadEntry) -> Result<()> {
        self.install(entry).await
    }
}

fn wanted_packs(target: Target, entry: &DownloadEntry) -> Vec<String> {
    let installed = strategies::installed_packs(target, &entry.install_path);
    let mut packs: Vec<_> = entry.packs.iter().cloned().chain(installed).collect();
    packs.sort_unstable();
    packs.dedup();
    packs
}

async fn ask(
    target: Target<'_>,
    entry: &DownloadEntry,
    job: &Job,
    round: u32,
) -> Result<Option<Plan>> {
    let plan = target
        .module()
        .plan(job, &entry.install_path, round)
        .await?;
    if let Some(plan) = &plan {
        check(plan)?;
    }
    Ok(plan)
}

fn update_job(target: Target, entry: &DownloadEntry, from: &str, pre_download: bool) -> Job {
    Job::Update {
        from: from.to_string(),
        packs: wanted_packs(target, entry),
        pre_download,
    }
}

async fn run_job(
    target: Target<'_>,
    entry: &DownloadEntry,
    job: &Job,
    first: impl FnOnce(&Plan) -> Result<()>,
) -> Result<Option<String>> {
    let mut first = Some(first);
    let mut version = None;
    for round in 0..MAX_ROUNDS {
        let Some(plan) = ask(target, entry, job, round).await? else {
            return Ok(version);
        };
        if let Some(first) = first.take() {
            first(&plan)?;
        }
        let again = plan.again;
        version = Some(plan.version.clone());
        apply(target, entry, plan).await?;
        if !again || interrupted(&entry.id) {
            return Ok(version);
        }
    }
    bail!(
        "{} still wanted more after {MAX_ROUNDS} rounds",
        target.manifest.display_name
    )
}

pub fn check(plan: &Plan) -> Result<()> {
    if let Some(source) = plan
        .sources
        .iter()
        .find(|s| !(s.local && is_rel_path(&s.url)) && !s.url.starts_with("https://"))
    {
        bail!("plan downloads from {}, only https is allowed", source.url);
    }
    let built = plan
        .builds
        .iter()
        .flat_map(|b| b.fetch.iter().chain(&b.makes));
    let parts = plan.archives.iter().flat_map(|a| &a.parts);
    let sources = plan
        .files
        .iter()
        .chain(built)
        .chain(parts)
        .map(|f| f.source)
        .chain(plan.patches.iter().map(|p| p.source));
    if sources.max().is_some_and(|max| max >= plan.sources.len()) {
        bail!("plan points at a source it doesn't list");
    }
    let names = plan.patches.iter().flat_map(|set| {
        let files = set.files.iter().map(|f| f.hash.hex());
        files.chain([set.name.as_str()])
    });
    let names = names
        .chain(plan.builds.iter().map(|b| b.id.as_str()))
        .chain(plan.archives.iter().map(|a| a.id.as_str()));
    if let Some(name) = names.into_iter().find(|name| !is_file_name(name)) {
        bail!("plan uses {name:?} as a file name");
    }
    let paths = plan
        .patches
        .iter()
        .flat_map(|set| set.files.iter().map(|f| &f.patch));
    let paths = paths
        .chain(&plan.delete)
        .chain(plan.moves.iter().map(|m| &m.from))
        .chain(plan.writes.iter().map(|w| &w.path));
    if let Some(path) = paths.into_iter().find(|path| !is_rel_path(path)) {
        bail!("plan uses {path:?} as a path in the game folder");
    }
    let made = plan.builds.iter().flat_map(|b| &b.makes);
    let patched = plan
        .patches
        .iter()
        .flat_map(|set| &set.files)
        .map(|f| &f.path);
    let mut targets = plan
        .files
        .iter()
        .chain(made)
        .map(|f| &f.path)
        .chain(patched)
        .chain(plan.writes.iter().map(|w| &w.path));
    let mut written = HashSet::new();
    if let Some(path) = targets.find(|path| !written.insert(sanitize_rel(path))) {
        bail!("plan writes {path} twice");
    }
    Ok(())
}

fn is_rel_path(path: &str) -> bool {
    !path.is_empty() && sanitize_rel(path).to_str() == Some(path.trim_end_matches('/'))
}

fn is_file_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

async fn install_files(target: Target<'_>, entry: &DownloadEntry, plan: Plan) -> Result<()> {
    if !plan.files.is_empty() {
        let existing = if plan.verify {
            set_status(&entry.id, DownloadStatus::Verifying);
            Existing::Verify
        } else {
            set_status(&entry.id, DownloadStatus::Downloading);
            Existing::TrustSize
        };
        let worker = worker(target, &plan)?;
        let callbacks = callbacks(&entry.id);
        install::apply_install(
            plan.files,
            plan.sources,
            entry.install_path.clone(),
            existing,
            worker,
            callbacks.on_progress,
            callbacks.is_cancelled,
        )
        .await?;
        if !interrupted(&entry.id) {
            let total = callbacks.total_bytes.load(Ordering::SeqCst);
            report_progress(&entry.id, 100.0, total, total, 0);
        }
    }
    Ok(())
}

async fn apply(target: Target<'_>, entry: &DownloadEntry, mut plan: Plan) -> Result<()> {
    let scratch = Scratch::of(entry);
    if !plan.archives.is_empty() {
        let update = scratch.update_dir();
        let dir = if update.join(archive::PARTS).exists() {
            update
        } else {
            scratch.dir()
        };
        archive_stage(target, entry, &plan, dir)?
            .run(mem::take(&mut plan.archives), &entry.install_path)
            .await?;
    }
    if interrupted(&entry.id) {
        return Ok(());
    }
    run_patches(entry, &plan, PatchMode::Apply).await?;
    if interrupted(&entry.id) {
        return Ok(());
    }
    if !plan.builds.is_empty() {
        let failed = run_builds(target, entry, &mut plan).await?;
        plan.files.extend(failed);
    }
    if interrupted(&entry.id) {
        return Ok(());
    }
    let settle = Settle::take(&mut plan);
    promote(&scratch.staged_files(), &entry.install_path, &plan.files)?;
    install_files(target, entry, plan).await?;
    if interrupted(&entry.id) {
        return Ok(());
    }
    settle.run(&entry.install_path)
}

struct Settle {
    moves: Vec<Move>,
    delete: Vec<String>,
    writes: Vec<TextFile>,
}

impl Settle {
    fn take(plan: &mut Plan) -> Self {
        Self {
            moves: mem::take(&mut plan.moves),
            delete: mem::take(&mut plan.delete),
            writes: mem::take(&mut plan.writes),
        }
    }

    fn run(self, root: &Path) -> Result<()> {
        for step in &self.moves {
            let from = root.join(sanitize_rel(&step.from));
            let to = root.join(sanitize_rel(&step.to));
            if from.is_dir() {
                move_dir_all(&from, &to)?;
                let _ = fs_err::remove_dir(&from);
            } else if from.exists() {
                move_file(&from, &to)?;
            }
        }
        for path in &self.delete {
            let _ = remove_all(&root.join(sanitize_rel(path)));
        }
        write_texts(root, &self.writes)
    }
}

pub(super) fn write_texts(root: &Path, texts: &[TextFile]) -> Result<()> {
    for TextFile { path, text } in texts {
        let path = root.join(sanitize_rel(path));
        create_parent(&path)?;
        fs_err::write(&path, text)?;
    }
    Ok(())
}

fn archive_stage(
    target: Target,
    entry: &DownloadEntry,
    plan: &Plan,
    scratch: PathBuf,
) -> Result<archive::Stage> {
    let callbacks = callbacks(&entry.id);
    Ok(archive::Stage {
        entry_id: entry.id.clone(),
        sources: plan.sources.clone(),
        scratch,
        worker: worker(target, plan)?,
        unpack_early: matches!(entry.kind, DownloadKind::Install),
        on_progress: callbacks.on_progress,
        is_cancelled: callbacks.is_cancelled,
    })
}

fn interrupted(id: &str) -> bool {
    check_control(id) != ControlSignal::None
}

fn finish(target: Target, entry: &DownloadEntry, version: &str) {
    state::write_installed_version(&target.manifest.id, &target.edition.id, version);
    Scratch::of(entry).cleanup();
}

fn promote(staged: &Path, root: &Path, files: &[File]) -> Result<()> {
    for file in files {
        let rel = sanitize_rel(&file.path);
        let from = staged.join(&rel);
        if install::finished(&from, file.size) {
            move_file(&from, &root.join(&rel))?;
        }
    }
    Ok(())
}

async fn run_builds(
    target: Target<'_>,
    entry: &DownloadEntry,
    plan: &mut Plan,
) -> Result<Vec<File>> {
    let callbacks = callbacks(&entry.id);
    build::run(
        mem::take(&mut plan.builds),
        plan.sources.clone(),
        &entry.install_path,
        &Scratch::of(entry).build_staging(),
        target.module().worker()?,
        callbacks.on_progress,
        callbacks.is_cancelled,
    )
    .await
}

fn worker(target: Target, plan: &Plan) -> Result<Option<Arc<dyn Worker>>> {
    plan.sources
        .iter()
        .any(|s| s.unpack == Unpack::Module)
        .then(|| target.module().worker())
        .transpose()
}

#[derive(Clone, Copy)]
enum PatchMode {
    Apply,
    DownloadOnly,
}

async fn run_patches(entry: &DownloadEntry, plan: &Plan, mode: PatchMode) -> Result<()> {
    if plan.patches.is_empty() {
        return Ok(());
    }
    let temp_root = Scratch::of(entry).update_dir();
    fs_err::create_dir_all(&temp_root)?;
    let callbacks = callbacks(&entry.id);
    for set in &plan.patches {
        let source = &plan.sources[set.source];
        match mode {
            PatchMode::Apply => {
                patch::apply_update(
                    set,
                    source,
                    entry.install_path.clone(),
                    temp_root.clone(),
                    callbacks.on_progress.clone(),
                    callbacks.is_cancelled.clone(),
                )
                .await?;
            }
            PatchMode::DownloadOnly => {
                patch::download_update(
                    set,
                    source,
                    &entry.install_path,
                    &temp_root,
                    &callbacks.on_progress,
                    &callbacks.is_cancelled,
                )
                .await?;
            }
        }
        if interrupted(&entry.id) {
            return Ok(());
        }
    }
    Ok(())
}

fn discard_partial_pack(entry: &DownloadEntry, pack: &str) {
    let root: &Path = &entry.install_path;
    let removed = TargetBuf::for_app_id(&entry.app_id)
        .and_then(|owned| strategies::delete_pack(owned.target(), pack, root));
    if let Err(e) = removed {
        tracing::warn!("discarding the partial {pack} pack: {e:#}");
    }
}

struct Callbacks {
    on_progress: ProgressFn,
    is_cancelled: CancelFn,
    total_bytes: Arc<AtomicU64>,
}

fn callbacks(id: &str) -> Callbacks {
    let total_bytes = Arc::new(AtomicU64::new(0));
    let total_bytes_cb = total_bytes.clone();
    let last_stage = Mutex::new(None::<Stage>);
    let id_cb = id.to_string();

    let on_progress: ProgressFn = Arc::new(move |rep| {
        let previous = last_stage.lock().unwrap().replace(rep.stage);
        if previous != Some(rep.stage) {
            match rep.stage {
                Stage::Verifying => set_status(&id_cb, DownloadStatus::Verifying),
                Stage::Downloading => set_status(&id_cb, DownloadStatus::Downloading),
                Stage::Patching | Stage::Deleting => set_status(&id_cb, DownloadStatus::Patching),
            }
        }

        let (done, total) = if rep.bytes_total > 0 {
            (rep.bytes_done, rep.bytes_total)
        } else {
            (rep.current, rep.total.max(1))
        };
        total_bytes_cb.store(total, Ordering::SeqCst);
        let pct = done as f64 / total as f64 * 100.0;
        report_progress(&id_cb, pct, done, total, throttle::global().speed_bps());
    });

    let id_cancel = id.to_string();
    let is_cancelled: CancelFn = Arc::new(move || interrupted(&id_cancel));

    Callbacks {
        on_progress,
        is_cancelled,
        total_bytes,
    }
}
