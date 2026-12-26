use std::collections::HashMap;
use std::os::fd::OwnedFd;
use std::path::PathBuf;

use anyhow::Result;
use chrono::{DateTime, Utc};
use fs_err::File;
use nix::fcntl::{Flock, FlockArg};
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

use crate::app_settings::AppSettings;
use crate::fs_util;
use crate::http::HttpError;
use crate::library::{Game, Library, SourceKind};
use crate::store::epic::playtime::EpicPlaytime;
use crate::store::gog::playtime::GogPlaytime;
use crate::store::{epic, gog};

const MIN_SESSION_SECS: u64 = 60;

#[derive(Serialize, Deserialize)]
pub struct PlaySession {
    pub app_id: String,
    pub started: DateTime<Utc>,
    pub ended: DateTime<Utc>,
}

impl PlaySession {
    pub fn secs(&self) -> u64 {
        (self.ended - self.started).num_seconds().max(0) as u64
    }
}

pub trait PlaytimeCloud {
    fn account(&self) -> &str;
    fn totals(&self, app_ids: &[&str]) -> Result<HashMap<String, u64>>;
    fn post(&self, session: &PlaySession) -> Result<u64>;
}

#[derive(Serialize, Deserialize)]
struct QueuedSession {
    store: SourceKind,
    account: String,
    game_id: String,
    session: PlaySession,
}

struct SessionQueue {
    sessions: Vec<QueuedSession>,
    _lock: Flock<OwnedFd>,
}

impl SessionQueue {
    fn path() -> PathBuf {
        state_dir().join("queue.json")
    }

    fn open() -> Result<Self> {
        fs_err::create_dir_all(state_dir())?;
        let file = File::create(state_dir().join("queue.lock"))?;
        let lock = Flock::lock(OwnedFd::from(file), FlockArg::LockExclusive).map_err(|(_, e)| e)?;
        let sessions = if Self::path().exists() {
            serde_json::from_slice(&fs_err::read(Self::path())?)?
        } else {
            Vec::new()
        };
        Ok(Self {
            sessions,
            _lock: lock,
        })
    }

    fn save(&self) -> Result<()> {
        fs_util::write_atomic(&Self::path(), serde_json::to_vec(&self.sessions)?)?;
        Ok(())
    }

    fn add(&mut self, queued: QueuedSession) -> Result<()> {
        self.sessions.push(queued);
        self.save()
    }

    fn has(&self, store: SourceKind) -> bool {
        self.sessions.iter().any(|queued| queued.store == store)
    }

    fn flush(&mut self, store: SourceKind, cloud: &dyn PlaytimeCloud) -> Result<()> {
        let mut at = 0;
        while let Some(queued) = self.sessions.get(at) {
            if queued.store != store || queued.account != cloud.account() {
                at += 1;
                continue;
            }
            let secs = match cloud.post(&queued.session) {
                Ok(secs) => secs,
                Err(e) if is_rejected(&e) => {
                    tracing::warn!("dropping a play session the store refused: {e:#}");
                    0
                }
                Err(e) => return Err(e),
            };
            let sent = self.sessions.remove(at);
            self.save()?;
            update_saved(&sent.game_id, |game| {
                if let Some(synced) = &mut game.source.synced_playtime {
                    *synced += secs;
                }
            })?;
        }
        Ok(())
    }
}

pub(super) fn state_dir() -> PathBuf {
    crate::runtime_dir().join("playtime")
}

pub fn after_exit(game: &Game, started: DateTime<Utc>, ended: DateTime<Utc>) -> Result<()> {
    let store = game.source.kind;
    let session = PlaySession {
        app_id: game.effective_app_id().to_string(),
        started,
        ended,
    };
    if !is_enabled() || session.secs() < MIN_SESSION_SECS {
        return Ok(());
    }
    let Some(account) = account(store) else {
        return Ok(());
    };
    let mut queue = SessionQueue::open()?;
    queue.add(QueuedSession {
        store,
        account,
        game_id: game.metadata.id.clone(),
        session,
    })?;
    queue.flush(store, &*connect(store)?)
}

pub fn sync(games: &[Game]) {
    if !is_enabled() {
        return;
    }
    for store in [SourceKind::Epic, SourceKind::Gog] {
        let owned: Vec<&Game> = games.iter().filter(|g| g.source.kind == store).collect();
        if account(store).is_none() {
            continue;
        }
        if let Err(e) = sync_store(store, &owned) {
            tracing::warn!("{} playtime sync failed: {e:#}", store.as_str());
        }
    }
}

fn sync_store(store: SourceKind, games: &[&Game]) -> Result<()> {
    let mut queue = SessionQueue::open()?;
    if games.is_empty() && !queue.has(store) {
        return Ok(());
    }
    let cloud = connect(store)?;
    queue.flush(store, &*cloud)?;

    let app_ids: Vec<&str> = games.iter().map(|game| game.effective_app_id()).collect();
    let totals = cloud.totals(&app_ids)?;
    for game in games {
        if let Some(&total) = totals.get(game.effective_app_id()) {
            update_saved(&game.metadata.id, |game| count_total(game, total))?;
        }
    }
    Ok(())
}

fn count_total(game: &mut Game, total: u64) {
    let hours = &mut game.metadata.playtime;
    match game.source.synced_playtime {
        Some(synced) => *hours += to_hours(total.saturating_sub(synced)),
        None => *hours = hours.max(to_hours(total)),
    }
    game.source.synced_playtime = game.source.synced_playtime.max(Some(total));
}

fn to_hours(secs: u64) -> f64 {
    secs as f64 / 3600.0
}

fn update_saved(game_id: &str, change: impl FnOnce(&mut Game)) -> Result<()> {
    let Some(saved) = Library::load_game_by_id(game_id)? else {
        return Ok(());
    };
    let mut game = saved.clone();
    change(&mut game);
    if game != saved {
        Library::save_game(&game)?;
    }
    Ok(())
}

fn is_enabled() -> bool {
    AppSettings::load().behavior.sync_playtime
}

fn is_rejected(error: &anyhow::Error) -> bool {
    const RETRYABLE: [StatusCode; 2] = [StatusCode::UNAUTHORIZED, StatusCode::REQUEST_TIMEOUT];
    matches!(
        error.downcast_ref(),
        Some(HttpError::Status { status, .. })
            if status.is_client_error() && !RETRYABLE.contains(status)
    )
}

fn account(store: SourceKind) -> Option<String> {
    match store {
        SourceKind::Epic => epic::playtime::account(),
        SourceKind::Gog => gog::playtime::account(),
        SourceKind::Manual | SourceKind::Steam | SourceKind::Nile | SourceKind::Gacha => None,
    }
}

fn connect(store: SourceKind) -> Result<Box<dyn PlaytimeCloud>> {
    match store {
        SourceKind::Epic => Ok(Box::new(EpicPlaytime::connect()?)),
        SourceKind::Gog => Ok(Box::new(GogPlaytime::connect()?)),
        kind => anyhow::bail!("{} games have no playtime sync", kind.as_str()),
    }
}
