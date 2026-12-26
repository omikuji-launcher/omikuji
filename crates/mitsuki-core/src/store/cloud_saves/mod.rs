use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::fs_util;
use crate::launch::SaveConflict;
use crate::library::{Game, SourceKind};
use crate::store::{epic, gog};
use crate::string_enum::string_enum;

mod folder;

pub use folder::SaveFolder;
pub(super) use folder::{Synced, state_dir};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveSide {
    Local,
    Cloud,
}

string_enum!(SaveSide {
    Local => "local",
    Cloud => "cloud",
});

#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Settled,
    Wait,
    Download { cloud: i64 },
    Upload,
    Ask { local: i64, cloud: i64 },
}

pub trait SaveCloud {
    fn folders(&self) -> Result<Vec<SaveFolder>>;
    fn newest(&self, folder: &SaveFolder) -> Result<Option<i64>>;
    fn download(&self, folder: &SaveFolder, cloud: i64) -> Result<()>;
    fn upload(&self, folder: &SaveFolder) -> Result<i64>;

    fn next_step(&self, local: Option<i64>, cloud: Option<i64>, synced: Option<&Synced>) -> Step {
        decide(local, cloud, synced)
    }
}

pub(super) fn decide(local: Option<i64>, cloud: Option<i64>, synced: Option<&Synced>) -> Step {
    let (local, cloud) = match (local, cloud) {
        (None, None) => return Step::Wait,
        (Some(_), None) => return Step::Upload,
        (None, Some(cloud)) => return Step::Download { cloud },
        (Some(local), Some(cloud)) => (local, cloud),
    };
    let Some(synced) = synced else {
        return Step::Ask { local, cloud };
    };
    match (synced.local != Some(local), synced.cloud != cloud) {
        (false, false) => Step::Wait,
        (true, false) => Step::Upload,
        (false, true) => Step::Download { cloud },
        (true, true) => Step::Ask { local, cloud },
    }
}

pub fn before_launch(game: &Game) -> Result<()> {
    match pull(game) {
        Ok(Some((local, cloud))) => Err(SaveConflict {
            game_id: game.metadata.id.clone(),
            store_option: game.launch.store_option.clone(),
            local,
            cloud,
        }
        .into()),
        Ok(None) => Ok(()),
        Err(e) => {
            tracing::warn!("cloud save sync failed: {e:#} (launching anyway)");
            Ok(())
        }
    }
}

fn pull(game: &Game) -> Result<Option<(i64, i64)>> {
    let Some(saves) = enabled(game) else {
        return Ok(None);
    };
    let folders = saves.folders()?;
    folders
        .iter()
        .filter(|folder| folder.newest().is_none())
        .for_each(SaveFolder::forget);

    let mut conflict = None;
    for folder in folders {
        match check(&*saves, &folder)? {
            Step::Download { cloud } => download(&*saves, &folder, cloud)?,
            Step::Ask { local, cloud } => conflict = conflict.max(Some((local, cloud))),
            Step::Settled | Step::Wait | Step::Upload => {}
        }
    }
    Ok(conflict)
}

pub fn after_exit(game: &Game) -> Result<()> {
    let Some(saves) = enabled(game) else {
        return Ok(());
    };
    for folder in saves.folders()? {
        match check(&*saves, &folder)? {
            Step::Upload => {
                tracing::info!("uploading saves from {}", folder.path.display());
                let cloud = saves.upload(&folder)?;
                folder.record(folder.newest(), cloud)?;
            }
            Step::Ask { .. } => {
                tracing::warn!("cloud saves changed on both sides, not uploading");
            }
            Step::Settled | Step::Wait | Step::Download { .. } => {}
        }
    }
    Ok(())
}

pub fn resolve(game: &Game, keep: SaveSide) -> Result<()> {
    let saves = enabled(game).context("cloud saves are off for this game")?;
    for folder in saves.folders()? {
        let Step::Ask { cloud, .. } = check(&*saves, &folder)? else {
            continue;
        };
        match keep {
            SaveSide::Local => folder.record(None, cloud)?,
            SaveSide::Cloud => download(&*saves, &folder, cloud)?,
        }
    }
    Ok(())
}

pub fn existing_backups_dir(game: &Game) -> Option<PathBuf> {
    let dir = state_dir(game.effective_app_id());
    fs_util::subdirs(&dir).next().is_some().then_some(dir)
}

pub fn discover(game: &Game) -> Result<Vec<PathBuf>> {
    match game.source.kind {
        SourceKind::Epic => {
            let path = epic::discover_save_path(game)?;
            Ok(Some(path)
                .filter(|path| !path.is_empty())
                .map(PathBuf::from)
                .into_iter()
                .collect())
        }
        SourceKind::Gog => gog::cloud_saves::discover(game),
        SourceKind::Manual | SourceKind::Steam | SourceKind::Nile | SourceKind::Gacha => {
            Ok(Vec::new())
        }
    }
}

fn enabled(game: &Game) -> Option<Box<dyn SaveCloud + '_>> {
    if !game.source.cloud_saves {
        return None;
    }
    match game.source.kind {
        SourceKind::Epic => Some(Box::new(epic::cloud_saves::EpicCloud::new(game))),
        SourceKind::Gog => Some(Box::new(gog::cloud_saves::GogCloud::new(game))),
        SourceKind::Manual | SourceKind::Steam | SourceKind::Nile | SourceKind::Gacha => None,
    }
}

fn check(saves: &dyn SaveCloud, folder: &SaveFolder) -> Result<Step> {
    let cloud = saves.newest(folder)?;
    let local = folder.newest();
    let step = saves.next_step(local, cloud, folder.synced().as_ref());
    if step == Step::Settled
        && let Some(cloud) = cloud
    {
        folder.record(local, cloud)?;
    }
    Ok(step)
}

fn download(saves: &dyn SaveCloud, folder: &SaveFolder, cloud: i64) -> Result<()> {
    tracing::info!("downloading saves to {}", folder.path.display());
    folder.replace_with(|| saves.download(folder, cloud))?;
    folder.record(folder.newest(), cloud)
}
