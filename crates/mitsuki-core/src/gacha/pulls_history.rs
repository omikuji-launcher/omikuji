use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::time::SystemTime;

use anyhow::{Context, Result, bail};
use mitsuki_module::pulls::{Banner, BannerPulls, Pull, PullsHistory, SavedPulls};
use serde::{Deserialize, Serialize};

use super::manifest::{self, GachaManifest};
use super::module::{Abilities, TargetBuf};
use super::strategies;
use crate::fs_util::write_atomic;
use crate::launch::effective_prefix;
use crate::library::Game;
use crate::prefixes::user_folder;
use crate::pulls_history_dir;

const OLD_FILES_EDITION: &str = "global";

#[derive(Default, Serialize, Deserialize)]
pub struct SavedHistory {
    pub banners: Vec<SavedBanner>,
}

#[derive(Serialize, Deserialize)]
pub struct SavedBanner {
    #[serde(flatten)]
    pub banner: Banner,
    pub pulls: Vec<SavedPull>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct SavedPull {
    #[serde(flatten)]
    pub pull: Pull,
    #[serde(default)]
    pub older_missing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Pity {
    pub pulls: u32,
    pub exact: bool,
}

impl Pity {
    fn zero(exact: bool) -> Self {
        Self { pulls: 0, exact }
    }
}

#[derive(Serialize)]
pub struct BannerTable {
    #[serde(flatten)]
    pub banner: Banner,
    pub pity: Pity,
    pub rows: Vec<PullRow>,
}

#[derive(Serialize)]
pub struct PullRow {
    #[serde(flatten)]
    pub pull: Pull,
    pub number: usize,
    pub pity: Option<Pity>,
}

#[derive(Default, Serialize)]
pub struct HistoryView {
    pub account: String,
    pub accounts: Vec<String>,
    pub banners: Vec<BannerTable>,
    pub rarity_colors: BTreeMap<u8, String>,
    pub rarity_labels: BTreeMap<u8, String>,
    pub error: String,
}

pub fn view(game: &Game, account: &str) -> Option<HistoryView> {
    let owned = TargetBuf::for_game(game).ok()?;
    let target = owned.target();
    let Abilities {
        pulls_history: true,
        rarity_colors,
        rarity_labels,
        ..
    } = strategies::abilities(target)
    else {
        return None;
    };
    let prefix = file_prefix(target.manifest, &target.edition.id);
    let accounts = accounts_by_last_refresh(&prefix);
    let Some(account) = accounts
        .iter()
        .find(|known| *known == account)
        .or(accounts.first())
        .cloned()
    else {
        return Some(HistoryView::default());
    };
    let (banners, error) = match SavedHistory::load(&prefix, &account) {
        Ok(saved) => (saved.into_tables(), String::new()),
        Err(e) => (Vec::new(), format!("{e:#}")),
    };
    Some(HistoryView {
        account,
        accounts,
        banners,
        rarity_colors,
        rarity_labels,
        error,
    })
}

pub async fn refresh(game: &Game) -> Result<Option<String>> {
    let owned = TargetBuf::for_game(game)?;
    let target = owned.target();
    let root = strategies::install_root_for(&game.source.app_id, &game.metadata.exe)
        .context("can't find the game folder")?;
    let user_folder = effective_prefix(game).and_then(|prefix| user_folder(&prefix));
    let prefix = file_prefix(target.manifest, &target.edition.id);
    let Some(PullsHistory { account, banners }) = target
        .module()
        .pulls_history(&root, user_folder, newest_saved(&prefix))
        .await?
    else {
        return Ok(None);
    };
    let mut saved = SavedHistory::load(&prefix, &account)?;
    saved.merge(banners);
    let path = history_path(&prefix, &account)?;
    write_atomic(&path, serde_json::to_vec_pretty(&saved)?)?;
    Ok(Some(account))
}

// remove in a few releases
pub fn add_edition_to_old_files() {
    let Ok(files) = fs_err::read_dir(pulls_history_dir()) else {
        return;
    };
    let manifests = manifest::load_all();
    for file in files.flatten() {
        let Some(name) = file
            .file_name()
            .to_str()
            .and_then(|name| name_with_edition(name, &manifests))
        else {
            continue;
        };
        let renamed = file.path().with_file_name(name);
        if renamed.exists() {
            tracing::warn!("{} already exists", renamed.display());
        } else if let Err(e) = fs_err::rename(file.path(), renamed) {
            tracing::error!("{e}");
        }
    }
}

fn name_with_edition(name: &str, manifests: &[GachaManifest]) -> Option<String> {
    let (manifest, account) = manifests.iter().find_map(|manifest| {
        let account = name.strip_prefix(&manifest.id)?.strip_prefix('_')?;
        Some((manifest, account))
    })?;
    let has_edition = manifest
        .editions
        .iter()
        .any(|edition| name.starts_with(&file_prefix(manifest, &edition.id)));
    (!has_edition).then(|| format!("{}{account}", file_prefix(manifest, OLD_FILES_EDITION)))
}

fn file_prefix(manifest: &GachaManifest, edition_id: &str) -> String {
    format!("{}_{edition_id}_", manifest.id)
}

fn newest_saved(prefix: &str) -> SavedPulls {
    let newest = accounts_by_last_refresh(prefix)
        .into_iter()
        .filter_map(|account| {
            let saved = SavedHistory::load(prefix, &account).ok()?;
            let banners = saved.banners.into_iter().filter_map(|saved| {
                let newest = saved.pulls.into_iter().next()?;
                Some((saved.banner.id, newest.pull.time))
            });
            Some((account, banners.collect()))
        })
        .collect();
    SavedPulls { newest }
}

fn accounts_by_last_refresh(prefix: &str) -> Vec<String> {
    let Ok(files) = fs_err::read_dir(pulls_history_dir()) else {
        return Vec::new();
    };
    let mut accounts: Vec<(SystemTime, String)> = files
        .flatten()
        .filter_map(|file| {
            let name = file.file_name().into_string().ok()?;
            let account = name.strip_prefix(prefix)?.strip_suffix(".json")?;
            let refreshed = file.metadata().and_then(|meta| meta.modified()).ok()?;
            Some((refreshed, account.to_string()))
        })
        .collect();
    accounts.sort_by(|a, b| b.cmp(a));
    accounts.into_iter().map(|(_, account)| account).collect()
}

fn history_path(prefix: &str, account: &str) -> Result<PathBuf> {
    let valid = |c: char| c.is_ascii_alphanumeric() || "-_".contains(c);
    if account.is_empty() || !account.chars().all(valid) {
        bail!("the module answered with an invalid account id");
    }
    Ok(pulls_history_dir().join(format!("{prefix}{account}.json")))
}

impl SavedHistory {
    fn load(prefix: &str, account: &str) -> Result<Self> {
        let path = history_path(prefix, account)?;
        match fs_err::read(&path) {
            Ok(body) => serde_json::from_slice(&body)
                .with_context(|| format!("can't read {}", path.display())),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn into_tables(self) -> Vec<BannerTable> {
        self.banners
            .into_iter()
            .filter(|banner| !banner.pulls.is_empty())
            .map(SavedBanner::into_table)
            .collect()
    }

    pub fn merge(&mut self, fetched: Vec<BannerPulls>) {
        for BannerPulls { banner, pulls } in fetched {
            match self.banners.iter_mut().find(|b| b.banner.id == banner.id) {
                Some(saved) => {
                    saved.banner = banner;
                    saved.add(pulls);
                }
                None => {
                    let mut saved = SavedBanner {
                        banner,
                        pulls: Vec::new(),
                    };
                    saved.add(pulls);
                    self.banners.push(saved);
                }
            }
        }
    }
}

impl SavedBanner {
    fn add(&mut self, fetched: Vec<Pull>) {
        let new = (0..fetched.len())
            .find(|&start| self.continues(&fetched[start..]))
            .unwrap_or(fetched.len());
        let overlaps = new < fetched.len();
        let mut pulls: Vec<SavedPull> = fetched
            .into_iter()
            .take(new)
            .map(|pull| SavedPull {
                pull,
                older_missing: false,
            })
            .collect();
        if let Some(oldest) = pulls.last_mut() {
            oldest.older_missing = !overlaps;
        }
        self.pulls.splice(0..0, pulls);
    }

    fn continues(&self, fetched: &[Pull]) -> bool {
        !self.pulls.is_empty()
            && self
                .pulls
                .iter()
                .zip(fetched)
                .all(|(saved, pull)| saved.pull.item == pull.item && saved.pull.time == pull.time)
    }

    fn into_table(self) -> BannerTable {
        let mut since_top = Pity::zero(true);
        let mut bundle = 0;
        let mut top_in_bundle = false;
        let mut rows = Vec::with_capacity(self.pulls.len());
        for (saved, number) in self.pulls.into_iter().rev().zip(1..) {
            let SavedPull {
                pull,
                older_missing,
            } = saved;
            if older_missing {
                since_top = Pity::zero(false);
                bundle = 0;
                top_in_bundle = false;
            }
            let pity = (!pull.skips_pity).then(|| Pity {
                pulls: since_top.pulls + 1,
                ..since_top
            });
            if let Some(pity) = pity {
                bundle += 1;
                top_in_bundle |= pull.rarity >= self.banner.top_rarity;
                if bundle >= self.banner.pulls_per_pity {
                    since_top = if top_in_bundle {
                        Pity::zero(true)
                    } else {
                        pity
                    };
                    bundle = 0;
                    top_in_bundle = false;
                }
            }
            rows.push(PullRow { pull, number, pity });
        }
        rows.reverse();
        BannerTable {
            banner: self.banner,
            pity: since_top,
            rows,
        }
    }
}
