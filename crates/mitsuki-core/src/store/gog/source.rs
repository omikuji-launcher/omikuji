use anyhow::{Result, anyhow};
use async_trait::async_trait;
use fs_err::DirEntry;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};

use crate::downloads::io_stats::track_child;
use crate::downloads::limits::StoreLimits;
use crate::downloads::proc_tree::shutdown;
use crate::downloads::proxy;
use crate::downloads::rate::{RateMeter, seeded_update};
use crate::downloads::session::SessionTally;
use crate::downloads::{
    ControlSignal, DownloadEntry, DownloadKind, DownloadSource, DownloadStatus, check_control,
    report_progress, set_status,
};
use crate::fs_util::{self, dir_size};
use crate::launch::options::LaunchOption;
use crate::shell_args;
use crate::store::size_text;

use super::script;
use super::updates::read_installed_meta;

pub struct GogdlSource;

#[derive(Debug, Clone, Copy)]
enum Verb {
    Download,
    Update,
    Repair,
}

impl Verb {
    fn as_arg(self) -> &'static str {
        match self {
            Verb::Download => "download",
            Verb::Update => "update",
            Verb::Repair => "repair",
        }
    }
}

#[async_trait]
impl DownloadSource for GogdlSource {
    // destructive_cleanup on Install already rm -rf's install_path, so this is a no-op there
    fn cleanup_state(&self, entry: &DownloadEntry) {
        if entry.kind == DownloadKind::Repair {
            return;
        }
        let support = super::support_dir(&entry.app_id);
        if support.exists() {
            let _ = fs_err::remove_dir_all(&support);
        }
    }

    fn supports_repair(&self) -> bool {
        true
    }

    async fn install(&self, entry: &DownloadEntry) -> Result<()> {
        // drop stale registry entries whose files are gone, else you get a "Completed" flash over an empty dir
        let live_root = installed_root(&entry.app_id);
        if live_root.is_none()
            && let Some(info) = super::find_installed_info(&entry.app_id)
        {
            tracing::warn!(
                "stale registry entry for {} (path={} marker_missing) - clearing before install",
                entry.app_id,
                info.install_path.display()
            );
            let _ = super::remove_install(&entry.app_id);
        }

        // fresh install = fresh manifest, else gogdl says "Nothing to do" over an empty dir. fuck you gogdl ngl
        if live_root.is_none() {
            super::wipe_gogdl_manifest_for(&entry.app_id);
        }

        if let Err(e) = fs_err::create_dir_all(&entry.install_path) {
            return Err(anyhow!(
                "failed to create install dir {}: {e}",
                entry.install_path.display()
            ));
        }

        match &live_root {
            Some(root) => run(entry, Verb::Update, root, &kept_dlcs(entry)).await?,
            None => run(entry, Verb::Download, &entry.install_path, &entry.dlcs).await?,
        }

        // clean gogdl exit is the install signal, same as heroic
        let final_root = resolve_install_root(&entry.install_path, &entry.app_id)
            .unwrap_or_else(|| entry.install_path.clone());
        let bytes = dir_size(&final_root);
        tracing::info!(
            "install recorded at {} ({} MB on disk)",
            final_root.display(),
            bytes / (1024 * 1024)
        );
        if !dir_has_info_marker(&final_root, &entry.app_id) {
            log_dir_listing(&entry.install_path);
        }

        let title = entry.display_name.clone();
        let exe = find_game_exe(&final_root, &entry.app_id).unwrap_or_default();
        if exe.is_empty() {
            tracing::warn!(
                "no launchable exe found for {} under {} - the play button will need a manual exe path",
                entry.app_id,
                final_root.display()
            );
        } else {
            tracing::info!("resolved exe for {}: {}", entry.app_id, exe);
        }
        if let Err(e) = super::record_install(&entry.app_id, &final_root, &exe, &title) {
            tracing::error!("failed to record install: {}", e);
        }

        if script::needs_interpreter(&entry.app_id)
            && let Ok(Err(e)) = tokio::task::spawn_blocking(script::fetch_interpreter).await
        {
            tracing::warn!("scriptinterpreter fetch failed: {e:#} - retrying at launch");
        }

        Ok(())
    }

    async fn update(&self, entry: &DownloadEntry) -> Result<()> {
        let root = require_installed_root(&entry.app_id)?;
        let dlcs = kept_dlcs(entry);
        let on_disk = read_installed_meta(&root, &entry.app_id).map(|(build, _)| build);
        if on_disk.is_none() || on_disk != super::manifest_build_id(&entry.app_id) {
            super::wipe_gogdl_manifest_for(&entry.app_id);
        }
        run(entry, Verb::Update, &root, &dlcs).await
    }

