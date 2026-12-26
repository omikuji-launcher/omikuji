use crate::config_root;
use crate::desktop;
use crate::fs_util::{self, walk};
use crate::packaging::{Packaging, in_flatpak};
use crate::process::procfs;
use crate::store::steam::{local as steam_local, shortcuts};
use fs_err as fs;
use fs_err::os::unix::fs::symlink;
use serde::Serialize;
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs::FileType;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

const OLD: &str = "omikuji";
const NEW: &str = "mitsuki";
const OLD_APP_ID: &str = "io.github.reakjra.omikuji";
const NEW_APP_ID: &str = "io.github.reakjra.mitsuki";
const OLD_ROOT_VAR: &str = "OMIKUJI_ROOT";
const OLD_GAME_ID_VAR: &str = "OMIKUJI_GAME_ID";
const OLD_PATCH_MARKER: &str = "# omikuji-proton-monkey-patch";
const LAUNCH_FLAG: &str = "--notify-gui";
const TEXT_EXTENSIONS: [&str; 5] = ["toml", "json", "ini", "cfg", "conf"];
// the last three belong to the gacha modules
const GAME_FOLDER_NAMES: [(&str, &str); 5] = [
    (".omikuji-dl-", ".mitsuki-dl-"),
    (".omikuji-update-", ".mitsuki-update-"),
    (".omikuji-version", ".mitsuki-version"),
    (".omikuji-packs", ".mitsuki-packs"),
    (".omikuji-patch", ".mitsuki-patch"),
];
const REPO_HOSTS: [&str; 2] = ["https://github.com", "https://raw.githubusercontent.com"];
const OLD_REPO_OWNERS: [&str; 2] = ["reakjra", "omikuji-launcher"];
const NEW_REPO_OWNER: &str = "mitsuki-launcher";
const REPO_SUFFIXES: [&str; 4] = ["", "-assets", "-scripts", "-companions"];
const LIBRARY_COMMENT: (&str, &str) = (
    "# this section is used by omikuji to",
    "# this section is used by Mitsuki to",
);
const NIX_STORE: &str = "/nix/store";
const REMOVABLE_MOUNTS: [&str; 3] = ["/run/media", "/media", "/mnt"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pending {
    Fresh,
    Unfinished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum Blocker {
    InUse(String),
    SteamRunning,
    TargetExists(PathBuf),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Folders,
    Settings,
    Prefixes,
    Desktop,
    Steam,
    Cleanup,
}

#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub left: Vec<String>,
}

impl Report {
    fn note(&mut self, what: &Path, result: io::Result<()>) {
        if let Err(e) = result {
            let (what, error) = (what.display().to_string(), e.to_string());
            let line = if error.contains(&what) {
                error
            } else {
                format!("{what}: {error}")
            };
            tracing::error!("migration: {line}");
            self.left.push(line);
        }
    }
}

struct Root {
    old: PathBuf,
    new: PathBuf,
}

impl Root {
    fn in_dir(base: Option<PathBuf>) -> Option<Self> {
        base.map(|base| Self {
            old: base.join(OLD),
            new: base.join(NEW),
        })
    }
}

fn is_real_dir(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|meta| meta.is_dir())
}

fn is_link_to(path: &Path, target: &Path) -> bool {
    fs::read_link(path).is_ok_and(|to| to == target)
}

fn is_nix_link(path: &Path) -> bool {
    fs::read_link(path).is_ok_and(|to| to.starts_with(NIX_STORE))
}

// home manager links its files into the new folder before the first launch
fn holds_only_nix_links(dir: &Path) -> bool {
    walk(dir).all(|entry| is_real_dir(&entry.path()) || is_nix_link(&entry.path()))
}

fn data_root() -> Option<Root> {
    Root::in_dir(dirs::data_dir())
}

fn roots() -> Vec<Root> {
    [
        dirs::data_dir(),
        dirs::config_dir(),
        dirs::cache_dir(),
        dirs::state_dir(),
    ]
    .into_iter()
    .filter_map(Root::in_dir)
    .collect()
}

pub fn pending() -> Option<Pending> {
    let root = data_root()?;
    if is_real_dir(&root.old) {
        Some(Pending::Fresh)
    } else if is_link_to(&root.old, &root.new) {
        Some(Pending::Unfinished)
    } else {
        None
    }
}

// a retry can wait for the next launch once every folder is already in its new place
pub fn folders_moved() -> bool {
    roots().iter().all(|root| !is_real_dir(&root.old))
}

