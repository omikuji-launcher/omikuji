//! The files a [`GameModule::build`](crate::GameModule::build) works with.

use serde::{Deserialize, Serialize};

#[cfg(target_arch = "wasm32")]
pub use io::{Input, Output, Zstd};

/// A file by path and size.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileRef {
    pub path: String,
    pub size: u64,
}

/// The inputs and outputs of one build.
/// Open them by path with [`fetched`](Files::fetched), [`original`](Files::original) and [`output`](Files::output).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Files {
    /// The build's [`fetch`](crate::plan::Build::fetch) files that Mitsuki downloaded.
    pub fetched: Vec<FileRef>,
    /// Files of the game folder the build reads from.
    pub originals: Vec<FileRef>,
    /// The files the build has to write.
    pub outputs: Vec<FileRef>,
}

#[cfg(target_arch = "wasm32")]
mod io;