    async fn repair(&self, entry: &DownloadEntry) -> Result<()> {
        let root = require_installed_root(&entry.app_id)?;
        let verb = if super::gogdl_manifest(&entry.app_id).is_some() {
            Verb::Repair
        } else {
            Verb::Update
        };
        set_status(&entry.id, DownloadStatus::Verifying);
        run(entry, verb, &root, &kept_dlcs(entry)).await
    }

    async fn import_existing(&self, entry: &DownloadEntry) -> Result<()> {
        let root = resolve_install_root(&entry.install_path, &entry.app_id)
            .unwrap_or_else(|| entry.install_path.clone());
        if !dir_has_info_marker(&root, &entry.app_id) {
            anyhow::bail!(
                "no GOG install for this game found at {}",
                entry.install_path.display()
            );
        }
        let exe = find_game_exe(&root, &entry.app_id).unwrap_or_default();
        if exe.is_empty() {
            tracing::warn!(
                "no launchable exe found for {} under {} - the play button will need a manual exe path",
                entry.app_id,
                root.display()
            );
        }
        super::record_install(&entry.app_id, &root, &exe, &entry.display_name)?;
        Ok(())
    }
}

fn dlc_args(dlcs: &[String]) -> Vec<String> {
    if dlcs.is_empty() {
        return vec!["--skip-dlcs".to_string()];
    }
    vec![
        "--with-dlcs".to_string(),
        "--dlcs".to_string(),
        dlcs.join(","),
    ]
}

fn kept_dlcs(entry: &DownloadEntry) -> Vec<String> {
    let mut dlcs = entry.dlcs.clone();
    dlcs.extend(
        super::installed_dlcs(&entry.app_id)
            .into_iter()
            .map(|dlc| dlc.id)
            .filter(|id| !entry.dlcs.contains(id)),
    );
    dlcs
}

async fn run(entry: &DownloadEntry, verb: Verb, path: &Path, dlcs: &[String]) -> Result<()> {
    let support_dir = super::support_dir(&entry.app_id);
    let _ = fs_err::create_dir_all(&support_dir);

    let mut cmd = Command::from(super::gogdl_command()?);
    cmd.arg(verb.as_arg())
        .arg(&entry.app_id)
        .arg("--platform")
        .arg("windows")
        .arg("--path")
        .arg(path)
        .arg("--support")
        .arg(&support_dir)
        .arg("--lang")
        .arg(super::LANG_CODE)
        .args(dlc_args(dlcs))
        .args(StoreLimits::gog().args())
        .envs(proxy::env_vars().await)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true);

    let child = cmd
        .spawn()
        .map_err(|e| anyhow!("failed to spawn gogdl: {}", e))?;
    run_with_progress(child, entry).await
}