pub fn old_root_var() -> Option<String> {
    std::env::var(OLD_ROOT_VAR).ok().filter(|v| !v.is_empty())
}

// settings write fresh defaults when they find none so they have to read the old ones until we restart
pub fn read_old_config() {
    let Some(data) = data_root() else { return };
    let dir = old_root_var().map(|dir| expand(&dir)).unwrap_or_else(|| {
        dirs::config_dir()
            .map(|dir| dir.join(OLD))
            .filter(|dir| dir.join(config_root::SETTINGS_FILE).exists())
            .unwrap_or(data.old)
    });
    unsafe { std::env::set_var(config_root::ROOT_VAR, dir) };
}

pub fn blockers() -> Vec<Blocker> {
    let mut out: Vec<Blocker> = data_root()
        .into_iter()
        .filter(|root| {
            is_real_dir(&root.old) && root.new.exists() && !holds_only_nix_links(&root.new)
        })
        .map(|root| Blocker::TargetExists(root.new))
        .collect();

    let used_dirs: Vec<PathBuf> = data_root()
        .into_iter()
        .filter_map(|root| fs::canonicalize(root.old).ok())
        .collect();
    let users: BTreeSet<String> = procfs::proc_pids()
        .filter(|pid| {
            procfs::env_var(*pid, OLD_GAME_ID_VAR).is_some()
                || procfs::comm(*pid).as_deref() == Some(OLD)
                || used_dirs
                    .iter()
                    .any(|dir| procfs::holds_files_under(*pid, dir))
        })
        .filter_map(procfs::comm)
        .collect();
    out.extend(users.into_iter().map(Blocker::InUse));
    if in_flatpak() && runs_on_host(OLD) {
        out.push(Blocker::InUse(OLD.into()));
    }

    if steam_needs_closing() && runs_on_host("steam") {
        out.push(Blocker::SteamRunning);
    }
    out
}

fn runs_on_host(name: &str) -> bool {
    if in_flatpak() {
        return Command::new("flatpak-spawn")
            .args(["--host", "pgrep", "-x", name])
            .output()
            .is_ok_and(|out| out.status.success());
    }
    procfs::proc_pids().any(|pid| procfs::comm(pid).as_deref() == Some(name))
}

fn steam_needs_closing() -> bool {
    shortcut_files()
        .iter()
        .any(|path| fs::read(path).is_ok_and(|bytes| contains(&bytes, OLD.as_bytes())))
}

