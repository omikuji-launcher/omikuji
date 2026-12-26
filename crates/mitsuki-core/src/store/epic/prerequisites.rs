use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use anyhow::Result;
use serde::Deserialize;

use super::installed_json;
use crate::i18n::Phrase;
use crate::launch::{ProtonVerb, WineVariant, resolve_prefix, wine_command};
use crate::library::Game;
use crate::store::registry;
use crate::store::setup_marker::SetupMarker;
use crate::{fs_util, notifications, shell_args};

#[derive(Deserialize)]
struct Installed {
    install_path: PathBuf,
    prereq_info: Option<Prerequisite>,
}

#[derive(Deserialize)]
struct Prerequisite {
    path: String,
    args: String,
}

pub fn run_once(game: &Game, wine_exe: &Path, env: &HashMap<String, String>) -> Result<()> {
    let app_id = game.effective_app_id();
    let Some(Installed {
        install_path,
        prereq_info: Some(Prerequisite { path, args }),
    }) = registry::read_as(&installed_json()).remove(app_id)
    else {
        return Ok(());
    };
    if path.is_empty() {
        return Ok(());
    }

    let marker = SetupMarker::new(
        &resolve_prefix(game),
        &format!("epic-prerequisite-{app_id}"),
        format!("{path} {args}"),
    );
    if marker.is_current() {
        return Ok(());
    }

    let installer = fs_util::resolve_windows_path(&install_path, &path);
    if !installer.is_file() {
        anyhow::bail!("{} is missing", installer.display());
    }

    notifications::info(game.metadata.name.clone(), Phrase::PrerequisitesInstalling);
    tracing::info!("running epic prerequisite {} {args}", installer.display());
    let mut cmd = wine_command(
        wine_exe,
        env,
        WineVariant::from_version(&game.wine.version),
        Some(ProtonVerb::WaitForExitAndRun),
        [&installer],
    );
    let status = cmd
        .args(shell_args::split(&args))
        .current_dir(installer.parent().unwrap_or(&install_path))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    if !status.success() {
        tracing::warn!("epic prerequisite for '{app_id}' exited with {status}");
    }
    marker.write()?;
    Ok(())
}
