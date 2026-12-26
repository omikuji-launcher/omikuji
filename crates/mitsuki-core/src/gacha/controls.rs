use anyhow::{Result, anyhow};
use serde::Serialize;

use super::manifest::{LaunchEffect, ManifestOption};
use super::module::{PackKind, PackSet, Target, TargetBuf};
use super::strategies;
use crate::library::{Game, LaunchConfig};

fn pack_control_id(kind: PackKind) -> &'static str {
    match kind {
        PackKind::Voice => "voice_packs",
        PackKind::Texture => "texture_packs",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlKind {
    Toggle,
    Choice,
}

#[derive(Debug, Clone, Serialize)]
pub struct ControlChoice {
    pub id: String,
    pub label: String,
    pub description: String,
    pub available: bool,
    #[serde(skip)]
    pub effect: LaunchEffect,
}

#[derive(Debug, Clone, Serialize)]
pub struct LaunchControl {
    pub id: String,
    pub label: String,
    pub kind: ControlKind,
    pub choices: Vec<ControlChoice>,
    pub selected: Option<String>,
}

impl LaunchControl {
    fn new(id: String, label: String, kind: ControlKind, choices: Vec<ControlChoice>) -> Self {
        Self {
            id,
            label,
            kind,
            choices,
            selected: None,
        }
    }

    fn derive_selected(mut self, launch: &LaunchConfig) -> Self {
        self.selected = self
            .choices
            .iter()
            .find(|c| c.effect.is_applied(launch))
            .map(|c| c.id.clone());
        self
    }

    pub fn select(&self, launch: &mut LaunchConfig, choice: Option<&str>) -> Result<()> {
        let chosen = choice
            .map(|id| {
                self.choices
                    .iter()
                    .find(|c| c.id == id && c.available)
                    .ok_or_else(|| anyhow!("{id} is not an available choice of {}", self.label))
            })
            .transpose()?;
        for c in &self.choices {
            c.effect.strip(launch);
        }
        if let Some(c) = chosen {
            c.effect.apply(launch);
        }
        Ok(())
    }
}

pub fn launch_controls(game: &Game) -> Vec<LaunchControl> {
    let Ok(owned) = TargetBuf::for_game(game) else {
        return Vec::new();
    };
    let target = owned.target();
    pack_controls(game, target)
        .into_iter()
        .chain(
            target
                .edition
                .options
                .iter()
                .filter(|o| !o.required && o.companion.is_none() && !o.effect.is_empty())
                .map(option_toggle),
        )
        .map(|c| c.derive_selected(&game.launch))
        .collect()
}

fn pack_controls(game: &Game, target: Target) -> Vec<LaunchControl> {
    let sets: Vec<PackSet> = strategies::pack_sets(target)
        .into_iter()
        .filter(|set| set.packs.iter().any(|p| !p.effect.is_empty()))
        .collect();
    if sets.is_empty() {
        return Vec::new();
    }
    let installed: Vec<String> = strategies::packs(game)
        .into_iter()
        .flat_map(|group| group.packs)
        .filter(|p| p.installed)
        .map(|p| p.pack.id)
        .collect();
    sets.into_iter()
        .map(|set| pack_control(set, &installed))
        .collect()
}

fn pack_control(set: PackSet, installed: &[String]) -> LaunchControl {
    let choices = set
        .packs
        .into_iter()
        .map(|pack| ControlChoice {
            available: installed.contains(&pack.id),
            id: pack.id,
            label: pack.label,
            description: String::new(),
            effect: pack.effect.into(),
        })
        .collect();
    LaunchControl::new(
        pack_control_id(set.kind).into(),
        "Active pack".into(),
        ControlKind::Choice,
        choices,
    )
}

pub fn active_pack_control(game: &Game, pack: &str) -> Option<LaunchControl> {
    let owned = TargetBuf::for_game(game).ok()?;
    pack_controls(game, owned.target())
        .into_iter()
        .map(|c| c.derive_selected(&game.launch))
        .find(|c| c.selected.as_deref() == Some(pack))
}

pub fn pack_fallback(game: &Game, control: LaunchControl, removing: &str) -> Option<ControlChoice> {
    let owned = TargetBuf::for_game(game).ok()?;
    let defaults: Vec<String> = strategies::pack_sets(owned.target())
        .into_iter()
        .flat_map(|set| set.defaults)
        .collect();
    let (preferred, rest): (Vec<_>, Vec<_>) = control
        .choices
        .into_iter()
        .filter(|c| c.available && c.id != removing)
        .partition(|c| defaults.contains(&c.id));
    preferred.into_iter().chain(rest).next()
}

fn option_toggle(option: &ManifestOption) -> LaunchControl {
    let choice = ControlChoice {
        id: option.id.clone(),
        label: option.label.to_string(),
        description: option.description.to_string(),
        available: true,
        effect: option.effect.clone(),
    };
    LaunchControl::new(
        option.id.clone(),
        option.label.to_string(),
        ControlKind::Toggle,
        vec![choice],
    )
}