fn shortcut_files() -> Vec<PathBuf> {
    steam_local::find_steam_dir()
        .into_iter()
        .flat_map(|dir| fs_util::subdirs(&dir.join("userdata")).collect::<Vec<_>>())
        .map(|user| user.join("config/shortcuts.vdf"))
        .filter(|path| path.is_file())
        .collect()
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

struct PathRewriter {
    pairs: Vec<(Vec<u8>, Vec<u8>)>,
}

impl PathRewriter {
    fn new(roots: &[Root]) -> Self {
        let home = dirs::home_dir().unwrap_or_default();
        let mut pairs = Vec::new();
        // flatpak already moved its folder but the paths saved in there still have the old id
        let flatpak = in_flatpak()
            .then(|| home.join(".var/app"))
            .map(|apps| Root {
                old: apps.join(OLD_APP_ID),
                new: apps.join(NEW_APP_ID),
            });
        for root in flatpak.iter().chain(roots) {
            let (old, new) = (root.old.to_string_lossy(), root.new.to_string_lossy());
            pairs.push((old.clone().into_owned(), new.clone().into_owned()));
            // wine maps the home folder to more than one drive letter
            if let (Ok(old), Ok(new)) = (root.old.strip_prefix(&home), root.new.strip_prefix(&home))
            {
                let (old, new) = (old.to_string_lossy(), new.to_string_lossy());
                let wine = |path: &str| format!("\\\\{}", path.replace('/', "\\\\"));
                pairs.push((wine(&old), wine(&new)));
                pairs.push((format!("~/{old}"), format!("~/{new}")));
                pairs.push((format!("$HOME/{old}"), format!("$HOME/{new}")));
            }
        }
        Self {
            pairs: pairs
                .into_iter()
                .map(|(old, new)| (old.into_bytes(), new.into_bytes()))
                .collect(),
        }
    }

    fn with_repo_urls(mut self) -> Self {
        for host in REPO_HOSTS {
            for owner in OLD_REPO_OWNERS {
                for suffix in REPO_SUFFIXES {
                    self.pairs.push((
                        format!("{host}/{owner}/{OLD}{suffix}").into_bytes(),
                        format!("{host}/{NEW_REPO_OWNER}/{NEW}{suffix}").into_bytes(),
                    ));
                }
            }
        }
        self
    }

    fn with_library_comment(mut self) -> Self {
        let (old, new) = LIBRARY_COMMENT;
        self.pairs.push((old.into(), new.into()));
        self
    }

    fn rewrite(&self, bytes: &[u8]) -> Option<Vec<u8>> {
        let mut out = bytes.to_vec();
        for (old, new) in &self.pairs {
            if contains(&out, old) {
                out = replace_whole(&out, old, new);
            }
        }
        (out != bytes).then_some(out)
    }

    fn rewrite_path(&self, path: &Path) -> Option<PathBuf> {
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        self.rewrite(path.as_os_str().as_bytes())
            .map(|bytes| PathBuf::from(std::ffi::OsString::from_vec(bytes)))
    }

    fn file(&self, path: &Path) -> io::Result<()> {
        edit_file(path, |bytes| self.rewrite(bytes))
    }

    fn link(&self, path: &Path) -> io::Result<()> {
        match self.rewrite_path(&fs::read_link(path)?) {
            Some(target) => fs_util::replace_via_tmp(path, |tmp| symlink(&target, tmp)),
            None => Ok(()),
        }
    }
}

// a folder called omikuji-backup next to ours is not ours
fn replace_whole(bytes: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some(at) = rest.windows(old.len()).position(|w| w == old) {
        let (before, tail) = rest.split_at(at);
        let after = &tail[old.len()..];
        let ends = after
            .first()
            .is_none_or(|b| !b.is_ascii_alphanumeric() && !b"-_.".contains(b));
        out.extend_from_slice(before);
        out.extend_from_slice(if ends { new } else { old });
        rest = after;
    }
    out.extend_from_slice(rest);
    out
}

fn edit_file(path: &Path, edit: impl Fn(&[u8]) -> Option<Vec<u8>>) -> io::Result<()> {
    let real = fs::canonicalize(path)?;
    let Some(body) = edit(&fs::read(&real)?) else {
        return Ok(());
    };
    let permissions = fs::metadata(&real)?.permissions();
    fs_util::replace_via_tmp(&real, |tmp| {
        fs::write(tmp, &body)?;
        fs::set_permissions(tmp, permissions.clone())
    })
}

fn renamed(path: &Path, old_start: &str, new_start: &str) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?.strip_prefix(old_start)?;
    Some(path.with_file_name(format!("{new_start}{name}")))
}

fn rename_start(path: &Path, old_start: &str, new_start: &str) -> io::Result<PathBuf> {
    match renamed(path, old_start, new_start) {
        Some(to) if !to.exists() => {
            fs::rename(path, &to)?;
            Ok(to)
        }
        _ => Ok(path.to_path_buf()),
    }
}

fn move_root(root: &Root) -> io::Result<()> {
    if !is_real_dir(&root.old) {
        return Ok(());
    }
    // our own window keeps writing to the new cache folder while this runs
    if root.new.exists() && dirs::cache_dir().is_some_and(|dir| root.new.starts_with(dir)) {
        fs::remove_dir_all(&root.old)?;
        return symlink(&root.new, &root.old);
    }
    if root.new.exists() {
        move_into(&root.new, &root.old)?;
    }
    fs::rename(&root.old, &root.new)?;
    symlink(&root.new, &root.old)
}

// filling the old folder first keeps the real move a single rename that can't stop halfway
fn move_into(from: &Path, to: &Path) -> io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (path, target) = (entry.path(), to.join(entry.file_name()));
        if target.symlink_metadata().is_err() {
            fs::rename(&path, &target)?;
        } else if is_real_dir(&path) && is_real_dir(&target) {
            move_into(&path, &target)?;
        } else if is_nix_link(&path) && is_nix_link(&target) {
            fs::rename(&path, &target)?;
        } else {
            let mut backup = target.into_os_string();
            backup.push(".bak");
            fs::rename(&path, backup)?;
        }
    }
    fs::remove_dir(from)
}

