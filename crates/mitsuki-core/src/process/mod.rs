use crate::app_settings::AppSettings;
use crate::event_queue::EventQueue;
use crate::i18n::Text;
use crate::launch::{
    self, ComponentMissing, ResolvedLaunch, SaveConflict, StoreSignedOut, companion,
};
use crate::library::{Game, Library};
use crate::store::epic::prerequisites;
use crate::store::gog;
use crate::store::gog::comet::Comet;
use crate::store::{cloud_saves, playtime};
use crate::{discord, dll_packs, game_logs, log_files, runners};
use anyhow::Result;
use chrono::Utc;
use fs_err::OpenOptions;
use nix::fcntl::{Flock, FlockArg};
use nix::sys::signal::{Signal, kill};
use nix::unistd::Pid;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, LazyLock, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use tokio::signal::unix::{SignalKind, signal};

mod detached;
mod log;
pub(crate) mod procfs;

pub(crate) use detached::own_session;
pub use detached::spawn_detached;
pub(crate) use procfs::open_files_under;
use procfs::{
    env_var, exe_of, is_wineserver, marker_pids, prefix_pids, running_marked_ids,
    session_has_live_process, session_pids,
};

pub const GAME_ID_VAR: &str = "MITSUKI_GAME_ID";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProcessId(pub u64);

static ID_COUNTER: AtomicU64 = AtomicU64::new(1);

fn next_id() -> ProcessId {
    ProcessId(ID_COUNTER.fetch_add(1, Ordering::SeqCst))
}

