pub mod io_stats;
pub mod limits;
pub(crate) mod proc_tree;
pub mod proxy;
pub mod rate;
pub mod session;
pub mod source;
pub mod throttle;

use crate::fs_util::write_atomic;
use crate::gacha::module::TargetBuf;
use crate::gacha::plan::{self, PlanSource};
use crate::i18n::{Phrase, Text};
use crate::library::generate_id;
use crate::notifications;
use crate::store::epic::source::LegendarySource;
use crate::store::gog::source::GogdlSource;
use crate::store::nile::source::NileSource;
use crate::template_vars::TemplateVars;
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::sync::Notify;

pub use source::DownloadSource;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DownloadStatus {
    Queued,
    Starting,
    Verifying,
    Downloading,
    Extracting,
    Patching,
    Paused,
    Completed,
    Failed(String),
    Cancelled,
}

impl DownloadStatus {
    pub fn is_running(&self) -> bool {
        matches!(
            self,
            Self::Starting
                | Self::Verifying
                | Self::Downloading
                | Self::Extracting
                | Self::Patching
        )
    }

    pub fn is_active(&self) -> bool {
        matches!(
            self,
            Self::Queued
                | Self::Starting
                | Self::Verifying
                | Self::Downloading
                | Self::Extracting
                | Self::Patching
                | Self::Paused
        )
    }

    pub fn is_finished(&self) -> bool {
        matches!(self, Self::Completed | Self::Cancelled)
    }

    // failure detail is dropped here on purpose; callers that need it read
    // the full status variant
    pub fn short(&self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Starting => "Starting",
            Self::Verifying => "Verifying",
            Self::Downloading => "Downloading",
            Self::Extracting => "Extracting",
            Self::Patching => "Patching",
            Self::Paused => "Paused",
            Self::Completed => "Completed",
            Self::Failed(_) => "Failed",
            Self::Cancelled => "Cancelled",
        }
    }
}

// install and update have very different plumbing (full archive vs delta patch), so we keep them distinct rather than using a flag
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub enum DownloadKind {
    #[default]
    Install,
    Update {
        from_version: String,
    },
    PreDownload {
        from_version: String,
        to_version: String,
    },
    Repair,
    ImportExisting,
    AddPack {
        pack: String,
    },
}

impl DownloadKind {
    pub fn writes_install(&self) -> bool {
        !matches!(self, Self::PreDownload { .. })
    }

