use std::collections::HashMap;
use std::ffi::OsStr;
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::iter;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, SyncSender};
use std::thread;

use fs_err::OpenOptions;

use crate::game_logs;
use crate::launch::{self, ResolvedLaunch};
use crate::library::Game;
use crate::{runners, shell_args};

const BACKLOG_LINES: usize = 4096;

pub(super) fn spawn_writer(game_id: String, log_path: Option<PathBuf>) -> SyncSender<String> {
    let (tx, rx) = mpsc::sync_channel::<String>(BACKLOG_LINES);
    thread::spawn(move || {
        let mut file = log_path
            .as_ref()
            .and_then(|p| OpenOptions::new().create(true).append(true).open(p).ok())
            .map(BufWriter::new);
        while let Ok(first) = rx.recv() {
            let batch: Vec<String> = iter::once(first)
                .chain(rx.try_iter().take(BACKLOG_LINES))
                .collect();
            if let Some(f) = file.as_mut() {
                for line in &batch {
                    let _ = writeln!(f, "{line}");
                }
                let _ = f.flush();
            }
            game_logs::append_lines(&game_id, batch);
        }
    });
    tx
}

// yes pump as in the sexual joke ghaha yeah mature of me
pub(super) fn pump_lines(pipe: impl Read + Send + 'static, tx: SyncSender<String>) {
    thread::spawn(move || {
        for line in BufReader::new(pipe).lines().map_while(|l| l.ok()) {
            let _ = tx.send(line);
        }
    });
}

fn section(title: &str) -> String {
    format!("=== {} ===", title.to_uppercase())
}

fn preamble(env: &HashMap<String, String>) -> Vec<String> {
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let mut lines = vec![
        section(&format!("omikuji {} - {now}", env!("CARGO_PKG_VERSION"))),
        String::new(),
        section("environment"),
    ];
    lines.extend(
        launch::env_overrides(env)
            .into_iter()
            .map(|(k, v)| format!("{k}={v}")),
    );
    lines
}

pub(super) fn command_header(name: &str, cmd: &Command) -> Vec<String> {
    let text = |s: &OsStr| s.to_string_lossy().into_owned();
    let env = cmd
        .get_envs()
        .filter_map(|(k, v)| Some((text(k), text(v?))))
        .collect();
    let command: Vec<String> = iter::once(cmd.get_program())
        .chain(cmd.get_args())
        .map(text)
        .collect();

    let mut lines = preamble(&env);
    lines.extend([
        String::new(),
        section("program"),
        format!("name: {name}"),
        format!("command: {}", command.join(" ")),
        String::new(),
        section("output"),
    ]);
    lines
}

pub(super) fn header(game: &Game, config: &ResolvedLaunch) -> Vec<String> {
    let mut lines = preamble(&config.env);
    lines.extend([
        String::new(),
        section(&format!("game ({})", game.runner.runner_type.as_str())),
        format!("name: {}", game.metadata.name),
        format!("library_id: {}", config.game_id),
    ]);
    if let Some(runner) = wine_runner_label(game) {
        lines.push(format!("runner: {runner}"));
    }
    if game.launches_exe() {
        lines.push(format!("exe: {}", or_none(&config.exe.to_string_lossy())));
    }
    lines.extend([
        format!("args: {}", or_none(&shell_args::join(&config.args))),
        format!("working_dir: {}", config.working_dir.display()),
        format!("command: {}", config.command.join(" ")),
        String::new(),
        section("output"),
    ]);
    lines
}

fn or_none(value: &str) -> &str {
    if value.is_empty() { "(none)" } else { value }
}

fn wine_runner_label(game: &Game) -> Option<String> {
    if !game.uses_wine_prefix() {
        return None;
    }
    let version = &game.wine.version;
    let tag = runners::latest_source(version).and_then(|s| runners::latest_installed_tag(&s));
    Some(tag.map_or_else(|| version.clone(), |tag| format!("{version} ({tag})")))
}
