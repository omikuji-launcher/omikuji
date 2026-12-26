//! Read-only access to the Windows user folder inside the game's prefix.
//!
//! Every path is relative to that folder and uses `/`, like `AppData/Local/Name`.
//! Only [`GameModule::pulls_history`](crate::GameModule::pulls_history) may use it.

#[cfg(target_arch = "wasm32")]
use anyhow::Result;

#[cfg(target_arch = "wasm32")]
use crate::folder::{self, Entry};

#[doc(hidden)]
pub const MARKER: &str = "user:/";

/// Reads a whole file like [`folder::read`] does.
#[cfg(target_arch = "wasm32")]
pub fn read(path: &str) -> Result<Option<Vec<u8>>> {
    folder::read(&format!("{MARKER}{path}"))
}

/// Lists a folder like [`folder::list`] does.
#[cfg(target_arch = "wasm32")]
pub fn list(path: &str) -> Result<Option<Vec<Entry>>> {
    folder::list(&format!("{MARKER}{path}"))
}
