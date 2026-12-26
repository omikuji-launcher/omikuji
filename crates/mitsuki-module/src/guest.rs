//! Calls into the host that only exist inside the wasm sandbox.

use std::panic;
use std::ptr;

use anyhow::{Result, anyhow};
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::http::{Request, Response};
use crate::{Call, GameModule, Question, frame};

#[link(wasm_import_module = "mitsuki")]
unsafe extern "C" {
    #[link_name = "fetch"]
    fn host_fetch(ptr: *const u8, len: usize) -> u64;
    #[link_name = "read_file"]
    fn host_read_file(ptr: *const u8, len: usize) -> u64;
    #[link_name = "list_dir"]
    fn host_list_dir(ptr: *const u8, len: usize) -> u64;
    #[link_name = "hash_matches"]
    fn host_hash_matches(ptr: *const u8, len: usize) -> u64;
    #[link_name = "log"]
    fn host_log(ptr: *const u8, len: usize);
    #[link_name = "now"]
    fn host_now() -> u64;
    #[link_name = "now_ms"]
    fn host_now_ms() -> u64;
    #[link_name = "random"]
    fn host_random(ptr: *mut u8, len: usize);
}

/// Seconds since the unix epoch.
pub fn unix_time() -> u64 {
    unsafe { host_now() }
}

/// Milliseconds since the unix epoch.
pub fn unix_time_ms() -> u64 {
    unsafe { host_now_ms() }
}

/// Random bytes from the host OS.
/// They are safe to use for keys and nonces.
pub fn random_bytes(len: usize) -> Vec<u8> {
    let mut bytes = vec![0; len];
    unsafe { host_random(bytes.as_mut_ptr(), bytes.len()) };
    bytes
}

#[doc(hidden)]
pub fn alloc(len: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; len].into_boxed_slice()).cast()
}

unsafe fn take(ptr: *mut u8, len: usize) -> Vec<u8> {
    unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(ptr, len)) }.into_vec()
}

fn give(bytes: Vec<u8>) -> u64 {
    let len = bytes.len() as u64;
    let ptr = Box::into_raw(bytes.into_boxed_slice()).cast::<u8>();
    (ptr as u64) << 32 | len
}

/// Writes a line to Mitsuki's log with the module's name in front.
pub fn log(message: &str) {
    unsafe { host_log(message.as_ptr(), message.len()) }
}

unsafe fn received(packed: u64) -> Vec<u8> {
    unsafe { take((packed >> 32) as *mut u8, packed as u32 as usize) }
}

type Door = unsafe extern "C" fn(*const u8, usize) -> u64;

fn door<T: DeserializeOwned>(through: Door, sent: &[u8]) -> Result<(T, Vec<u8>)> {
    let got = unsafe { received(through(sent.as_ptr(), sent.len())) };
    let (answer, body) = frame::decode::<Result<T, String>>(&got)?;
    Ok((answer.map_err(|e| anyhow!(e))?, body.to_vec()))
}

#[doc(hidden)]
pub mod folder {
    use anyhow::Result;

    use super::{door, host_hash_matches, host_list_dir, host_read_file};
    use crate::folder::{Check, Entry, FileRead};
    use crate::frame;
    use crate::plan::{Hash, Range};

    /// Reads a whole file of the game folder.
    /// `None` means the file doesn't exist.
    /// Paths are relative to the game folder and a path that leads outside of it fails.
    /// Reading more than 64 MiB at once fails.
    pub fn read(path: &str) -> Result<Option<Vec<u8>>> {
        ask_read(FileRead {
            path: path.to_string(),
            range: None,
        })
    }

    /// Reads `len` bytes from `start` like [`read`] does.
    /// The result is shorter when the file ends first.
    pub fn read_range(path: &str, start: u64, len: u64) -> Result<Option<Vec<u8>>> {
        ask_read(FileRead {
            path: path.to_string(),
            range: Some(Range { start, len }),
        })
    }

    fn ask_read(read: FileRead) -> Result<Option<Vec<u8>>> {
        let (found, body) = door::<bool>(host_read_file, &frame::encode(&read, &[])?)?;
        Ok(found.then_some(body))
    }

    /// Whether a file of the game folder has this hash.
    /// The host hashes the file so the module never loads it.
    /// `None` means the file doesn't exist.
    pub fn matches(path: &str, hash: &Hash) -> Result<Option<bool>> {
        let check = Check {
            path: path.to_string(),
            hash: hash.clone(),
        };
        door(host_hash_matches, &frame::encode(&check, &[])?).map(|(matched, _)| matched)
    }

    /// The size of a file of the game folder.
    /// `None` means the file doesn't exist.
    pub fn size(path: &str) -> Result<Option<u64>> {
        let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
        Ok(list(dir)?
            .into_iter()
            .flatten()
            .find(|entry| !entry.dir && entry.name == name)
            .map(|entry| entry.size))
    }

    /// The entries of a folder in the game folder sorted by name.
    /// `None` means the folder doesn't exist.
    pub fn list(path: &str) -> Result<Option<Vec<Entry>>> {
        door(host_list_dir, path.as_bytes()).map(|(entries, _)| entries)
    }
}

/// Sends a request through the host.
/// Use [`Request::send`] instead of calling this directly.
pub fn fetch(request: &Request) -> Result<Response> {
    let sent = frame::encode(request, &request.body)?;
    let (mut response, body) = door::<Response>(host_fetch, &sent)?;
    response.body = body;
    Ok(response)
}

#[doc(hidden)]
#[allow(clippy::missing_safety_doc)]
pub unsafe fn answer<M: GameModule>(ptr: *mut u8, len: usize) -> u64 {
    panic::set_hook(Box::new(|info| log(&info.to_string())));
    let call = unsafe { take(ptr, len) };
    give(respond::<M>(&call).unwrap_or_else(|e| {
        frame::encode(&Err::<(), _>(format!("{e:#}")), &[]).unwrap_or_default()
    }))
}

fn respond<M: GameModule>(call: &[u8]) -> Result<Vec<u8>> {
    let (Call { game, question }, body) = frame::decode(call)?;
    match question {
        Question::InstallSize { packs } => reply(M::install_size(&game, &packs)?),
        Question::PackSizes => reply(M::pack_sizes(&game)?),
        Question::CheckForUpdate { installed } => reply(M::check_for_update(&game, &installed)?),
        Question::Plan { job, round } => reply(M::plan(&game, &job, round)?),
        Question::Unpack { chunk } => {
            let unpacked = M::unpack(&game, &chunk, body.to_vec())?;
            frame::encode(&Ok::<_, String>(()), &unpacked)
        }
        Question::Build { id, files } => reply(M::build(&game, &id, &files)?),
        Question::Packs => reply(M::packs(&game)?),
        Question::InstalledVersion => reply(M::installed_version(&game)?),
        Question::PackFiles => reply(M::pack_files(&game)?),
        Question::OwnsInstall => reply(M::owns_install(&game)?),
        Question::Abilities => reply(M::abilities(&game)),
        Question::LaunchParams { game_dir } => reply(M::launch_params(&game, &game_dir)?),
        Question::Background { language } => reply(M::background(&game, &language)?),
        Question::News { language } => reply(M::news(&game, &language)?),
        Question::PullsHistory { saved } => reply(M::pulls_history(&game, &saved)?),
    }
}

fn reply(answer: impl Serialize) -> Result<Vec<u8>> {
    frame::encode(&Ok::<_, String>(answer), &[])
}
