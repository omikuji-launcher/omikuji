//! Optional parts of a game the user picks, like voice languages or texture qualities.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

use crate::plan::TextFile;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackKind {
    /// Voice packs and any number of them can be installed.
    Voice,
    /// Texture packs and exactly one of them is picked.
    Texture,
}

impl PackKind {
    /// Whether the user picks exactly one pack.
    pub fn is_single(self) -> bool {
        self == Self::Texture
    }
}

/// The packs of one kind.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackSet {
    pub kind: PackKind,
    /// Installing one of these packs replaces the one on disk.
    /// Mitsuki never removes them on their own.
    #[serde(default)]
    pub exclusive: bool,
    /// The pack ids picked when the user picks none.
    #[serde(default)]
    pub defaults: Vec<String>,
    pub packs: Vec<Pack>,
}

impl PackSet {
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.packs.iter().map(|pack| pack.id.as_str())
    }

    pub fn find(&self, id: &str) -> Option<&Pack> {
        self.packs.iter().find(|pack| pack.id == id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pack {
    pub id: String,
    /// The name shown to the user.
    pub label: String,
    /// A short tag for tight spots in the UI, like `EN`.
    #[serde(default)]
    pub short: String,
    /// Launch changes for the game while this pack is the active one.
    #[serde(default)]
    pub effect: Effect,
}

/// Launch arguments and environment variables a pack or a launch adds to the game.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: IndexMap<String, String>,
}

impl Effect {
    pub fn is_empty(&self) -> bool {
        self.args.is_empty() && self.env.is_empty()
    }
}

/// Where a pack lives in the game folder.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PackFiles {
    pub id: String,
    /// Updates and repairs include the pack while this is on.
    pub installed: bool,
    /// The pack isn't [`installed`](Self::installed) but the game downloaded it on its own.
    /// Mitsuki shows it and can remove it while updates and repairs leave it to the game.
    #[serde(default)]
    pub downloaded_by_game: bool,
    /// Files and folders of the pack relative to the game folder.
    /// Mitsuki counts them for the pack's disk size and deletes them when the pack is removed.
    pub paths: Vec<String>,
    /// Small text files written once the pack is removed.
    #[serde(default)]
    pub writes_on_removal: Vec<TextFile>,
}
