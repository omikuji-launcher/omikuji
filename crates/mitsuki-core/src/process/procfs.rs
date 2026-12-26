use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use fs_err as fs;

use super::GAME_ID_VAR;
use crate::library::Library;

static MARKED_IDS: LazyLock<Mutex<(Option<Instant>, HashSet<String>)>> =
    LazyLock::new(Default::default);
const MARKED_IDS_TTL: Duration = Duration::from_millis(400);

#[cfg(target_os = "linux")]
fn all_pids() -> impl Iterator<Item = u32> {
    fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
}

#[cfg(target_os = "linux")]
pub(crate) fn proc_pids() -> impl Iterator<Item = u32> {
    let my_pid = std::process::id();
    all_pids().filter(move |pid| *pid != my_pid)
}

#[cfg(target_os = "linux")]
pub(crate) fn open_files_under(root: &Path) -> HashSet<PathBuf> {
    all_pids()
        .filter_map(|pid| fs::read_dir(format!("/proc/{pid}/fd")).ok())
        .flatten()
        .flatten()
        .filter_map(|fd| fs::read_link(fd.path()).ok())
        .filter(|target| target.starts_with(root))
        .collect()
}

#[cfg(target_os = "linux")]
pub(super) fn session_pids(sid: u32) -> Vec<u32> {
    proc_pids()
        .filter(|pid| session_of(*pid) == Some(sid))
        .collect()
}

#[cfg(target_os = "linux")]
pub(crate) fn env_var(pid: u32, key: &str) -> Option<String> {
    let environ = fs::read(format!("/proc/{pid}/environ")).ok()?;
    let key = format!("{key}=");
    environ
        .split(|b| *b == 0)
        .find_map(|var| var.strip_prefix(key.as_bytes()))
        .map(|value| String::from_utf8_lossy(value).into_owned())
}

#[cfg(target_os = "linux")]
fn marked_processes() -> Vec<(u32, String)> {
    proc_pids()
        .filter_map(|pid| Some((pid, env_var(pid, GAME_ID_VAR)?)))
        .collect()
}

#[cfg(target_os = "linux")]
pub(super) fn prefix_pids(prefix: &Path) -> Vec<u32> {
    let roots: Vec<PathBuf> = [prefix.to_path_buf(), prefix.join("pfx")]
        .iter()
        .filter_map(|root| fs::canonicalize(root).ok())
        .collect();
    proc_pids()
        .filter(|pid| {
            env_var(*pid, "WINEPREFIX")
                .and_then(|value| fs::canonicalize(value).ok())
                .is_some_and(|value| roots.contains(&value))
        })
        .collect()
}

pub(crate) fn comm(pid: u32) -> Option<String> {
    fs::read_to_string(format!("/proc/{pid}/comm"))
        .ok()
        .map(|comm| comm.trim().to_string())
}

pub(crate) fn holds_files_under(pid: u32, root: &Path) -> bool {
    exe_of(pid).is_some_and(|exe| exe.starts_with(root))
        || fs::read_dir(format!("/proc/{pid}/fd"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|fd| fs::read_link(fd.path()).ok())
            .any(|target| target.starts_with(root))
}

pub(super) fn is_wineserver(pid: u32) -> bool {
    comm(pid).as_deref() == Some("wineserver")
}

pub(super) fn exe_of(pid: u32) -> Option<PathBuf> {
    fs::read_link(format!("/proc/{pid}/exe"))
        .ok()
        .filter(|exe| exe.exists())
}

pub(super) fn marker_pids(game_id: &str) -> Vec<u32> {
    marked_processes()
        .into_iter()
        .filter(|(_, id)| id == game_id)
        .map(|(pid, _)| pid)
        .collect()
}

// i mean the launcher isnt even meant at all outside linux but well, do it now and forget it forever
#[cfg(not(target_os = "linux"))]
pub(super) fn session_pids(_sid: u32) -> Vec<u32> {
    Vec::new()
}

#[cfg(not(target_os = "linux"))]
pub(super) fn marker_pids(_game_id: &str) -> Vec<u32> {
    Vec::new()
}

#[cfg(not(target_os = "linux"))]
fn marked_processes() -> Vec<(u32, String)> {
    Vec::new()
}

#[cfg(not(target_os = "linux"))]
pub(super) fn env_var(_pid: u32, _key: &str) -> Option<String> {
    None
}

#[cfg(not(target_os = "linux"))]
pub(super) fn prefix_pids(_prefix: &Path) -> Vec<u32> {
    Vec::new()
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn open_files_under(_root: &Path) -> HashSet<PathBuf> {
    HashSet::new()
}

// comm can contain spaces and parens so we parse from the last ')' as the reliable field delimiter
fn session_of(pid: u32) -> Option<u32> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rparen = stat.rfind(')')?;
    stat[rparen + 1..].split_whitespace().nth(3)?.parse().ok()
}

fn runs_exe(pid: u32, exe_name: &str) -> bool {
    let Ok(comm) = fs::read_to_string(format!("/proc/{pid}/comm")) else {
        return false;
    };
    let comm = comm.trim().to_lowercase();
    !comm.is_empty() && exe_name.to_lowercase().starts_with(&comm)
}

pub(super) fn running_marked_ids() -> HashSet<String> {
    let Ok(mut cache) = MARKED_IDS.lock() else {
        return HashSet::new();
    };
    if let Some(taken_at) = cache.0
        && taken_at.elapsed() < MARKED_IDS_TTL
    {
        return cache.1.clone();
    }
    let mut by_game: HashMap<String, Vec<u32>> = HashMap::new();
    for (pid, game_id) in marked_processes() {
        by_game.entry(game_id).or_default().push(pid);
    }

    let ids: HashSet<String> = by_game
        .into_iter()
        .filter(|(game_id, pids)| {
            Library::load_game_by_id(game_id)
                .ok()
                .flatten()
                .and_then(|g| {
                    g.metadata
                        .exe
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                })
                .is_some_and(|exe| pids.iter().any(|pid| runs_exe(*pid, &exe)))
        })
        .map(|(game_id, _)| game_id)
        .collect();
    *cache = (Some(Instant::now()), ids.clone());
    ids
}

pub(super) fn session_has_live_process(sid: u32) -> bool {
    !session_pids(sid).is_empty()
}