fn wine_exe(env: &HashMap<String, String>) -> PathBuf {
    env.get("WINE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("wine"))
}

fn pump_output(child: &mut Child, log_tx: &SyncSender<String>) {
    if let Some(stdout) = child.stdout.take() {
        log::pump_lines(stdout, log_tx.clone());
    }
    if let Some(stderr) = child.stderr.take() {
        log::pump_lines(stderr, log_tx.clone());
    }
}

fn prepare_wine(game: &Game, env: &HashMap<String, String>) {
    let wine_exe = wine_exe(env);
    if game.is_epic() {
        let _ = launch::prepare_epic_prefix(game, &wine_exe, env);
        if let Err(e) = prerequisites::run_once(game, &wine_exe, env) {
            tracing::warn!("epic prerequisite failed: {e:#} (launching anyway)");
        }
    }
    if game.is_gog()
        && let Err(e) = gog::script::run_install_scripts(game, &wine_exe, env)
    {
        tracing::warn!("gog install script failed: {e:#} (launching anyway)");
    }

    if let Err(e) = dll_packs::inject_all(game, env) {
        tracing::warn!("dll pack injection failed: {} (launching anyway)", e);
    }

    let Some(runner_dir) = runners::runner_dir(&game.wine.version) else {
        return;
    };

    if let Err(e) = runners::bundled_layers::apply_for_launch(&runner_dir, game, env) {
        tracing::warn!("runner dll sync failed: {} (launching anyway)", e);
    }

    if runners::proton_monkey_patch::VARS
        .iter()
        .any(|var| env.contains_key(*var))
    {
        runners::proton_monkey_patch::ensure_installed(&runner_dir);
    }
}

fn prepare_runtime(game: &Game, env: &HashMap<String, String>) {
    if game.runner.runner_type.is_wine() {
        prepare_wine(game, env);
    }
}

#[derive(Debug, Clone)]
pub enum ProcessState {
    Running {
        pid: u32,
        started_at: Instant,
    },
    Exited {
        code: Option<i32>,
        playtime_secs: u64,
    },
}

#[derive(Debug, Clone)]
pub struct GameSession {
    pub id: ProcessId,
    pub game_id: String,
    pub game_name: String,
    pub state: ProcessState,
}

impl GameSession {
    fn is_running(&self) -> bool {
        matches!(self.state, ProcessState::Running { .. })
    }
}

pub struct ProcessManager {
    sessions: Arc<Mutex<HashMap<ProcessId, GameSession>>>,
}

impl ProcessManager {
    pub fn new() -> Self {
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn launch(&self, config: &ResolvedLaunch) -> Result<ProcessId> {
        let game = Library::load_game_by_id(&config.game_id)?
            .ok_or_else(|| anyhow::anyhow!("game not found in library"))?;

        prepare_runtime(&game, &config.env);

        // cleanup for older sessions
        game_logs::clear_log(&config.game_id);

        let log_path = if AppSettings::load().behavior.save_game_logs {
            log_files::next_log_path(&log_files::game_logs_dir(&game), &game.slug())
                .inspect_err(|e| tracing::warn!("game log: {e}"))
                .ok()
        } else {
            None
        };

        let log_tx = log::spawn_writer(config.game_id.clone(), log_path);
        for line in log::header(&game, config) {
            let _ = log_tx.send(line);
        }

        let mut cmd = config.to_command()?;
        cmd.env(GAME_ID_VAR, &config.game_id);

        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());
        cmd.stdin(Stdio::null());

        // setsid makes the child the session leader so we can kill the entire tree (wine, proton, umu-run, the actual game) by sid later.
        // steam manages its own lifecycle, breaks with session detachment.
        if !game.runner.runner_type.is_steam() {
            own_session(&mut cmd);
        }

        companion::start(&game, &config.env).await;

        let mut comet = gog::comet::start(&game, &wine_exe(&config.env), &config.env).await;
        if let Some(comet) = &mut comet {
            pump_output(comet.child(), &log_tx);
        }

        let mut child = cmd.spawn()?;
        let pid = child.id();

        tracing::info!("spawned pid: {}", pid);

        discord::set_playing(&game);

        pump_output(&mut child, &log_tx);

        let proc_id = next_id();
        let started_at = Instant::now();

        let session = GameSession {
            id: proc_id,
            game_id: config.game_id.clone(),
            game_name: config.game_name.clone(),
            state: ProcessState::Running { pid, started_at },
        };

        {
            let mut sessions = self.sessions.lock().unwrap();
            sessions.insert(proc_id, session);
        }

        self.spawn_exit_watcher(child, comet, pid, proc_id, started_at, config);

        Ok(proc_id)
    }

    fn spawn_exit_watcher(
        &self,
        mut child: Child,
        comet: Option<Comet>,
        pid: u32,
        proc_id: ProcessId,
        started_at: Instant,
        config: &ResolvedLaunch,
    ) {
        let sessions = self.sessions.clone();
        let game_id = config.game_id.clone();
        let post_exit_script = config.post_exit_script.clone();
        let working_dir = config.working_dir.clone();
        let env = config.env.clone();

        thread::spawn(move || {
            let exit_status = child.wait();
            let exit_code = exit_status.ok().and_then(|s| s.code());

            // wait until every process in the session exits, not just the
            // tracked parent. legendary and umu-run hand off to wine, so the
            // parent exits early while the real game is still running.
            if let Ok(Some(game)) = Library::load_game_by_id(&game_id)
                && !game.runner.runner_type.is_steam()
            {
                while session_has_live_process(pid) {
                    thread::sleep(Duration::from_millis(500));
                }
            }
            drop(comet);

            let played = started_at.elapsed();
            let playtime_secs = played.as_secs();
            let ended = Utc::now();

            match Library::load_game_by_id(&game_id) {
                Ok(Some(mut game)) => {
                    game.metadata.playtime += playtime_secs as f64 / 3600.0;
                    game.metadata.last_played =
                        chrono::Local::now().format("%b %-d, %Y").to_string();
                    if let Err(e) = Library::save_game(&game) {
                        tracing::error!(pid, "failed to save playtime: {}", e);
                    }

                    // upload only after game has quit and released save files
                    if let Err(e) = cloud_saves::after_exit(&game) {
                        tracing::warn!(pid, "cloud save upload failed: {e:#}");
                    }
                    if let Err(e) = playtime::after_exit(&game, ended - played, ended) {
                        tracing::warn!(pid, "playtime sync failed: {e:#}");
                    }
                }
                Ok(None) => {
                    tracing::warn!(
                        pid,
                        "game '{}' not found on disk, skipping playtime save",
                        game_id
                    );
                }
                Err(e) => {
                    tracing::error!(pid, "failed to load game for playtime save: {}", e);
                }
            }

            {
                let mut sessions = sessions.lock().unwrap();
                if let Some(session) = sessions.get_mut(&proc_id) {
                    session.state = ProcessState::Exited {
                        code: exit_code,
                        playtime_secs,
                    };
                }
            }

            tracing::info!(
                pid,
                "game '{}' exited with code {:?}, playtime: {}s",
                game_id,
                exit_code,
                playtime_secs
            );

            discord::clear();

            notify_game_exited(&game_id);

            if !post_exit_script.is_empty() {
                tracing::info!(pid, "running post-exit script: {}", post_exit_script);
                let status = Command::new("sh")
                    .arg("-c")
                    .arg(&post_exit_script)
                    .current_dir(&working_dir)
                    .envs(&env)
                    .status();
                match status {
                    Ok(s) if !s.success() => {
                        tracing::warn!(pid, "post-exit script exited with: {}", s)
                    }
                    Err(e) => tracing::error!(pid, "post-exit script failed: {}", e),
                    _ => {}
                }
            }
        });
    }

    pub fn find_by_game_id(&self, game_id: &str) -> Option<GameSession> {
        let sessions = self.sessions.lock().unwrap();
        sessions
            .values()
            .find(|s| s.game_id == game_id && s.is_running())
            .cloned()
    }

    fn has_running(&self) -> bool {
        let sessions = self.sessions.lock().unwrap();
        sessions.values().any(GameSession::is_running)
    }
}

impl Default for ProcessManager {
    fn default() -> Self {
        Self::new()
    }
}

static MANAGER: LazyLock<ProcessManager> = LazyLock::new(ProcessManager::new);
static LAUNCHING: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);
static EXIT_WAITERS: LazyLock<Mutex<ExitWaiters>> = LazyLock::new(Default::default);
type ExitWaiters = HashMap<String, Vec<(u64, tokio::sync::oneshot::Sender<()>)>>;

