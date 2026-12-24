// discord's rpc cant see local paths so uhhh at least this allows for sgdb whatever

use super::{MediaSlot, cache_dir};
use crate::fs_util::write_atomic;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

type Sources = BTreeMap<String, String>;

static LOCK: Mutex<()> = Mutex::new(());

fn path() -> PathBuf {
    cache_dir().join("icon_sources.toml")
}

fn key(slot: MediaSlot, game_id: &str) -> String {
    format!("{game_id}{}", slot.infix())
}

fn read() -> Sources {
    fs_err::read_to_string(path())
        .ok()
        .and_then(|body| toml::from_str(&body).ok())
        .unwrap_or_default()
}

fn edit(change: impl FnOnce(&mut Sources)) {
    let _guard = LOCK.lock().unwrap_or_else(PoisonError::into_inner);
    let before = read();
    let mut sources = before.clone();
    change(&mut sources);
    if sources == before {
        return;
    }
    let written = toml::to_string(&sources)
        .map_err(std::io::Error::other)
        .and_then(|body| write_atomic(&path(), body));
    if let Err(e) = written {
        tracing::warn!("couldn't update {}: {e}", path().display());
    }
}

pub(super) fn set(slot: MediaSlot, game_id: &str, url: &str) {
    edit(|sources| {
        sources.insert(key(slot, game_id), url.to_string());
    });
}

pub(super) fn commit(game_id: &str) {
    edit(|sources| {
        let live = key(MediaSlot::Live, game_id);
        match sources.remove(&key(MediaSlot::Pending, game_id)) {
            Some(url) => sources.insert(live, url),
            None => sources.remove(&live),
        };
    });
}

pub fn forget(slot: MediaSlot, game_id: &str) {
    edit(|sources| {
        sources.remove(&key(slot, game_id));
    });
}

pub(super) fn copy(from_id: &str, to_id: &str) {
    edit(|sources| {
        if let Some(url) = sources.get(&key(MediaSlot::Live, from_id)).cloned() {
            sources.insert(key(MediaSlot::Live, to_id), url);
        }
    });
}

pub fn has_live(game_id: &str) -> bool {
    live(game_id).is_some()
}

pub fn web_safe(game_id: &str) -> Option<String> {
    live(game_id).filter(|url| !url.ends_with(".ico"))
}

fn live(game_id: &str) -> Option<String> {
    read().remove(&key(MediaSlot::Live, game_id))
}