pub fn run(on_step: impl Fn(Step)) -> Report {
    let mut report = Report::default();
    let roots = roots();
    let rewriter = PathRewriter::new(&roots);

    on_step(Step::Folders);
    for root in &roots {
        report.note(&root.old, move_root(root));
    }
    if let Some(config) = dirs::config_dir() {
        let (old, new) = (config.join("omikujirc"), config.join("mitsukirc"));
        if old.exists() && !new.exists() {
            report.note(&old, fs::rename(&old, new));
        }
    }
    if !report.left.is_empty() {
        return report;
    }

    on_step(Step::Settings);
    let own_files = PathRewriter::new(&roots)
        .with_repo_urls()
        .with_library_comment();
    for root in &roots {
        rewrite_own_files(&root.new, &own_files, &mut report);
    }
    let paths = known_paths();
    rename_hidden_leftovers(&paths, &mut report);

    on_step(Step::Prefixes);
    for prefix in prefixes(&paths, &mut report) {
        fix_prefix(&prefix, &rewriter, &mut report);
    }

    on_step(Step::Desktop);
    fix_desktop(&rewriter, &mut report);

    on_step(Step::Steam);
    fix_steam(&rewriter, &mut report);

    on_step(Step::Cleanup);
    if report.left.is_empty() {
        for root in &roots {
            if is_link_to(&root.old, &root.new) {
                report.note(&root.old, fs::remove_file(&root.old));
            }
        }
    }
    report
}

fn rewrite_own_files(root: &Path, rewriter: &PathRewriter, report: &mut Report) {
    for (path, kind) in walk_skipping(root, &root.join("prefixes"), report) {
        let name = path.file_name().unwrap_or_default();
        if kind.is_symlink() {
            report.note(&path, rewriter.link(&path));
        } else if name == ".omikuji.json" {
            report.note(&path, rename_start(&path, ".omikuji", ".mitsuki").map(drop));
        } else if name == "user_settings.py" {
            report.note(&path, drop_old_patch(&path));
        } else if kind.is_file()
            && path
                .extension()
                .and_then(OsStr::to_str)
                .is_some_and(|ext| TEXT_EXTENSIONS.contains(&ext))
        {
            report.note(&path, rewriter.file(&path));
        }
    }
}

// a DirEntry keeps its folder open so holding on to them runs out of file descriptors
fn walk_skipping(root: &Path, skip: &Path, report: &mut Report) -> Vec<(PathBuf, FileType)> {
    let mut out = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => {
                report.note(&dir, Err(e));
                continue;
            }
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() && path != skip {
                pending.push(path.clone());
            }
            out.push((path, kind));
        }
    }
    out
}

// the new version writes its own copy on the next launch and would take this one for the user's
fn drop_old_patch(path: &Path) -> io::Result<()> {
    if fs::read(path)?.starts_with(OLD_PATCH_MARKER.as_bytes()) {
        fs::remove_file(path)?;
    }
    Ok(())
}

#[derive(Default)]
struct KnownPaths {
    prefixes_dir: PathBuf,
    prefixes: BTreeSet<PathBuf>,
    games: BTreeSet<PathBuf>,
}

fn expand(path: &str) -> PathBuf {
    PathBuf::from(shellexpand::tilde(path).as_ref())
}

fn collect_strings(value: &toml::Value, key: &str, out: &mut impl FnMut(&str, &str)) {
    match value {
        toml::Value::String(s) => out(key, s),
        toml::Value::Array(items) => items.iter().for_each(|v| collect_strings(v, key, out)),
        toml::Value::Table(table) => table.iter().for_each(|(k, v)| collect_strings(v, k, out)),
        _ => {}
    }
}

fn read_toml(path: &Path) -> Option<toml::Value> {
    toml::from_str(&fs::read_to_string(path).ok()?).ok()
}