static EXITED_GAMES: EventQueue<String> = EventQueue::new(10);
static LAUNCH_REQUESTS: EventQueue<LaunchRequest> = EventQueue::new(10);
static WAITER_ID: AtomicU64 = AtomicU64::new(1);

pub fn mark_launching(game_id: &str) {
    if let Ok(mut set) = LAUNCHING.lock() {
        set.insert(game_id.to_string());
    }
}

pub fn clear_launching(game_id: &str) {
    if let Ok(mut set) = LAUNCHING.lock() {
        set.remove(game_id);
    }
}

pub fn is_launching(game_id: &str) -> bool {
    LAUNCHING.lock().is_ok_and(|s| s.contains(game_id))
}

pub struct LaunchSoulGuard {
    _lock: Flock<OwnedFd>,
}
// yes this is a dbd reference, yes im mentally ill, yes fuck you too

fn launch_lock_path(game_id: &str) -> PathBuf {
    let mut dir = dirs::runtime_dir().unwrap_or_else(std::env::temp_dir);
    dir.push(format!("mitsuki-launch-{}.lock", game_id));
    dir
}

pub fn launch_blocked(game_id: &str) -> bool {
    try_claim_launch(game_id).is_none()
}

pub fn try_claim_launch(game_id: &str) -> Option<LaunchSoulGuard> {
    if is_game_running(game_id) {
        return None;
    }

    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(launch_lock_path(game_id))
        .ok()?;

    Flock::lock(OwnedFd::from(file), FlockArg::LockExclusiveNonblock)
        .ok()
        .map(|lock| LaunchSoulGuard { _lock: lock })
}

pub struct LaunchRequest {
    pub game_id: String,
    waiter: u64,
}

impl LaunchRequest {
    pub fn release(&self) {
        let Ok(mut map) = EXIT_WAITERS.lock() else {
            return;
        };
        let Some(waiters) = map.get_mut(&self.game_id) else {
            return;
        };
        if let Some(pos) = waiters.iter().position(|(id, _)| *id == self.waiter) {
            let (_, tx) = waiters.remove(pos);
            let _ = tx.send(());
        }
        if waiters.is_empty() {
            map.remove(&self.game_id);
        }
    }
}

