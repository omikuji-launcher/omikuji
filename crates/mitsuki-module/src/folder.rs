//! Read-only access to the game folder.
//!
//! Every path is relative to the game folder and uses `/`.

use serde::{Deserialize, Serialize};

use crate::plan::{Hash, Range};

#[cfg(target_arch = "wasm32")]
pub use crate::guest::folder::{list, matches, read, read_range, size};

/// A read request sent to the host by [`read`] and [`read_range`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileRead {
    pub path: String,
    #[serde(default)]
    pub range: Option<Range>,
}

/// A hash check sent to the host by [`matches()`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Check {
    pub path: String,
    pub hash: Hash,
}

/// One entry of a folder listed by [`list`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub name: String,
    pub dir: bool,
    /// The size in bytes for files.
    pub size: u64,
    /// When it last changed in seconds since the unix epoch.
    #[serde(default)]
    pub modified: u64,
}
