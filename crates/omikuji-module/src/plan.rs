//! The work a module asks Omikuji to do.
//!
//! A module describes the files it wants and Omikuji downloads, checks and places them.
//! Omikuji runs a plan in this order: archives, patches, builds, files and then moves, deletes and writes.
//! Omikuji refuses a plan that downloads from a url that isn't https or writes outside the game folder.
//! It also refuses a plan that writes the same path twice.

use serde::{Deserialize, Serialize};

use crate::files::FileRef;

const PIECE: u64 = 16 << 20;

/// What the user asked for.
/// Every `packs` list holds the picked packs together with the ones already installed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Job {
    Install {
        packs: Vec<String>,
    },
    AddPack {
        pack: String,
    },
    /// Make the game folder match the latest version again.
    Repair {
        packs: Vec<String>,
    },
    /// Adopt a game folder Omikuji didn't install and fix what differs.
    Import {
        packs: Vec<String>,
    },
    /// Update from the `from` version.
    /// With `pre_download` on Omikuji only downloads and keeps everything aside until the version comes out.
    Update {
        from: String,
        packs: Vec<String>,
        pre_download: bool,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    /// The version the game has once the plan is done.
    pub version: String,
    /// Where the files come from.
    /// Other parts of the plan point at a source by its index in this list.
    #[serde(default)]
    pub sources: Vec<Source>,
    /// Files downloaded straight into the game folder.
    #[serde(default)]
    pub files: Vec<File>,
    /// hdiff patches applied to files already in the game folder.
    #[serde(default)]
    pub patches: Vec<PatchSet>,
    /// Files the module writes itself in [`GameModule::build`](crate::GameModule::build).
    #[serde(default)]
    pub builds: Vec<Build>,
    /// Zip archives downloaded in parts and extracted into the game folder.
    #[serde(default)]
    pub archives: Vec<Archive>,
    /// Files and folders removed at the end.
    #[serde(default)]
    pub delete: Vec<String>,
    /// Files and folders moved at the end before `delete` runs.
    #[serde(default)]
    pub moves: Vec<Move>,
    /// Small text files written last.
    #[serde(default)]
    pub writes: Vec<TextFile>,
    /// Hash every file already in the game folder at the right size and download it again when the hash is wrong.
    /// Without it a file at the right size counts as done.
    #[serde(default)]
    pub verify: bool,
    /// Ask the module for one more plan once this one is done.
    #[serde(default)]
    pub again: bool,
}

impl Plan {
    /// Adds a source unless an equal one is already there.
    /// Returns its index.
    pub fn source(&mut self, source: Source) -> usize {
        match self.sources.iter().position(|known| *known == source) {
            Some(index) => index,
            None => {
                self.sources.push(source);
                self.sources.len() - 1
            }
        }
    }
}

/// A base url that chunk and patch names are appended to.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Source {
    /// The base url without a trailing `/`.
    /// For a local source it's a folder relative to the game folder.
    pub url: String,
    /// What happens to each chunk after it's downloaded.
    #[serde(default)]
    pub unpack: Unpack,
    /// The files are already in the game folder and nothing gets downloaded.
    /// Only patches can use a local source.
    #[serde(default)]
    pub local: bool,
}

/// A zip archive split into parts.
/// Omikuji downloads the parts and extracts them into [`into`](Archive::into).
/// Omikuji deletes each part of a plain zip as soon as extraction has read it.
/// Encrypted zips and other formats go through `unzip` or `7z` instead.
/// Small archives extract side by side so two of them must never hold the same file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Archive {
    /// A name for the archive made of letters, digits, `-`, `_` and `.`.
    pub id: String,
    /// The parts in order.
    pub parts: Vec<File>,
    #[serde(default)]
    pub password: Option<String>,
    /// The folder to extract into relative to the game folder.
    /// Empty means the game folder itself.
    #[serde(default)]
    pub into: String,
}

/// Moves a file or folder inside the game folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    pub from: String,
    pub to: String,
}

/// A text file written into the game folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextFile {
    pub path: String,
    pub text: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unpack {
    /// The downloaded bytes are the file bytes.
    #[default]
    None,
    /// Each chunk is one zstd frame that Omikuji decompresses.
    Zstd,
    /// Omikuji hands each chunk to [`GameModule::unpack`](crate::GameModule::unpack).
    Module,
}

impl Source {
    /// A remote source.
    pub fn https(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            ..Self::default()
        }
    }

    /// A folder inside the game folder.
    pub fn local(folder: impl Into<String>) -> Self {
        Self {
            url: folder.into(),
            local: true,
            ..Self::default()
        }
    }

    /// The url of one name under this source.
    pub fn url_for(&self, name: &str) -> String {
        format!("{}/{name}", self.url)
    }
}