// settings::get() would cache the old folders for the rest of the process
fn known_paths() -> KnownPaths {
    let Some(data) = data_root().map(|root| root.new) else {
        return KnownPaths::default();
    };
    let settings = dirs::config_dir()
        .map(|dir| dir.join(NEW))
        .into_iter()
        .chain([data.clone()])
        .find_map(|dir| read_toml(&dir.join("settings.toml")));
    let configured = |key: &str, fallback: &str| {
        settings
            .as_ref()
            .and_then(|s| s.get("paths")?.get(key)?.as_str())
            .map(expand)
            .unwrap_or_else(|| data.join(fallback))
    };

    let mut known = KnownPaths {
        prefixes_dir: configured("prefixes_dir", "prefixes"),
        ..Default::default()
    };
    let library = configured("library_dir", "library");
    for file in fs::read_dir(library).into_iter().flatten().flatten() {
        let Some(game) = read_toml(&file.path()) else {
            continue;
        };
        collect_strings(&game, "", &mut |key, value| {
            let path = expand(value);
            if !path.is_absolute() {
                return;
            }
            if key == "prefix" {
                known.prefixes.insert(path);
            } else {
                known.games.insert(path);
            }
        });
    }
    let queue = configured("cache_dir", "cache").join("downloads/queue.json");
    if let Some(entries) = fs::read(queue)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Vec<serde_json::Value>>(&bytes).ok())
    {
        for key in ["install_path", "temp_dir"] {
            known.games.extend(
                entries
                    .iter()
                    .filter_map(|e| Some(expand(e.get(key)?.as_str()?))),
            );
        }
    }
    known
}

// staged updates and paused downloads live in hidden folders beside the game
fn rename_hidden_leftovers(paths: &KnownPaths, report: &mut Report) {
    for path in &paths.games {
        if let Err(e) = fs::symlink_metadata(path)
            && on_missing_drive(path)
        {
            report.note(path, Err(e));
        }
    }
    let dirs: BTreeSet<&Path> = paths
        .games
        .iter()
        .flat_map(|path| path.ancestors())
        .filter(|dir| dir.parent().is_some())
        .collect();
    for dir in dirs {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let Some((old, new)) = GAME_FOLDER_NAMES
                .into_iter()
                .find(|(old, new)| renamed(&path, old, new).is_some())
            else {
                continue;
            };
            match rename_start(&path, old, new) {
                Ok(moved) => rename_part_files(&moved, report),
                Err(e) => report.note(&path, Err(e)),
            }
        }
    }
}

fn rename_part_files(dir: &Path, report: &mut Report) {
    let parts: Vec<PathBuf> = walk(dir)
        .map(|entry| entry.path())
        .filter(|path| path.extension() == Some(OsStr::new("omikuji-parts")))
        .collect();
    for path in parts {
        report.note(
            &path,
            fs::rename(&path, path.with_extension("mitsuki-parts")),
        );
    }
}

fn on_missing_drive(path: &Path) -> bool {
    REMOVABLE_MOUNTS.iter().any(|mount| path.starts_with(mount))
        && path
            .ancestors()
            .find(|dir| dir.exists())
            .is_some_and(|dir| {
                REMOVABLE_MOUNTS
                    .iter()
                    .any(|mount| Path::new(mount).starts_with(dir))
                    || fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_none())
                    || dir.parent().is_some_and(|up| up == Path::new("/run/media"))
            })
}

fn prefixes(paths: &KnownPaths, report: &mut Report) -> BTreeSet<PathBuf> {
    let steam = steam_local::get_steamapps_dirs()
        .into_iter()
        .flat_map(|dir| fs_util::subdirs(&dir.join("compatdata")).collect::<Vec<_>>());
    let listed = paths.prefixes.iter().cloned();
    let mut out = BTreeSet::new();
    for prefix in fs_util::subdirs(&paths.prefixes_dir)
        .chain(steam)
        .chain(listed)
    {
        match fs::canonicalize(&prefix) {
            Ok(real) => {
                out.insert(real);
            }
            Err(e) if on_missing_drive(&prefix) => report.note(&prefix, Err(e)),
            Err(_) => {}
        }
    }
    out
}

fn fix_prefix(prefix: &Path, rewriter: &PathRewriter, report: &mut Report) {
    // umu makes pfx a link to its own parent
    let inner = prefix.join("pfx");
    let wine = if is_real_dir(&inner) {
        inner.as_path()
    } else {
        prefix
    };

    let links: Vec<PathBuf> = walk(&wine.join("drive_c"))
        .chain(walk(&wine.join("dosdevices")))
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_symlink()))
        .map(|entry| entry.path())
        .collect();
    for link in links {
        report.note(&link, rewriter.link(&link));
    }
    for shortcut in walk(&wine.join("drive_c/proton_shortcuts")).map(|entry| entry.path()) {
        if shortcut.extension() == Some(OsStr::new("desktop")) {
            report.note(&shortcut, rewriter.file(&shortcut));
        }
    }

    for dir in BTreeSet::from([prefix, wine]) {
        for name in ["config_info", "system.reg", "user.reg", "userdef.reg"] {
            let file = dir.join(name);
            if file.is_file() {
                report.note(&file, rewriter.file(&file));
            }
        }
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            report.note(
                &path,
                rename_start(&path, ".omikuji-", ".mitsuki-").map(drop),
            );
        }
    }
}

