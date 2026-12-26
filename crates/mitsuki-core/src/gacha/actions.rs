use anyhow::{Context, Result, anyhow};
use serde::Serialize;
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::time::Duration;

use super::manifest::{ActionColor, ManifestCompanion};
use super::module::TargetBuf;
use super::strategies;
use crate::i18n::Phrase;
use crate::launch::{self, companion};
use crate::library::{GAME_ARGS_ARG, Game};
use crate::process::{is_game_running, own_session};
use crate::wine_tools::{is_starting, output_lines, try_start};
use crate::{background, notifications};

const GUARD: &str = "action";
const MESSAGE_PREFIX: &str = "mitsuki:";
const LAST_LINES_WAIT: Duration = Duration::from_millis(500);

#[derive(Debug, Serialize)]
pub struct ActionInfo {
    pub id: String,
    pub label: String,
    pub color: ActionColor,
    pub busy: bool,
}

pub fn list(game: &Game) -> Vec<ActionInfo> {
    let Ok(owned) = TargetBuf::for_game(game) else {
        return Vec::new();
    };
    let actions = &owned.target().edition.actions;
    if actions.is_empty() {
        return Vec::new();
    }
    let game_id = &game.metadata.id;
    let busy = is_starting(game_id, GUARD) || is_game_running(game_id);
    actions
        .iter()
        .map(|(id, action)| ActionInfo {
            id: id.clone(),
            label: action.label.to_string(),
            color: action.color,
            busy,
        })
        .collect()
}

pub fn start(game: Game, id: String) {
    std::thread::spawn(move || {
        if let Err(e) = run(&game, &id) {
            tracing::error!("action {id} for {}: {e:#}", game.metadata.name);
            notifications::error(game.metadata.name, launch::error_text(&e));
        }
    });
}

fn run(game: &Game, id: &str) -> Result<()> {
    let name = &game.metadata.name;
    let owned = TargetBuf::for_game(game)?;
    let action = owned
        .target()
        .edition
        .actions
        .get(id)
        .with_context(|| format!("unknown action {id}"))?;

    let Some(_guard) = try_start(&game.metadata.id, GUARD) else {
        notifications::warning(name.clone(), Phrase::ActionRunning);
        return Ok(());
    };
    if is_game_running(&game.metadata.id) {
        notifications::warning(name.clone(), Phrase::GameBusy);
        return Ok(());
    }

    let exe = fetch(&action.companion)?;
    let args = &action.companion.args;
    let mut game = game.clone();
    if args.iter().any(|a| a == GAME_ARGS_ARG) {
        strategies::launch_params(&game)
            .map_err(|e| anyhow!(e.root_cause().to_string()))?
            .apply_under(&mut game.launch);
    }
    let cmd = companion::standalone_command(&game, &exe, args)?;
    notifications::info(name.clone(), Phrase::ExeRunning.with([&action.label]));

    let (status, message) = wait_for_message(cmd, id)?;
    match message {
        Some(message) if status.success() => notifications::success(name.clone(), message),
        Some(message) => notifications::error(name.clone(), message),
        None if status.success() => {}
        None => notifications::error(name.clone(), Phrase::ToolFailed.with([&action.label])),
    }
    Ok(())
}

fn fetch(companion: &ManifestCompanion) -> Result<PathBuf> {
    let exe = companion.exe_path();
    let wanted = companion.clone();
    let fetched = background::block_on(move || async move { wanted.ensure().await })
        .map_err(|e| anyhow!(e))
        .and_then(|answer| answer);
    match fetched {
        Err(e) if exe.exists() => {
            tracing::warn!("couldn't refresh {}: {e:#}", companion.name);
            Ok(exe)
        }
        fetched => fetched,
    }
}

fn wait_for_message(mut cmd: Command, id: &str) -> Result<(ExitStatus, Option<String>)> {
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    own_session(&mut cmd);

    let mut child = cmd.spawn()?;
    let lines = output_lines(&mut child);
    let status = child.wait()?;
    tracing::info!("action {id} exited with {status}");

    // wineserver can hold the pipes open long after the program is gone
    let mut message = None;
    while let Ok(line) = lines.recv_timeout(LAST_LINES_WAIT) {
        tracing::info!("{id}: {line}");
        if let Some(text) = line.strip_prefix(MESSAGE_PREFIX) {
            message = Some(text.trim().to_string());
        }
    }
    Ok((status, message))
}