pub fn release_exit_waiters(game_id: &str) {
    if let Ok(mut map) = EXIT_WAITERS.lock()
        && let Some(waiters) = map.remove(game_id)
    {
        for (_, tx) in waiters {
            let _ = tx.send(());
        }
    }
}

pub fn request_launch(game_id: &str) -> tokio::sync::oneshot::Receiver<()> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let waiter = WAITER_ID.fetch_add(1, Ordering::SeqCst);

    if let Ok(mut map) = EXIT_WAITERS.lock() {
        map.entry(game_id.to_string())
            .or_default()
            .push((waiter, tx));
    }

    for request in LAUNCH_REQUESTS.push(LaunchRequest {
        game_id: game_id.to_string(),
        waiter,
    }) {
        request.release();
    }

    rx
}

pub fn take_launch_requests() -> Vec<LaunchRequest> {
    LAUNCH_REQUESTS.drain()
}

pub fn notify_game_exited(game_id: &str) {
    clear_launching(game_id);
    release_exit_waiters(game_id);
    EXITED_GAMES.push(game_id.to_string());
}

pub fn take_exited_games() -> Vec<String> {
    EXITED_GAMES.drain()
}

// pre-launch update-required notification. consumed by the bridge
// (drain + emit signal + show popup in QML).
#[derive(Debug, Clone)]
pub struct UpdateNotification {
    pub game_id: String,
    // passed back to the update enqueue path so the source knows which game to patch
    pub app_id: String,
    pub from_version: String,
    pub to_version: String,
    // compressed delta bytes (0 when can_diff=false)
    pub download_size: u64,
    // false = server has no diff path, full reinstall required
    pub can_diff: bool,
    // false = game doesnt ship deltas at all (e.g. hi3 today), distinct from "your version too old to delta"
    pub delta_supported: bool,
    pub kind: UpdateKind,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum UpdateKind {
    #[default]
    Required,
    PreDownloaded,
    PreDownload,
}

impl UpdateKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Required => "required",
            Self::PreDownloaded => "predownloaded",
            Self::PreDownload => "predownload",
        }
    }
}

static UPDATE_REQUIRED: EventQueue<UpdateNotification> = EventQueue::new(10);

pub fn notify_update_required(n: UpdateNotification) {
    UPDATE_REQUIRED.push(n);
}

pub fn take_update_notifications() -> Vec<UpdateNotification> {
    UPDATE_REQUIRED.drain()
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)] // no ma ci sta averne 80, magari aggiungiamoci anche parametri di fisica quantistica
pub enum ErrorAction {
    None,
    OpenGameSettings,
    OpenGlobalSettings,
    OpenEpicStore,
}

impl ErrorAction {
    pub fn for_launch_error(e: &anyhow::Error) -> Self {
        Self::for_error(e, Self::OpenGameSettings)
    }