/// The expected hash of a file as lowercase hex.
/// Files with [`Hash::None`] are only checked by size.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hash {
    #[default]
    None,
    Md5(String),
    Sha1(String),
    Sha256(String),
    Crc32(String),
    /// The CRC-64/XZ variant.
    Crc64(String),
}

impl Hash {
    /// The hex digest or an empty string for [`Hash::None`].
    pub fn hex(&self) -> &str {
        match self {
            Self::None => "",
            Self::Md5(hex)
            | Self::Sha1(hex)
            | Self::Sha256(hex)
            | Self::Crc32(hex)
            | Self::Crc64(hex) => hex,
        }
    }

    /// An md5 hash from hex in any case.
    /// An empty string gives [`Hash::None`].
    pub fn md5(hex: &str) -> Self {
        if hex.is_empty() {
            Self::None
        } else {
            Self::Md5(hex.to_ascii_lowercase())
        }
    }
}

/// A file put together from downloaded chunks.
/// Omikuji resumes a file chunk by chunk and checks its hash once it's whole.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct File {
    /// Where the file goes relative to the game folder.
    pub path: String,
    pub size: u64,
    #[serde(default)]
    pub hash: Hash,
    /// The index of its source in [`Plan::sources`].
    pub source: usize,
    pub chunks: Vec<Chunk>,
}

impl File {
    /// A file served as one download called `name`.
    /// Files over 16 MiB are split into ranged chunks of 16 MiB that download in parallel.
    pub fn whole(path: &str, size: u64, hash: Hash, source: usize, name: &str) -> Self {
        let chunks = (0..size)
            .step_by(PIECE as usize)
            .map(|start| {
                let len = PIECE.min(size - start);
                Chunk {
                    name: name.to_string(),
                    offset: start,
                    size: len,
                    range: (size > PIECE).then_some(Range { start, len }),
                }
            })
            .collect();
        Self {
            path: path.to_string(),
            size,
            hash,
            source,
            chunks,
        }
    }
}

/// One download that fills a part of a [`File`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Chunk {
    /// Appended to the source url to make the download url.
    pub name: String,
    /// Where the unpacked bytes go in the file.
    pub offset: u64,
    /// The size after unpacking.
    pub size: u64,
    /// Requests only these bytes of the url.
    /// The server has to answer with `206 Partial Content`.
    #[serde(default)]
    pub range: Option<Range>,
}

/// A byte range of `len` bytes from `start`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    pub start: u64,
    pub len: u64,
}

/// Files the module writes itself from downloaded inputs and files already in the game folder.
/// When a build fails Omikuji downloads its [`makes`](Build::makes) in full instead.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Build {
    /// A name for the build made of letters, digits, `-`, `_` and `.`.
    pub id: String,
    /// Inputs Omikuji downloads before the build runs.
    pub fetch: Vec<File>,
    /// Files of the game folder the build reads.
    pub originals: Vec<FileRef>,
    /// The files the build writes.
    /// Their chunks are the fallback download and their hashes are checked after the build.
    pub makes: Vec<File>,
}

/// hdiff patches that share one source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatchSet {
    /// A name for the set made of letters, digits, `-`, `_` and `.`.
    pub name: String,
    /// The index of its source in [`Plan::sources`].
    pub source: usize,
    pub files: Vec<PatchedFile>,
    /// Files removed once the set is applied.
    /// An original listed here is removed as soon as no patch needs it anymore.
    #[serde(default)]
    pub delete: Vec<String>,
}

/// A file made by patching an original or copied out of a patch blob.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatchedFile {
    /// Where the new file goes relative to the game folder.
    pub path: String,
    /// The size of the new file.
    pub size: u64,
    /// The hash of the new file.
    pub hash: Hash,
    /// The patch blob appended to the source url.
    /// For a local source it's a path inside the source folder.
    pub patch: String,
    /// Where this file's patch starts in the blob.
    pub patch_offset: u64,
    pub patch_size: u64,
    /// The file the patch applies to.
    /// Without one the patch bytes are the new file itself and an `HDIFF13` wrapper around them is removed.
    #[serde(default)]
    pub original: Option<Original>,
    /// Write this file after every other file of the set.
    /// A crash in the middle then leaves this file at the old version.
    #[serde(default)]
    pub last: bool,
}

/// The file a patch applies to.
/// Omikuji checks its size and hash before patching and skips patches whose original is missing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Original {
    pub path: String,
    pub size: u64,
    #[serde(default)]
    pub hash: Hash,
}