    pub fn creates_install(&self) -> bool {
        matches!(self, Self::Install | Self::ImportExisting)
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Install => "install",
            Self::Update { .. } => "update",
            Self::PreDownload { .. } => "pre-download",
            Self::Repair => "repair",
            Self::ImportExisting => "import",
            Self::AddPack { .. } => "add pack",
        }
    }

    fn can_adopt(&self, incoming: &Self) -> bool {
        match (self, incoming) {
            (Self::AddPack { pack: a }, Self::AddPack { pack: b }) => a == b,
            (Self::AddPack { .. }, _) | (_, Self::AddPack { .. }) => false,
            _ => true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DownloadRequest {
    pub source: String,
    pub app_id: String,
    pub game_id: String,
    pub display_name: String,
    pub banner_url: Option<String>,
    pub install_path: PathBuf,
    pub prefix_path: Option<PathBuf>,
    pub runner_version: String,
    pub temp_dir: Option<PathBuf>,
    pub kind: DownloadKind,
    pub destructive_cleanup: bool,
    pub start_paused: bool,
    pub dlcs: Vec<String>,
    pub options: Vec<String>,
    pub packs: Vec<String>,
    pub merge_with: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadEntry {
    pub id: String,
    pub source: String,
    pub app_id: String,
    #[serde(default)]
    pub game_id: String,
    pub display_name: String,
    pub banner_url: Option<String>,
    pub install_path: PathBuf,
    pub prefix_path: Option<PathBuf>,
    pub runner_version: String,
    #[serde(default)]
    pub temp_dir: Option<PathBuf>,
    #[serde(default)]
    pub kind: DownloadKind,
    #[serde(default = "default_destructive_cleanup")]
    pub destructive_cleanup: bool,
    #[serde(default)]
    pub dlcs: Vec<String>,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub packs: Vec<String>,
    #[serde(default)]
    pub merge_with: String,
    pub status: DownloadStatus,
    pub progress: f64,
    pub bytes_downloaded: u64,
    pub bytes_total: u64,
    pub speed_bps: u64,
    #[serde(default)]
    pub last_started_ms: u64,
}

fn default_destructive_cleanup() -> bool {
    true
}

#[derive(Debug, Clone)]
pub enum DownloadEvent {
    Added(String),
    StatusChanged(String, DownloadStatus),
    Progress {
        id: String,
        progress: f64,
        bytes_downloaded: u64,
        bytes_total: u64,
        speed_bps: u64,
    },
    Completed(Box<DownloadEntry>),
    Failed(String, String),
    Removed(String),
    Reordered {
        id: String,
        target: String,
    },
    Renamed(String, String),
    Replaced(Box<DownloadEntry>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlSignal {
    None,
    Pause,
    Cancel,
}

struct Inner {
    entries: Vec<DownloadEntry>,
    events: VecDeque<DownloadEvent>,
    control: HashMap<String, ControlSignal>,
    sources: HashMap<String, Arc<dyn DownloadSource>>,
    worker_started: bool,
    sampler_running: bool,
}

impl Inner {
    fn entry(&self, id: &str) -> Option<&DownloadEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    fn entry_mut(&mut self, id: &str) -> Option<&mut DownloadEntry> {
        self.entries.iter_mut().find(|e| e.id == id)
    }

    fn transition(&mut self, id: &str, status: DownloadStatus) {
        if let Some(e) = self.entry_mut(id) {
            if status == DownloadStatus::Starting {
                e.last_started_ms = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis() as u64);
            }
            e.status = status.clone();
        }
        self.events
            .push_back(DownloadEvent::StatusChanged(id.to_string(), status));
        save_queue(&self.entries);
    }

    fn remove_entry(&mut self, id: &str) -> Option<DownloadEntry> {
        let idx = self.entries.iter().position(|e| e.id == id)?;
        let entry = self.entries.remove(idx);
        self.events
            .push_back(DownloadEvent::Removed(id.to_string()));
        save_queue(&self.entries);
        Some(entry)
    }
}

fn arm_threads(inner: &mut Inner) -> (bool, bool) {
    let worker = !inner.worker_started;
    inner.worker_started = true;
    let sampler = !inner.sampler_running;
    inner.sampler_running = true;
    (worker, sampler)
}

pub struct DownloadManager {
    inner: Mutex<Inner>,
    notify: Notify,
}

static MANAGER: LazyLock<DownloadManager> = LazyLock::new(|| {
    let mut sources: HashMap<String, Arc<dyn DownloadSource>> = HashMap::new();
    sources.insert("epic".to_string(), Arc::new(LegendarySource));
    sources.insert("gog".to_string(), Arc::new(GogdlSource));
    sources.insert("nile".to_string(), Arc::new(NileSource));
    sources.insert(plan::SOURCE.to_string(), Arc::new(PlanSource));

    let mut restored = load_queue();
    adopt_orphans(&mut restored, &sources);
    if !restored.is_empty() {
        tracing::info!("restored {} entries from previous session", restored.len());
    }

    DownloadManager {
        inner: Mutex::new(Inner {
            entries: restored,
            events: VecDeque::new(),
            control: HashMap::new(),
            sources,
            worker_started: false,
            sampler_running: false,
        }),
        notify: Notify::new(),
    }
});

static MULTI: LazyLock<MultiProgress> = LazyLock::new(MultiProgress::new);
static BARS: LazyLock<Mutex<HashMap<String, ProgressBar>>> = LazyLock::new(Default::default);

fn bar_style() -> ProgressStyle {
    ProgressStyle::with_template("\n{msg}\n  {prefix}  [{bar:30}]  {decimal_bytes}/{decimal_total_bytes}  {decimal_bytes_per_sec}\n")
        .unwrap()
        .progress_chars("▰▰▱")
}

fn bar_style_no_total() -> ProgressStyle {
    ProgressStyle::with_template(
        "\n{msg}\n  {prefix}  [{bar:30}]  {decimal_bytes}  {decimal_bytes_per_sec}\n",
    )
    .unwrap()
    .progress_chars("▰▰▱")
}

fn finished_style() -> ProgressStyle {
    ProgressStyle::with_template("\n{msg}\n").unwrap()
}

fn bold(s: &str) -> String {
    format!("\x1b[1m{}\x1b[0m", s)
}

fn get_or_create_bar(id: &str, display_name: &str, total: u64) -> ProgressBar {
    let mut bars = BARS.lock().unwrap();
    if let Some(bar) = bars.get(id) {
        if total > 0 && bar.length() != Some(total) {
            bar.set_length(total);
            bar.set_style(bar_style());
        }
        return bar.clone();
    }
    let bar = if total > 0 {
        MULTI.add(ProgressBar::new(total).with_style(bar_style()))
    } else {
        MULTI.add(ProgressBar::new(0).with_style(bar_style_no_total()))
    };
    bar.set_message(bold(display_name));
    bar.set_prefix("Downloading");
    bars.insert(id.to_string(), bar.clone());
    bar
}

fn finish_bar(id: &str, name: &str, status: &str) {
    let mut bars = BARS.lock().unwrap();
    if let Some(bar) = bars.remove(id) {
        bar.set_style(finished_style());
        bar.finish_with_message(format!("{} - {}", bold(name), status));
    }
}

pub fn manager() -> &'static DownloadManager {
    &MANAGER
}

pub fn reorder_positions(
    entries: &[DownloadEntry],
    id: &str,
    target: &str,
) -> Option<(usize, usize)> {
    let position = |id: &str| entries.iter().position(|e| e.id == id);
    let (from, to) = (position(id)?, position(target)?);
    (from != to).then_some((from, to))
}

impl DownloadManager {
    pub fn source_supports_import(&self, key: &str) -> bool {
        let inner = self.inner.lock().unwrap();
        inner.sources.get(key).is_some_and(|s| s.supports_import())
    }

    pub fn source_supports_repair(&self, key: &str) -> bool {
        let inner = self.inner.lock().unwrap();
        inner.sources.get(key).is_some_and(|s| s.supports_repair())
    }

    fn active_for(&self, req: &DownloadRequest) -> Option<String> {
        if req.app_id.is_empty() {
            return None;
        }
        let inner = self.inner.lock().unwrap();
        inner
            .entries
            .iter()
            .find(|e| {
                e.status.is_active()
                    && e.source == req.source
                    && e.app_id == req.app_id
                    && e.kind.can_adopt(&req.kind)
            })
            .map(|e| e.id.clone())
    }

    pub fn has_active_for_game(&self, game_id: &str) -> bool {
        let inner = self.inner.lock().unwrap();
        inner
            .entries
            .iter()
            .any(|e| e.status.is_active() && e.game_id == game_id)
    }

    pub fn packs_in_queue(&self, game_id: &str) -> Vec<String> {
        let inner = self.inner.lock().unwrap();
        inner
            .entries
            .iter()
            .filter(|e| e.status.is_active() && e.game_id == game_id)
            .filter_map(|e| match &e.kind {
                DownloadKind::AddPack { pack } => Some(pack.clone()),
                _ => None,
            })
            .collect()
    }

    fn promote_pre_download(&self, id: &str, req: &DownloadRequest) {
        let mut inner = self.inner.lock().unwrap();
        let Some(e) = inner.entry_mut(id) else {
            return;
        };
        if !matches!(e.kind, DownloadKind::PreDownload { .. })
            || matches!(req.kind, DownloadKind::PreDownload { .. })
            || e.status.is_running()
        {
            return;
        }
        e.kind = req.kind.clone();
        e.display_name = req.display_name.clone();
        let replaced = Box::new(e.clone());
        inner.events.push_back(DownloadEvent::Replaced(replaced));
        save_queue(&inner.entries);
    }

    pub fn enqueue(&self, req: DownloadRequest) -> String {
        if let Some(existing) = self.active_for(&req) {
            self.promote_pre_download(&existing, &req);
            self.resume(&existing);
            return existing;
        }

        let id = generate_id();
        let start_paused = req.start_paused;
        let initial_status = if start_paused {
            DownloadStatus::Paused
        } else {
            DownloadStatus::Queued
        };
        let vars = TemplateVars::global();
        let expand_path = |p: PathBuf| PathBuf::from(vars.expand(&p.to_string_lossy()));
        let entry = DownloadEntry {
            id: id.clone(),
            source: req.source,
            app_id: req.app_id,
            game_id: req.game_id,
            display_name: req.display_name,
            banner_url: req.banner_url,
            install_path: expand_path(req.install_path),
            prefix_path: req.prefix_path,
            runner_version: req.runner_version,
            temp_dir: req.temp_dir.map(expand_path),
            kind: req.kind,
            destructive_cleanup: req.destructive_cleanup,
            dlcs: req.dlcs,
            options: req.options,
            packs: req.packs,
            merge_with: req.merge_with,
            status: initial_status,
            progress: 0.0,
            bytes_downloaded: 0,
            bytes_total: 0,
            speed_bps: 0,
            last_started_ms: 0,
        };

        let need = {
            let mut inner = self.inner.lock().unwrap();
            inner.entries.push(entry);
            inner.events.push_back(DownloadEvent::Added(id.clone()));
            save_queue(&inner.entries);
            if start_paused {
                (false, false)
            } else {
                arm_threads(&mut inner)
            }
        };

        Self::spawn_threads(need);
        if !start_paused {
            self.notify.notify_one();
        }
        id
    }

    pub fn pause(&self, id: &str) {
        let mut inner = self.inner.lock().unwrap();
        let Some(status) = inner.entry(id).map(|e| e.status.clone()) else {
            return;
        };
        match status {
            DownloadStatus::Downloading | DownloadStatus::Starting | DownloadStatus::Patching => {
                inner.control.insert(id.to_string(), ControlSignal::Pause);
            }
            DownloadStatus::Queued => inner.transition(id, DownloadStatus::Paused),
            _ => {}
        }
    }

    pub fn resume(&self, id: &str) {
        let need = {
            let mut inner = self.inner.lock().unwrap();
            if !inner
                .entry(id)
                .is_some_and(|e| e.status == DownloadStatus::Paused)
            {
                return;
            }
            inner.transition(id, DownloadStatus::Queued);
            arm_threads(&mut inner)
        };
        Self::spawn_threads(need);
        self.notify.notify_one();
    }

    pub fn cancel(&self, id: &str) {
        let mut inner = self.inner.lock().unwrap();
        let Some(status) = inner.entry(id).map(|e| e.status.clone()) else {
            return;
        };
        if status.is_running() {
            inner.control.insert(id.to_string(), ControlSignal::Cancel);
            return;
        }
        let Some(entry) = inner.remove_entry(id) else {
            return;
        };
        drop(inner);
        if status == DownloadStatus::Paused {
            finish_bar(id, &entry.display_name, "cancelled");
            discard_partial(&entry);
        } else {
            finish_bar(id, &entry.display_name, "removed");
        }
    }

    pub fn reorder(&self, id: &str, target: &str) {
        let mut inner = self.inner.lock().unwrap();
        let Some((from, to)) = reorder_positions(&inner.entries, id, target) else {
            return;
        };
        let entry = inner.entries.remove(from);
        inner.entries.insert(to, entry);
        inner.events.push_back(DownloadEvent::Reordered {
            id: id.to_string(),
            target: target.to_string(),
        });
        save_queue(&inner.entries);
    }

    fn source_for(&self, entry: &DownloadEntry) -> Option<Arc<dyn DownloadSource>> {
        let inner = self.inner.lock().unwrap();
        inner.sources.get(&entry.source).cloned()
    }

    pub fn retry(&self, id: &str) {
        let Some(entry) = self.get(id) else { return };
        if !matches!(entry.status, DownloadStatus::Failed(_)) {
            return;
        }

        if let Some(source) = self.source_for(&entry) {
            source.reset_for_retry(&entry);
        }

        let need = {
            let mut inner = self.inner.lock().unwrap();
            if let Some(e) = inner.entry_mut(id) {
                e.progress = 0.0;
                e.bytes_downloaded = 0;
                e.speed_bps = 0;
                inner.transition(id, DownloadStatus::Queued);
            }
            arm_threads(&mut inner)
        };

        Self::spawn_threads(need);
        self.notify.notify_one();
    }

    pub fn dismiss(&self, id: &str) {
        self.dismiss_where(|e| e.id == id);
    }

    pub fn clear_completed(&self) {
        self.dismiss_where(|e| e.status.is_finished());
    }

    fn dismiss_where(&self, pred: impl Fn(&DownloadEntry) -> bool) {
        let mut inner = self.inner.lock().unwrap();
        let (gone, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut inner.entries)
            .into_iter()
            .partition(|e| !e.status.is_active() && pred(e));
        inner.entries = kept;
        if gone.is_empty() {
            return;
        }
        inner
            .events
            .extend(gone.into_iter().map(|e| DownloadEvent::Removed(e.id)));
        save_queue(&inner.entries);
    }

    pub fn list(&self) -> Vec<DownloadEntry> {
        self.inner.lock().unwrap().entries.clone()
    }

    pub fn cancel_app(&self, app_id: &str) {
        for entry in self.list().iter().filter(|e| e.app_id == app_id) {
            self.cancel(&entry.id);
        }
    }

    pub fn get(&self, id: &str) -> Option<DownloadEntry> {
        self.inner.lock().unwrap().entry(id).cloned()
    }

    pub fn take_events(&self) -> Vec<DownloadEvent> {
        let mut inner = self.inner.lock().unwrap();
        inner.events.drain(..).collect()
    }

    fn spawn_threads((worker, sampler): (bool, bool)) {
        if worker {
            Self::spawn_worker();
        }
        if sampler {
            std::thread::spawn(sampler_loop);
        }
    }

    fn spawn_worker() {
        std::thread::spawn(|| {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("downloads worker runtime");
            rt.block_on(Self::worker_loop());
        });
    }

    async fn worker_loop() {
        let mgr = manager();
        loop {
            let next = {
                let inner = mgr.inner.lock().unwrap();
                inner
                    .entries
                    .iter()
                    .find(|e| e.status == DownloadStatus::Queued)
                    .cloned()
            };

            let Some(entry) = next else {
                mgr.notify.notified().await;
                continue;
            };

            let source = {
                let inner = mgr.inner.lock().unwrap();
                inner.sources.get(&entry.source).cloned()
            };

            let Some(source) = source else {
                set_failed(&entry.id, format!("unknown source: {}", entry.source));
                continue;
            };

            set_status(&entry.id, DownloadStatus::Starting);
            throttle::global().reload();
            tracing::info!(
                "{}: {} started via {} into {}",
                entry.display_name,
                entry.kind.label(),
                entry.source,
                entry.install_path.display()
            );
            let started = std::time::Instant::now();

            let result = match &entry.kind {
                DownloadKind::Install => source.install(&entry).await,
                DownloadKind::Update { .. } => source.update(&entry).await,
                DownloadKind::PreDownload { .. } => source.pre_download(&entry).await,
                DownloadKind::Repair => source.repair(&entry).await,
                DownloadKind::ImportExisting => source.import_existing(&entry).await,
                DownloadKind::AddPack { pack } => source.add_pack(&entry, pack).await,
            };

            let final_signal = {
                let mut inner = mgr.inner.lock().unwrap();
                inner
                    .control
                    .remove(&entry.id)
                    .unwrap_or(ControlSignal::None)
            };

            let elapsed = started.elapsed().as_secs();
            match (result, final_signal) {
                (_, ControlSignal::Pause) => {
                    tracing::info!("{}: paused after {elapsed}s", entry.display_name);
                    set_status(&entry.id, DownloadStatus::Paused);
                }
                (_, ControlSignal::Cancel) => {
                    tracing::info!("{}: cancelled after {elapsed}s", entry.display_name);
                    discard_partial(&entry);
                    finish_bar(&entry.id, &entry.display_name, "cancelled");
                    mgr.inner.lock().unwrap().remove_entry(&entry.id);
                }
                (Ok(()), ControlSignal::None) => {
                    tracing::info!(
                        "{}: {} finished in {elapsed}s",
                        entry.display_name,
                        entry.kind.label()
                    );
                    complete(&entry);
                }
                (Err(e), ControlSignal::None) => {
                    tracing::error!("{} failed: {e:?}", entry.display_name);
                    set_failed(&entry.id, format!("{e:#}"));
                }
            }
        }
    }
}

fn sampler_loop() {
    let mut last_id: Option<String> = None;
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
        let running = {
            let mut inner = MANAGER.inner.lock().unwrap();
            let has_work = inner
                .entries
                .iter()
                .any(|e| e.status.is_running() || e.status == DownloadStatus::Queued);
            if !has_work {
                inner.sampler_running = false;
                return;
            }
            inner
                .entries
                .iter()
                .find(|e| e.status.is_running())
                .map(|e| {
                    (
                        e.id.clone(),
                        e.status.clone(),
                        e.speed_bps,
                        e.bytes_downloaded,
                    )
                })
        };
        let Some((id, status, speed, done)) = running else {
            last_id = None;
            continue;
        };
        if last_id.as_deref() != Some(&id) {
            io_stats::reset_history();
            last_id = Some(id);
        }
        let net = match status {
            DownloadStatus::Verifying | DownloadStatus::Extracting | DownloadStatus::Patching => 0,
            _ => speed,
        };
        io_stats::tick(net, done);
    }
}

// usable from both the tokio worker and the Qt thread (which has no tokio runtime)
pub fn cleanup_install_dir_blocking(path: &Path) {
    if !path.exists() {
        return;
    }
    if !is_safe_to_wipe(path) {
        tracing::error!(
            "refusing to wipe suspicious path {} (defense-in-depth sanity check)",
            path.display()
        );
        return;
    }
    if let Err(e) = fs_err::remove_dir_all(path) {
        tracing::error!("cleanup failed: {e}");
    } else {
        tracing::info!("cleaned up {}", path.display());
    }
}

// defense-in-depth guard, not a substitute for passing the right path, just a last line before remove_dir_all
fn is_safe_to_wipe(path: &Path) -> bool {
    // canonicalize strips `..`, symlinks, relative segments. if it fails (broken symlink, missing parent) refuse, we cant reason about it
    let canon = match path.canonicalize() {
        Ok(p) => p,
        Err(_) => return false,
    };

    if dirs::home_dir().is_some_and(|home| canon == home) {
        return false;
    }

    let blacklist: &[&str] = &[
        "/", "/home", "/root", "/usr", "/etc", "/var", "/opt", "/bin", "/sbin", "/lib", "/lib64",
        "/boot", "/dev", "/proc", "/sys", "/mnt", "/media", "/run", "/tmp", "/srv",
    ]; // may someone want to download stuff in weird places.
    !blacklist.iter().any(|entry| canon == Path::new(entry))
}

fn discard_partial(entry: &DownloadEntry) {
    // for Update entries install_path holds the user's existing game, dont wipe it
    // same for import flows (destructive_cleanup == false)
    if matches!(entry.kind, DownloadKind::Install) && entry.destructive_cleanup {
        cleanup_install_dir_blocking(&entry.install_path);
    }
    if let Some(source) = MANAGER.source_for(entry) {
        source.cleanup_state(entry);
    }
}

pub fn set_display_name(id: &str, name: &str) {
    let mut inner = MANAGER.inner.lock().unwrap();
    let Some(e) = inner.entry_mut(id) else {
        return;
    };
    if e.display_name == name {
        return;
    }
    e.display_name = name.to_string();
    inner
        .events
        .push_back(DownloadEvent::Renamed(id.to_string(), name.to_string()));
}

pub fn report_progress(
    id: &str,
    progress: f64,
    bytes_downloaded: u64,
    bytes_total: u64,
    speed_bps: u64,
) {
    let mut inner = MANAGER.inner.lock().unwrap();

    let mut became_downloading = false;
    let mut name = String::new();
    if let Some(e) = inner.entry_mut(id) {
        name = e.display_name.clone();
        if e.status == DownloadStatus::Starting {
            e.status = DownloadStatus::Downloading;
            became_downloading = true;
        }
        e.progress = progress;
        e.bytes_downloaded = bytes_downloaded;
        if bytes_total > 0 {
            e.bytes_total = bytes_total;
        }
        e.speed_bps = speed_bps;
    }

    if became_downloading {
        inner.events.push_back(DownloadEvent::StatusChanged(
            id.to_string(),
            DownloadStatus::Downloading,
        ));
    }
    inner.events.push_back(DownloadEvent::Progress {
        id: id.to_string(),
        progress,
        bytes_downloaded,
        bytes_total,
        speed_bps,
    });

    drop(inner);
    let bar = get_or_create_bar(id, &name, bytes_total);
    bar.set_position(bytes_downloaded);
}

pub fn check_control(id: &str) -> ControlSignal {
    let inner = MANAGER.inner.lock().unwrap();
    inner
        .control
        .get(id)
        .copied()
        .unwrap_or(ControlSignal::None)
}

pub fn set_status(id: &str, status: DownloadStatus) {
    MANAGER.inner.lock().unwrap().transition(id, status.clone());
    if !status.is_active() {
        return;
    }
    if let Some(bar) = BARS.lock().unwrap().get(id) {
        bar.set_prefix(status.short());
    }
}

fn set_failed(id: &str, err: String) {
    let mut inner = MANAGER.inner.lock().unwrap();
    let mut label = String::new();
    if let Some(e) = inner.entry_mut(id) {
        label = e.display_name.clone();
        e.status = DownloadStatus::Failed(err.clone());
    }
    inner
        .events
        .push_back(DownloadEvent::Failed(id.to_string(), err.clone()));
    save_queue(&inner.entries);
    drop(inner);
    finish_bar(id, &label, "failed");
    let title = if label.is_empty() {
        Phrase::DownloadFailed.into()
    } else {
        Text::from(label)
    };
    notifications::error(title, err);
}

fn complete(entry: &DownloadEntry) {
    let mut inner = MANAGER.inner.lock().unwrap();
    if let Some(e) = inner.entry_mut(&entry.id) {
        e.status = DownloadStatus::Completed;
        e.progress = 100.0;
    }
    inner
        .events
        .push_back(DownloadEvent::Completed(Box::new(entry.clone())));
    save_queue(&inner.entries);
    drop(inner);
    finish_bar(&entry.id, &entry.display_name, "done");
}

// every entry is kept, failed ones too, so retry survives a restart

fn queue_path() -> PathBuf {
    crate::cache_dir().join("downloads").join("queue.json")
}

fn save_queue(entries: &[DownloadEntry]) {
    let path = queue_path();
    if entries.is_empty() {
        let _ = fs_err::remove_file(&path);
        return;
    }

    match serde_json::to_string_pretty(entries) {
        Ok(json) => {
            if let Err(e) = write_atomic(&path, json) {
                tracing::error!("failed to save queue: {}", e);
            }
        }
        Err(e) => tracing::error!("failed to serialize queue: {}", e),
    }
}

fn adopt_orphans(
    entries: &mut [DownloadEntry],
    sources: &HashMap<String, Arc<dyn DownloadSource>>,
) {
    for entry in entries
        .iter_mut()
        .filter(|e| !sources.contains_key(&e.source))
    {
        if TargetBuf::for_app_id(&entry.app_id).is_ok() {
            tracing::info!(
                "{} moves from source {} to {}",
                entry.app_id,
                entry.source,
                plan::SOURCE
            );
            entry.source = plan::SOURCE.to_string();
        }
    }
}

fn load_queue() -> Vec<DownloadEntry> {
    let path = queue_path();
    let data = match fs_err::read_to_string(&path) {
        Ok(d) => d,
        Err(_) => return Vec::new(),
    };
    let mut entries: Vec<DownloadEntry> = match serde_json::from_str(&data) {
        Ok(v) => v,
        Err(e) => {
            tracing::error!("failed to parse queue.json: {}", e);
            return Vec::new();
        }
    };
    for e in &mut entries {
        if e.status.is_active() {
            e.status = DownloadStatus::Paused;
        }
        e.speed_bps = 0;
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::DownloadKind;

    fn pack(id: &str) -> DownloadKind {
        DownloadKind::AddPack { pack: id.into() }
    }

    #[test]
    fn packs_only_adopt_themselves() {
        let update = DownloadKind::Update {
            from_version: "1.0".into(),
        };
        assert!(pack("ja-jp").can_adopt(&pack("ja-jp")));
        assert!(!pack("ja-jp").can_adopt(&pack("en-us")));
        assert!(!update.can_adopt(&pack("ja-jp")));
        assert!(!pack("ja-jp").can_adopt(&update));
        assert!(update.can_adopt(&DownloadKind::Repair));
    }
}
