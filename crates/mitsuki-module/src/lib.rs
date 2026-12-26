//! The contract between Mitsuki and a game module.
//!
//! A module is a Rust crate built as a `cdylib` for `wasm32-unknown-unknown`.
//! It implements [`GameModule`] and calls [`export!`] once.
//! Mitsuki loads the `.wasm` file, asks it questions and runs the [`plan::Plan`] it answers with.
//!
//! A module runs in a sandbox with 256 MB of memory.
//! It gets 30 seconds of work between two host calls before Mitsuki stops it.
//! It can only reach the network through [`http`] and only read the game folder through [`folder`].

pub mod files;
pub mod folder;
pub mod frame;
#[cfg(target_arch = "wasm32")]
pub mod guest;
#[cfg(target_arch = "wasm32")]
pub use guest::{random_bytes, unix_time, unix_time_ms};
pub mod http;
pub mod packs;
pub mod plan;
pub mod pulls;
pub mod showcase;
pub mod user_folder;

use std::collections::BTreeMap;

pub use anyhow;
use anyhow::{Result, bail};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use files::Files;
use packs::{Effect, PackFiles, PackSet};
use plan::{Job, Plan};
use pulls::{PullsHistory, SavedPulls};
use showcase::{Background, News};

/// The contract version this crate speaks.
/// Mitsuki refuses a module built against a different version.
pub const API_VERSION: u32 = 2;

/// Everything Mitsuki can ask a module.
///
/// Each method answers one [`Question`].
/// The ones with a default body are optional.
/// The [`folder`] functions only work in [`check_for_update`](Self::check_for_update), [`plan`](Self::plan), [`installed_version`](Self::installed_version), [`pack_files`](Self::pack_files), [`owns_install`](Self::owns_install), [`launch_params`](Self::launch_params) and [`pulls_history`](Self::pulls_history).
/// The other methods get no game folder and fail when they try to read it.
/// [`packs`](Self::packs), [`installed_version`](Self::installed_version), [`pack_files`](Self::pack_files), [`owns_install`](Self::owns_install) and [`abilities`](Self::abilities) also run without network.
pub trait GameModule {
    /// Bytes to download and bytes taken on disk for a fresh install with these packs.
    fn install_size(game: &Game, packs: &[String]) -> Result<InstallSize>;

    /// The newest version when it differs from `installed`.
    /// `None` means the game is up to date.
    fn check_for_update(game: &Game, installed: &str) -> Result<Option<Update>>;

    /// Download size of each pack by pack id.
    fn pack_sizes(_game: &Game) -> Result<BTreeMap<String, u64>> {
        Ok(BTreeMap::new())
    }

    /// The work for a job.
    ///
    /// Mitsuki asks with `round` 0 first.
    /// When the answer sets [`Plan::again`] Mitsuki applies it and asks again with the next round, up to 8 rounds.
    /// `None` means there is nothing to do.
    /// An update that answers `None` falls back to a full install.
    fn plan(_game: &Game, _job: &Job, _round: u32) -> Result<Option<Plan>> {
        bail!("this module can't download")
    }

    /// Turns one downloaded chunk into its final bytes.
    /// Mitsuki calls it for every chunk of a source with [`Unpack::Module`](plan::Unpack::Module).
    fn unpack(_game: &Game, _chunk: &str, _packed: Vec<u8>) -> Result<Vec<u8>> {
        bail!("this module has nothing to unpack")
    }

    /// Writes the outputs of the [`plan::Build`] with this id.
    /// Read the inputs and write the outputs through `files`.
    fn build(_game: &Game, _id: &str, _files: &Files) -> Result<()> {
        bail!("this module builds no files")
    }

    /// The packs a user can pick, like voice languages or texture qualities.
    /// Answer with one set per [`PackKind`](packs::PackKind) and keep the pack ids unique across all of them.
    fn packs(_game: &Game) -> Result<Vec<PackSet>> {
        Ok(Vec::new())
    }

    /// The version found in the game folder.
    /// Mitsuki uses it when importing a game it didn't install.
    fn installed_version(game: &Game) -> Result<Option<String>>;

    /// The files of every pack and whether each pack is installed.
    fn pack_files(_game: &Game) -> Result<Vec<PackFiles>> {
        Ok(Vec::new())
    }

    /// Whether the game folder belongs to this edition.
    /// Mitsuki asks every edition of a manifest to pick the edition of a folder being imported.
    fn owns_install(_game: &Game) -> Result<bool> {
        Ok(false)
    }

    /// The optional jobs this module can plan.
    fn abilities(_game: &Game) -> Abilities {
        Abilities::default()
    }

    /// Launch arguments and environment variables for this launch only.
    /// `game_dir` is the game folder as Windows sees it inside the prefix, like `D:\Games\Name`.
    /// Mitsuki puts the arguments before the game's own and never saves any of it, so the user's own settings win.
    fn launch_params(_game: &Game, _game_dir: &str) -> Result<Effect> {
        Ok(Effect::default())
    }

