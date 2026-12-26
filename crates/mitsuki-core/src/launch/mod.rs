use anyhow::Result;
use std::path::PathBuf;

use crate::fs_util::is_executable;
use crate::gacha::{remote, strategies};
use crate::i18n::{Phrase, Text};
use crate::library::{Game, RunnerType, SourceKind};
use crate::store::cloud_saves;
use crate::template_vars::TemplateVars;

mod assemble;
mod command;
pub mod companion;
mod env;
pub mod options;
mod prefix;
mod wine;

pub use assemble::ResolvedLaunch;
pub use command::wine_command;
pub use env::{
    EnvPurpose, build_env, env_overrides, format_env_as_shell, proton_app_id, set_theme_colors,
};
pub use prefix::{
    effective_prefix, prefix_path_for, prepare_epic_prefix, resolve_prefix, wineserver_alive,
};
pub use wine::{
    ProtonVerb, WineVariant, find_umu_run, missing_component, resolve_wine_exe, umu_system_path,
};

use assemble::assemble_launch;

#[derive(Debug)]
pub struct ComponentMissing {
    pub name: String,
}

impl std::fmt::Display for ComponentMissing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.text().fmt(f)
    }
}

impl std::error::Error for ComponentMissing {}

impl ComponentMissing {
    fn text(&self) -> Text {
        Phrase::ComponentMissing.with([&self.name])
    }
}

#[derive(Debug)]
pub struct StoreSignedOut {
    pub store: String,
}

impl std::fmt::Display for StoreSignedOut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.text().fmt(f)
    }
}

impl std::error::Error for StoreSignedOut {}

impl StoreSignedOut {
    fn text(&self) -> Text {
        Phrase::StoreSignedOut.with([&self.store])
    }
}

#[derive(Debug, Clone)]
pub struct SaveConflict {
    pub game_id: String,
    pub store_option: String,
    pub local: i64,
    pub cloud: i64,
}

impl std::fmt::Display for SaveConflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.text().fmt(f)
    }
}

impl std::error::Error for SaveConflict {}

impl SaveConflict {
    fn text(&self) -> Text {
        Phrase::SaveConflict.into()
    }
}

pub fn error_text(e: &anyhow::Error) -> Text {
    if let Some(missing) = e.downcast_ref::<ComponentMissing>() {
        missing.text()
    } else if let Some(signed_out) = e.downcast_ref::<StoreSignedOut>() {
        signed_out.text()
    } else if let Some(conflict) = e.downcast_ref::<SaveConflict>() {
        conflict.text()
    } else if let Some(text) = e.downcast_ref::<Text>() {
        text.clone()
    } else {
        e.to_string().into()
    }
}

pub fn prepare_launch(game: &Game) -> Result<ResolvedLaunch> {
    let mut game = options::applied(game).into_owned();
    if game.source.kind == SourceKind::Gacha {
        remote::wait_for_refresh();
        let name = &game.metadata.name;
        if let Err(e) = strategies::refresh_companion(&game) {
            tracing::warn!("companion refresh for {name}: {e:#}");
        }
        match strategies::launch_params(&game) {
            Ok(params) => params.apply_under(&mut game.launch),
            Err(e) => tracing::warn!("launch params for {name}: {e:#}"),
        }
    }
    let game = &game;
    let config = assemble_launch(game, EnvPurpose::Session)?;
    reject_slop_env(&config)?;
    run_pre_launch_script(game, &config);
    validate_exe(game)?;
    cloud_saves::before_launch(game)?;
    Ok(config)
}

pub fn build_launch(game: &Game) -> Result<ResolvedLaunch> {
    build_launch_as(game, EnvPurpose::Session)
}

pub fn build_launch_as(game: &Game, purpose: EnvPurpose) -> Result<ResolvedLaunch> {
    let game = &options::applied(game);
    validate_exe(game)?;
    let config = assemble_launch(game, purpose)?;
    reject_slop_env(&config)?;
    Ok(config)
}

fn reject_slop_env(config: &ResolvedLaunch) -> Result<()> {
    if config.env.contains_key("WINE_CANONICAL_HOLE") {
        anyhow::bail!(
            "WINE_CANONICAL_HOLE detected in the launch environment. bro remove this shit pls. this variable is not real, wine has no canonical hole, and whatever slop config it came from probably broke other things too :xdd:"
        );
    }
    Ok(())
}

fn run_pre_launch_script(game: &Game, config: &ResolvedLaunch) {
    let script = &TemplateVars::for_game(game).expand(&game.launch.pre_launch_script);
    if script.is_empty() {
        return;
    }
    tracing::info!("running pre-launch script: {}", script);
    let cwd = if config.working_dir.exists() {
        config.working_dir.clone()
    } else {
        dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
    };
    let status = std::process::Command::new("sh")
        .arg("-c")
        .arg(script.as_str())
        .current_dir(&cwd)
        .envs(&config.env)
        .status();
    match status {
        Ok(s) if !s.success() => tracing::warn!("pre-launch script exited with: {}", s),
        Err(e) => tracing::error!("pre-launch script failed: {}", e),
        _ => {}
    }
}

pub fn precheck_exe(game: &Game) -> Result<()> {
    if game.launch.pre_launch_script.is_empty() {
        validate_exe(game)
    } else {
        Ok(())
    }
}

pub fn validate_exe(game: &Game) -> Result<()> {
    let exe = &game.metadata.exe;
    match game.runner.runner_type {
        RunnerType::Steam | RunnerType::Flatpak => Ok(()),
        RunnerType::Native => {
            if exe.as_os_str().is_empty() {
                anyhow::bail!(Text::from(Phrase::NativeExeUnset));
            }
            if !exe.exists() {
                anyhow::bail!(Phrase::ExeMissing.with([exe.display()]));
            }
            if !is_executable(exe) {
                anyhow::bail!(Phrase::ExeNotExecutable.with([exe.display()]));
            }
            Ok(())
        }
        RunnerType::Wine if game.is_epic() => Ok(()),
        RunnerType::Wine => {
            if exe.as_os_str().is_empty() {
                if game.launch.args.is_empty() {
                    anyhow::bail!(Text::from(Phrase::ExeUnset));
                }
                return Ok(());
            }
            if !exe.exists() {
                anyhow::bail!(Phrase::ExeMissing.with([exe.display()]));
            }
            Ok(())
        }
    }
}