async fn run_with_progress(mut child: Child, entry: &DownloadEntry) -> Result<()> {
    if let Some(pid) = child.id() {
        track_child(pid);
    }
    let stdout = child.stdout.take().expect("stdout piped");
    let stderr = child.stderr.take().expect("stderr piped");
    let mut out_lines = BufReader::new(stdout).lines();
    let mut err_lines = BufReader::new(stderr).lines();

    let mut tally = SessionTally::new(entry.bytes_total);
    let mut meter: Option<RateMeter> = None;
    let mut net_speed = 0;
    let mut downloading = false;

    let mut control_tick = tokio::time::interval(std::time::Duration::from_millis(250));
    control_tick.tick().await;

    let mut handle = |line: &str| -> bool {
        if let Some(downloaded) = size_text::parse_labeled(line, "Downloaded:") {
            net_speed = seeded_update(&mut meter, downloaded);
            return true;
        }
        let Some((written, total)) = parse_progress_bytes(line) else {
            return false;
        };
        if !downloading {
            set_status(&entry.id, DownloadStatus::Downloading);
            downloading = true;
        }
        tally.set_session_total(total);
        tally.set_session_done(written);
        if let Some((pct, done, total)) = tally.snapshot() {
            report_progress(&entry.id, pct, done, total, net_speed);
        }
        true
    };

    loop {
        tokio::select! {
            line = out_lines.next_line() => {
                match line {
                    Ok(Some(l)) => {
                        handle(&l);
                    }
                    Ok(None) | Err(_) => break,
                }
            }
            line = err_lines.next_line() => {
                match line {
                    Ok(Some(l)) => {
                        if !handle(&l) {
                            tracing::debug!("{}", l);
                        }
                    }
                    Ok(None) | Err(_) => break,
                }
            }
            _ = control_tick.tick() => {
                if check_control(&entry.id) != ControlSignal::None {
                    shutdown(&mut child).await;
                    return Ok(());
                }
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| anyhow!("gogdl wait failed: {}", e))?;

    if !status.success() {
        return Err(anyhow!("gogdl exited with status: {}", status));
    }

    Ok(())
}

// post-install fallback to find where gogdl actually dropped the game, logs top level + immediate subdirs
fn log_dir_listing(dir: &Path) {
    tracing::debug!(
        "listing {} (diagnostic - no info marker found):",
        dir.display()
    );
    let Ok(entries) = fs_err::read_dir(dir) else {
        tracing::debug!("  <unreadable>");
        return;
    };
    for e in entries.flatten() {
        let is_dir = e.file_type().ok().map(|t| t.is_dir()).unwrap_or(false);
        tracing::debug!(
            "  {}{}",
            e.file_name().to_string_lossy(),
            if is_dir { "/" } else { "" }
        );
        if is_dir && let Ok(sub) = fs_err::read_dir(e.path()) {
            for se in sub.flatten().take(8) {
                tracing::debug!("    {}", se.file_name().to_string_lossy());
            }
        }
    }
}

fn is_info_marker(entry: &DirEntry) -> bool {
    let name = entry.file_name();
    let name = name.to_string_lossy();
    name.starts_with("goggame-") && name.ends_with(".info")
}

fn subdirs(dir: &Path) -> impl Iterator<Item = DirEntry> {
    fs_err::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
}

pub fn dir_has_info_marker(dir: &Path, app_id: &str) -> bool {
    dir.join(format!("goggame-{}.info", app_id)).exists()
        || fs_err::read_dir(dir).is_ok_and(|entries| entries.flatten().any(|e| is_info_marker(&e)))
}

pub(super) fn installed_root(app_id: &str) -> Option<PathBuf> {
    let info = super::find_installed_info(app_id)?;
    resolve_install_root(&info.install_path, app_id)
}

fn require_installed_root(app_id: &str) -> Result<PathBuf> {
    installed_root(app_id).ok_or_else(|| anyhow!("no GOG install found for {app_id}"))
}

// gogdl can nest a folder_name subdir inside --path (paths with ™ etc), so BFS to depth 3 for the marker
fn resolve_install_root(dir: &Path, app_id: &str) -> Option<PathBuf> {
    let mut queue = VecDeque::from([(dir.to_path_buf(), 0)]);
    while let Some((d, depth)) = queue.pop_front() {
        if dir_has_info_marker(&d, app_id) {
            return Some(d);
        }
        if depth < 3 {
            queue.extend(subdirs(&d).map(|e| (e.path(), depth + 1)));
        }
    }
    None
}

// mirrors heroic's getExecutable: goggame-{app_id}.info -> playTasks isPrimary -> workingDir/path, then a one-level subdir scan, then any non-installer .exe
pub fn find_game_exe(install_path: &Path, app_id: &str) -> Option<String> {
    let preferred = install_path.join(format!("goggame-{}.info", app_id));
    if preferred.exists()
        && let Some(exe) = parse_info_for_exe(&preferred)
    {
        return Some(exe);
    }
    scan_with_subdirs(install_path, scan_dir_for_info)
        .or_else(|| scan_with_subdirs(install_path, scan_dir_for_exe))
}

fn scan_with_subdirs(dir: &Path, scan: impl Fn(&Path) -> Option<String>) -> Option<String> {
    scan(dir).or_else(|| {
        subdirs(dir).find_map(|sub| {
            let exe = scan(&sub.path())?;
            Some(format!("{}/{}", sub.file_name().to_string_lossy(), exe))
        })
    })
}

fn scan_dir_for_info(dir: &Path) -> Option<String> {
    fs_err::read_dir(dir)
        .ok()?
        .flatten()
        .filter(is_info_marker)
        .find_map(|e| parse_info_for_exe(&e.path()))
}

fn parse_info_for_exe(info_path: &Path) -> Option<String> {
    let root = info_path.parent()?;
    let tasks = read_play_tasks(info_path)?;
    let primary = &tasks[primary_task(&tasks)?];
    if task_str(primary, "type") == "URLTask" {
        return None;
    }
    let exe = task_exe(root, primary)?;
    Some(exe.strip_prefix(root).ok()?.to_string_lossy().into_owned())
}

fn find_info_file(install_path: &Path, app_id: &str) -> Option<PathBuf> {
    let info_name = format!("goggame-{}.info", app_id);
    std::iter::once(install_path.to_path_buf())
        .chain(subdirs(install_path).map(|e| e.path()))
        .map(|dir| dir.join(&info_name))
        .find(|p| p.exists())
}

pub fn primary_args(install_path: &Path, app_id: &str) -> Vec<String> {
    find_info_file(install_path, app_id)
        .and_then(|info| read_play_tasks(&info))
        .and_then(|tasks| {
            let primary = &tasks[primary_task(&tasks)?];
            Some(shell_args::split_windows(task_str(primary, "arguments")))
        })
        .unwrap_or_default()
}

pub fn launch_options(install_path: &Path, app_id: &str) -> Vec<LaunchOption> {
    let Some(info) = find_info_file(install_path, app_id) else {
        return Vec::new();
    };
    let root = info.parent().unwrap_or(install_path);
    let Some(tasks) = read_play_tasks(&info) else {
        return Vec::new();
    };
    let primary = primary_task(&tasks);
    tasks
        .iter()
        .enumerate()
        .filter(|&(i, task)| {
            Some(i) != primary
                && is_launchable_task(task)
                && task_str(task, "category") != "document"
                && !task_flag(task, "isHidden")
        })
        .filter_map(|(_, task)| {
            let name = task_str(task, "name");
            let exe = task_exe(root, task)?;
            (!name.is_empty()).then(|| LaunchOption {
                exe: Some(exe),
                working_dir: Some(task_path(root, task, "workingDir")),
                ..LaunchOption::with_args(
                    name.to_string(),
                    shell_args::split_windows(task_str(task, "arguments")),
                )
            })
        })
        .collect()
}

fn read_play_tasks(info_path: &Path) -> Option<Vec<serde_json::Value>> {
    let content = fs_err::read_to_string(info_path).ok()?;
    let mut v: serde_json::Value = serde_json::from_str(&content).ok()?;
    match v.get_mut("playTasks")?.take() {
        serde_json::Value::Array(tasks) => Some(tasks),
        _ => None,
    }
}

fn task_str<'a>(task: &'a serde_json::Value, key: &str) -> &'a str {
    task.get(key).and_then(|v| v.as_str()).unwrap_or("")
}