    pub fn for_error(e: &anyhow::Error, fallback: Self) -> Self {
        if e.downcast_ref::<StoreSignedOut>().is_some() {
            Self::OpenEpicStore
        } else if e.downcast_ref::<ComponentMissing>().is_some() {
            Self::OpenGlobalSettings
        } else {
            fallback
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::None => "",
            Self::OpenGameSettings => "open_game_settings",
            Self::OpenGlobalSettings => "open_global_settings",
            Self::OpenEpicStore => "open_epic_store",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorNotification {
    pub game_id: String,
    pub title: Text,
    pub message: Text,
    pub action: ErrorAction,
}

static ERRORS: EventQueue<ErrorNotification> = EventQueue::new(10);

pub fn notify_error(n: ErrorNotification) {
    ERRORS.push(n);
}

pub fn take_errors() -> Vec<ErrorNotification> {
    ERRORS.drain()
}

static SAVE_CONFLICTS: EventQueue<SaveConflict> = EventQueue::new(10);

pub fn notify_save_conflict(conflict: SaveConflict) {
    SAVE_CONFLICTS.push(conflict);
}

pub fn take_save_conflicts() -> Vec<SaveConflict> {
    SAVE_CONFLICTS.drain()
}

pub fn manager() -> &'static ProcessManager {
    &MANAGER
}

pub async fn launch_game(config: &ResolvedLaunch) -> Result<ProcessId> {
    manager().launch(config).await
}

pub fn is_game_running(game_id: &str) -> bool {
    manager().find_by_game_id(game_id).is_some() || running_marked_ids().contains(game_id)
}

pub fn is_any_game_running() -> bool {
    manager().has_running() || !running_marked_ids().is_empty()
}

pub fn on_stop_signal(action: impl FnOnce() + Send + 'static) {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_io()
        .build()
    else {
        return;
    };
    let signals = rt.block_on(async {
        Some((
            signal(SignalKind::terminate()).ok()?,
            signal(SignalKind::interrupt()).ok()?,
        ))
    });
    let Some((mut sigterm, mut sigint)) = signals else {
        return;
    };

    thread::spawn(move || {
        rt.block_on(async {
            tokio::select! {
                _ = sigterm.recv() => {}
                _ = sigint.recv() => {}
            }
        });
        action();
    });
}

// non-blocking. SIGTERM the whole session, SIGKILL 3s later if anything survives.
// true means a session was found, not that it stopped.
pub fn stop_game(game_id: &str) -> bool {
    let session_pid = match manager().find_by_game_id(game_id).map(|s| s.state) {
        Some(ProcessState::Running { pid, .. }) => Some(pid),
        _ => None,
    };
    let markers = marker_pids(game_id);
    if session_pid.is_none() && markers.is_empty() {
        return false;
    }

    // for non-steam games, pid == sid (we called setsid on spawn. [my head hurts])
    let is_steam = Library::load_game_by_id(game_id)
        .ok()
        .flatten()
        .map(|g| g.runner.runner_type.is_steam())
        .unwrap_or(false);

    tracing::info!("stopping game '{}' (pid: {:?})", game_id, session_pid);

    #[cfg(unix)]
    {
        if is_steam {
            if let Some(pid) = session_pid {
                send(pid, Signal::SIGTERM);
            }
            return true;
        }

        let game_id = game_id.to_string();
        thread::spawn(move || {
            let gather = || {
                let mut pids = session_pid.map(session_pids).unwrap_or_default();
                for p in marker_pids(&game_id) {
                    if !pids.contains(&p) {
                        pids.push(p);
                    }
                }
                pids
            };

            let term_pids = gather();
            tracing::debug!("SIGTERM to {} tracked pids", term_pids.len());
            for p in &term_pids {
                send(*p, Signal::SIGTERM);
            }

            for _ in 0..30 {
                thread::sleep(Duration::from_millis(100));
                if gather().is_empty() {
                    tracing::info!("game '{}' stopped gracefully", game_id);
                    return;
                }
            }

            let kill_pids = gather();
            tracing::warn!(
                "game '{}' ignored SIGTERM, SIGKILLing {} survivors",
                game_id,
                kill_pids.len()
            );
            for p in &kill_pids {
                send(*p, Signal::SIGKILL);
            }
        });
    }

    #[cfg(not(unix))]
    {
        tracing::error!("stop not implemented for non-unix platforms");
        return false;
    }

    true
}

pub fn stop_prefix(prefix: &Path) {
    let (servers, clients): (Vec<u32>, Vec<u32>) = prefix_pids(prefix)
        .into_iter()
        .partition(|pid| is_wineserver(*pid));
    // since wineserver -w alone doesnt fucking work
    for pid in clients {
        send(pid, Signal::SIGKILL);
    }
    for server in servers {
        if let (Some(exe), Some(wineprefix)) = (exe_of(server), env_var(server, "WINEPREFIX")) {
            let _ = Command::new(exe)
                .arg("-k")
                .env("WINEPREFIX", wineprefix)
                .status();
        }
    }
    for pid in prefix_pids(prefix) {
        send(pid, Signal::SIGKILL);
    }
}

fn send(pid: u32, signal: Signal) {
    let _ = kill(Pid::from_raw(pid as i32), signal);
}
