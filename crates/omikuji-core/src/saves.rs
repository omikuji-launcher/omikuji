use std::ffi::OsStr;
use std::fmt;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};

use crate::app_settings::AppSettings;
use crate::components::{self, SettingsKey};
use crate::{cache_dir, saves_dir};

const NOTHING_FOUND: i32 = 2;

const LINUX_ROOTS: [&str; 3] = ["linuxHome", "xdgData", "xdgConfig"];

#[derive(Deserialize)]
struct NoisetteFile {
    root: String,
    size: u64,
    modified: u64,
}

#[derive(Deserialize)]
struct NoisetteGame {
    name: String,
    files: Vec<NoisetteFile>,
    #[serde(default)]
    snapshots: Vec<Snapshot>,
}

#[derive(Serialize, Deserialize)]
pub struct Snapshot {
    pub id: String,
    pub created: String,
    pub files: usize,
    pub size: u64,
}

#[derive(Serialize)]
pub struct SaveEntry {
    pub name: String,
    pub files: usize,
    pub size: u64,
    pub modified: u64,
    pub native: bool,
    pub snapshots: Vec<Snapshot>,
}

impl From<NoisetteGame> for SaveEntry {
    fn from(game: NoisetteGame) -> Self {
        Self {
            native: game
                .files
                .iter()
                .any(|file| LINUX_ROOTS.contains(&file.root.as_str())),
            files: game.files.len(),
            size: game.files.iter().map(|file| file.size).sum(),
            modified: game
                .files
                .iter()
                .map(|file| file.modified)
                .max()
                .unwrap_or_default(),
            name: game.name,
            snapshots: game.snapshots,
        }
    }
}

#[derive(Deserialize)]
pub struct Progress {
    pub game: String,
    pub done: u64,
    pub total: u64,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Level {
    Error,
    Warning,
}

#[derive(Deserialize)]
struct Detail {
    label: String,
    value: String,
}

#[derive(Deserialize)]
struct Report {
    level: Level,
    error: String,
    #[serde(default)]
    details: Vec<Detail>,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.error)?;
        for detail in &self.details {
            write!(f, "\n{}: {}", detail.label, detail.value)?;
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StderrLine {
    Progress(Progress),
    Report(Report),
}

pub enum SaveTarget {
    Prefix(PathBuf),
    Native,
}

impl SaveTarget {
    fn flags(&self) -> Vec<&OsStr> {
        match self {
            Self::Prefix(prefix) => vec![OsStr::new("--prefix"), prefix.as_os_str()],
            Self::Native => vec![OsStr::new("--native")],
        }
    }
}

pub fn list_saves(target: &SaveTarget) -> Result<Vec<SaveEntry>> {
    list(target.flags())
}

pub fn list_backups() -> Result<Vec<SaveEntry>> {
    let dir = saves_dir();
    fs_err::create_dir_all(&dir)?;
    list([OsStr::new("--from"), dir.as_os_str()])
}

pub fn back_up(
    target: &SaveTarget,
    games: &[String],
    on_progress: impl FnMut(Progress),
) -> Result<()> {
    let mut cmd = noisette()?;
    cmd.arg("export")
        .args(target.flags())
        .arg("--out")
        .arg(saves_dir())
        .arg("--keep")
        .arg(snapshots_kept())
        .args(game_flags(games));
    transfer(cmd, on_progress)
}

pub fn restore(
    target: &SaveTarget,
    game: &str,
    snapshot: &str,
    on_progress: impl FnMut(Progress),
) -> Result<()> {
    let mut cmd = noisette()?;
    cmd.arg("import")
        .arg("--from")
        .arg(saves_dir())
        .args(target.flags())
        .args(["--game", game, "--snapshot", snapshot]);
    transfer(cmd, on_progress)
}

fn snapshots_kept() -> String {
    AppSettings::load()
        .behavior
        .snapshots_kept
        .clamp(1, 20)
        .to_string()
}

pub fn forget(games: &[String], snapshot: Option<&str>) -> Result<()> {
    let mut cmd = noisette()?;
    cmd.arg("forget")
        .arg("--from")
        .arg(saves_dir())
        .args(game_flags(games));
    if let Some(id) = snapshot {
        cmd.args(["--snapshot", id]);
    }
    let output = cmd.output()?;
    if !output.status.success() {
        return Err(failure(error_in(&output.stderr), output.status));
    }
    Ok(())
}

fn game_flags(games: &[String]) -> impl Iterator<Item = &str> {
    games.iter().flat_map(|game| ["--game", game.as_str()])
}

fn noisette() -> Result<Command> {
    let bin = components::path_for(SettingsKey::Noisette).context("noisette is not installed")?;
    let mut cmd = Command::new(bin);
    cmd.arg("--cache-dir")
        .arg(cache_dir().join("noisette"))
        .args(["--error-format", "json"]);
    Ok(cmd)
}

fn list<'a>(source: impl IntoIterator<Item = &'a OsStr>) -> Result<Vec<SaveEntry>> {
    let output = noisette()?
        .arg("list")
        .args(source)
        .arg("--json")
        .output()?;
    match output.status.code() {
        Some(0) => {
            let games: Vec<NoisetteGame> =
                serde_json::from_slice(&output.stdout).context("reading noisette output")?;
            Ok(games.into_iter().map(SaveEntry::from).collect())
        }
        Some(NOTHING_FOUND) => Ok(Vec::new()),
        _ => Err(failure(error_in(&output.stderr), output.status)),
    }
}

fn transfer(mut cmd: Command, mut on_progress: impl FnMut(Progress)) -> Result<()> {
    let mut child = cmd
        .args(["--progress", "json"])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut error = None;
    if let Some(stderr) = child.stderr.take() {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            match serde_json::from_str(&line) {
                Ok(StderrLine::Progress(progress)) => on_progress(progress),
                Ok(StderrLine::Report(report)) if report.level == Level::Error => {
                    error = Some(report)
                }
                _ => {}
            }
        }
    }
    let status = child.wait()?;
    if !status.success() {
        return Err(failure(error, status));
    }
    Ok(())
}

fn error_in(stderr: &[u8]) -> Option<Report> {
    String::from_utf8_lossy(stderr)
        .lines()
        .filter_map(|line| serde_json::from_str::<Report>(line).ok())
        .find(|report| report.level == Level::Error)
}

fn failure(report: Option<Report>, status: ExitStatus) -> anyhow::Error {
    match report {
        Some(report) => anyhow!(report.to_string()),
        None => anyhow!("noisette failed ({status})"),
    }
}