// everything we ever wrote ends in `run <id> --notify-gui` whatever the packaging put in front
fn relaunch_command(command: &str) -> Option<String> {
    if !command.contains(LAUNCH_FLAG) {
        return None;
    }
    let tail = &command[command.rfind(" run ")? + 1..];
    Some(format!(
        "{} {tail}",
        Packaging::detect().host_invocation().join(" ")
    ))
}

fn rewrite_desktop_entry(bytes: &[u8]) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(bytes).ok()?;
    let out: String = text
        .split_inclusive('\n')
        .map(|line| {
            let Some(command) = line.strip_prefix("Exec=") else {
                return line.replace(OLD_APP_ID, NEW_APP_ID);
            };
            match relaunch_command(command.trim_end()) {
                Some(command) => format!("Exec={command}\n"),
                None => line
                    .replace(OLD_APP_ID, NEW_APP_ID)
                    .replacen("Exec=omikuji ", "Exec=mitsuki ", 1)
                    .replacen("Exec=/usr/bin/omikuji ", "Exec=/usr/bin/mitsuki ", 1),
            }
        })
        .collect();
    (out != text).then(|| out.into_bytes())
}

fn relink_app_entry(path: &Path) -> io::Result<()> {
    let target = fs::read_link(path)?;
    let Some(target) = renamed(&target, OLD_APP_ID, NEW_APP_ID).filter(|new| new.exists()) else {
        return Ok(());
    };
    let link = renamed(path, OLD_APP_ID, NEW_APP_ID).unwrap_or_else(|| path.to_path_buf());
    fs_util::replace_via_tmp(&link, |tmp| symlink(&target, tmp))?;
    if link != path {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn fix_desktop(rewriter: &PathRewriter, report: &mut Report) {
    let applications = desktop::applications_dir();
    let config = desktop::host_config_dir();
    let folders = [
        Some(applications.clone()),
        Some(desktop::desktop_dir()),
        Some(config.join("autostart")),
    ];
    for path in folders.iter().flatten().flat_map(|dir| {
        fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
    }) {
        if path.extension() != Some(OsStr::new("desktop")) {
            continue;
        }
        if path.is_symlink() {
            report.note(&path, relink_app_entry(&path));
            continue;
        }
        let edited = edit_file(&path, |bytes| {
            let paths = rewriter.rewrite(bytes);
            rewrite_desktop_entry(paths.as_deref().unwrap_or(bytes)).or(paths)
        })
        .and_then(|()| rename_start(&path, "omikuji.", "mitsuki.").map(drop));
        report.note(&path, edited);
    }

    for list in [
        config.join("mimeapps.list"),
        applications.join("mimeapps.list"),
    ] {
        if list.is_file() {
            let edited = edit_file(&list, |bytes| {
                contains(bytes, OLD_APP_ID.as_bytes())
                    .then(|| replace_all(bytes, OLD_APP_ID.as_bytes(), NEW_APP_ID.as_bytes()))
            });
            report.note(&list, edited);
        }
    }

    for entry in fs::read_dir(desktop::icons_dir())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_symlink())
    {
        report.note(&entry.path(), rewriter.link(&entry.path()));
    }
}

fn replace_all(bytes: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some(at) = rest.windows(old.len()).position(|w| w == old) {
        out.extend_from_slice(&rest[..at]);
        out.extend_from_slice(new);
        rest = &rest[at + old.len()..];
    }
    out.extend_from_slice(rest);
    out
}

fn fix_steam(rewriter: &PathRewriter, report: &mut Report) {
    for tool in steam_local::iter_compat_tools_dirs()
        .into_iter()
        .flat_map(|dir| fs::read_dir(dir).into_iter().flatten().flatten())
        .map(|entry| entry.path())
    {
        if tool.is_symlink() {
            report.note(&tool, rewriter.link(&tool));
        } else if tool.join("user_settings.py").is_file() {
            report.note(&tool, drop_old_patch(&tool.join("user_settings.py")));
        }
    }
    for path in shortcut_files() {
        let edited = shortcuts::rewrite_launchers(&path, |icon| {
            rewriter
                .rewrite(icon.as_bytes())
                .and_then(|bytes| String::from_utf8(bytes).ok())
        });
        report.note(&path, edited.map_err(io::Error::other));
    }
}