fn task_flag(task: &serde_json::Value, key: &str) -> bool {
    task.get(key).and_then(|v| v.as_bool()) == Some(true)
}

fn is_file_task(task: &serde_json::Value) -> bool {
    task_str(task, "type") == "FileTask"
}

fn is_launchable_task(task: &serde_json::Value) -> bool {
    is_file_task(task) && fs_util::is_windows_executable(Path::new(task_str(task, "path")))
}

fn primary_task(tasks: &[serde_json::Value]) -> Option<usize> {
    let is_primary = |t: &serde_json::Value| task_flag(t, "isPrimary");
    let find = |pred: &dyn Fn(&serde_json::Value) -> bool| tasks.iter().position(pred);

    find(&|t| is_primary(t) && is_launchable_task(t))
        .or_else(|| find(&|t| is_launchable_task(t) && task_str(t, "category") == "game"))
        .or_else(|| find(&is_launchable_task))
        .or_else(|| find(&is_primary))
        .or_else(|| find(&is_file_task))
        .or((!tasks.is_empty()).then_some(0))
}

fn task_path(root: &Path, task: &serde_json::Value, key: &str) -> PathBuf {
    fs_util::resolve_windows_path(root, task_str(task, key))
}

fn task_exe(root: &Path, task: &serde_json::Value) -> Option<PathBuf> {
    (!task_str(task, "path").is_empty()).then(|| task_path(root, task, "path"))
}

fn scan_dir_for_exe(dir: &Path) -> Option<String> {
    let skip_prefixes = [
        "setup", "install", "unins", "redist", "dxsetup", "vcredist", "directx",
    ];
    fs_err::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_lowercase();
            if !name.ends_with(".exe") {
                return None;
            }
            if skip_prefixes.iter().any(|p| name.starts_with(p)) {
                return None;
            }
            Some(e.file_name().to_string_lossy().to_string())
        })
        .next()
}

fn parse_progress_bytes(line: &str) -> Option<(u64, u64)> {
    let idx = line.find("Progress:")?;
    let (_pct, counts) = line[idx + "Progress:".len()..]
        .trim_start()
        .split_once(' ')?;
    let (written, total) = counts.split_once('/')?;
    let total = total.split(|c: char| !c.is_ascii_digit()).next()?;
    Some((written.parse().ok()?, total.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_and_downloaded_lines_parse_apart() {
        let progress = "[gogdl] [PROGRESS] INFO: = Progress: 68.61 15271662900/22258050474, Running for: 00:01:57, ETA: 00:00:53";
        let downloaded = "[gogdl] [PROGRESS] INFO: = Downloaded: 512.50 MiB, Written: 480.00 MiB";
        assert_eq!(
            parse_progress_bytes(progress),
            Some((15271662900, 22258050474))
        );
        assert_eq!(parse_progress_bytes(downloaded), None);
        assert_eq!(
            size_text::parse_labeled(downloaded, "Downloaded:"),
            Some(537_395_200)
        );
        assert_eq!(size_text::parse_labeled(progress, "Downloaded:"), None);
    }
}