    /// The art the publisher's launcher shows behind the game.
    /// `language` is the user's locale name, like `en_US` or `zh_CN`.
    fn background(_game: &Game, _language: &str) -> Result<Option<Background>> {
        Ok(None)
    }

    /// The banners and posts the publisher's launcher shows for the game.
    /// `language` is the user's locale name, like `en_US` or `zh_CN`.
    fn news(_game: &Game, _language: &str) -> Result<News> {
        Ok(News::default())
    }

    /// Every pull the publisher still remembers.
    /// `None` means the game left no usable link behind and the user has to open the history in the game first.
    /// Mitsuki only asks when [`Abilities::pulls_history`] is on.
    /// It can read [`user_folder`] too.
    fn pulls_history(_game: &Game, _saved: &SavedPulls) -> Result<Option<PullsHistory>> {
        Ok(None)
    }
}

/// Optional jobs a module supports.
/// Mitsuki only offers the matching buttons when they are on.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Abilities {
    /// Plans [`Job::Import`] for a game folder Mitsuki didn't install.
    pub import: bool,
    /// Plans [`Job::Repair`].
    pub repair: bool,
    /// Answers [`GameModule::pulls_history`].
    #[serde(default)]
    pub pulls_history: bool,
    /// The game's color for each rarity in the pull history, like `#b48cff`.
    /// Rarities without a color stay gray.
    #[serde(default)]
    pub rarity_colors: BTreeMap<u8, String>,
    /// What the game calls each rarity in the pull history, like `S`.
    /// Rarities without a label show their number and a star.
    #[serde(default)]
    pub rarity_labels: BTreeMap<u8, String>,
}

/// The game a question is about.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    /// The manifest's `id`.
    pub slug: String,
    /// The edition id from the manifest.
    pub edition: String,
    /// The edition's data folder relative to the game folder.
    pub data_folder: String,
    /// The edition's game executable relative to the game folder.
    #[serde(default)]
    pub exe: String,
    /// The manifest's `config` for this edition.
    pub config: Value,
}

impl Game {
    /// Reads [`config`](Self::config) into the module's own type.
    pub fn config<T: DeserializeOwned>(&self) -> Result<T> {
        Ok(T::deserialize(&self.config)?)
    }
}

/// One question sent to a module.
#[derive(Debug, Serialize, Deserialize)]
pub struct Call {
    pub game: Game,
    pub question: Question,
}

/// The questions behind each [`GameModule`] method.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Question {
    InstallSize {
        packs: Vec<String>,
    },
    PackSizes,
    CheckForUpdate {
        installed: String,
    },
    Plan {
        job: Job,
        #[serde(default)]
        round: u32,
    },
    Unpack {
        chunk: String,
    },
    Build {
        id: String,
        files: Files,
    },
    Packs,
    InstalledVersion,
    PackFiles,
    OwnsInstall,
    Abilities,
    LaunchParams {
        game_dir: String,
    },
    Background {
        language: String,
    },
    News {
        language: String,
    },
    PullsHistory {
        #[serde(default)]
        saved: SavedPulls,
    },
}

/// The answer to [`GameModule::install_size`].
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct InstallSize {
    pub download_bytes: u64,
    pub install_bytes: u64,
}

/// A version newer than the installed one.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Update {
    pub version: String,
    /// What the update downloads.
    pub download_bytes: u64,
    /// There is a patch from the installed version.
    /// When it is off Mitsuki offers a reinstall.
    pub can_diff: bool,
    /// The game ships patches at all.
    /// Turn it off for games that only offer full downloads.
    pub delta_supported: bool,
    /// The version isn't out yet and can only be downloaded ahead.
    pub pre_download: bool,
}

/// Drops trailing `.0` parts so `4.0.0` and `4` compare equal.
pub fn normalize_version(v: &str) -> String {
    let mut parts: Vec<&str> = v.split('.').collect();
    while parts.len() > 1 && parts.last() == Some(&"0") {
        parts.pop();
    }
    parts.join(".")
}

/// Exports a [`GameModule`] implementation to Mitsuki.
/// Call it once in the module crate with the type that implements the trait.
///
/// ```ignore
/// struct MyGame;
/// impl GameModule for MyGame { /* ... */ }
/// mitsuki_module::export!(MyGame);
/// ```
#[macro_export]
macro_rules! export {
    ($module:ty) => {
        #[unsafe(no_mangle)]
        extern "C" fn api_version() -> u32 {
            $crate::API_VERSION
        }

        #[unsafe(no_mangle)]
        extern "C" fn alloc(len: usize) -> *mut u8 {
            $crate::guest::alloc(len)
        }

        #[unsafe(no_mangle)]
        unsafe extern "C" fn answer(ptr: *mut u8, len: usize) -> u64 {
            unsafe { $crate::guest::answer::<$module>(ptr, len) }
        }
    };
}
