use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Result, bail};
use omikuji_module::plan::{Archive, Source};
use tokio::task;

use super::Worker;
use super::install::{Existing, apply_install};
use super::journal::Journal;
use super::patch::{CancelFn, ProgressFn};
use crate::archive::split_zip::{Extraction, Part, SplitZip};
use crate::downloads::{DownloadStatus, report_progress, set_status};
use crate::external::zip;
use crate::fs_util::sanitize_rel;

const JOURNAL: &str = "extracted";
const ENTRIES: &str = ".extracting";

pub const PARTS: &str = "archives";

pub struct Stage {
    pub entry_id: String,
    pub sources: Vec<Source>,
    pub scratch: PathBuf,
    pub worker: Option<Arc<dyn Worker>>,
    pub on_progress: ProgressFn,
    pub is_cancelled: CancelFn,
}

impl Stage {
    fn parts_dir(&self, archive: &Archive) -> PathBuf {
        self.scratch.join(PARTS).join(&archive.id)
    }

    pub async fn fetch(&self, archive: &Archive) -> Result<()> {
        if archive.parts.is_empty() {
            bail!("archive {} has no parts", archive.id);
        }
        let parts = self.parts_dir(archive);
        if parts.join(ENTRIES).exists() {
            return Ok(());
        }
        set_status(&self.entry_id, DownloadStatus::Downloading);
        apply_install(
            archive.parts.clone(),
            self.sources.clone(),
            parts,
            Existing::TrustSize,
            self.worker.clone(),
            self.on_progress.clone(),
            self.is_cancelled.clone(),
        )
        .await
    }

    pub async fn run(&self, archives: Vec<Archive>, root: &Path) -> Result<()> {
        let journal = Journal::at(self.scratch.join(JOURNAL));
        let done: HashSet<String> = journal.entries();
        for archive in archives.into_iter().filter(|a| !done.contains(&a.id)) {
            self.fetch(&archive).await?;
            if (self.is_cancelled)() {
                return Ok(());
            }

            set_status(&self.entry_id, DownloadStatus::Extracting);
            let parts = self.parts_dir(&archive);
            let entries = parts.join(ENTRIES);
            let local: Vec<Part> = archive
                .parts
                .iter()
                .map(|part| Part {
                    path: parts.join(sanitize_rel(&part.path)),
                    size: part.size,
                })
                .collect();
            let into = root.join(sanitize_rel(&archive.into));
            let (id, password) = (self.entry_id.clone(), archive.password);
            let is_cancelled = self.is_cancelled.clone();
            let extraction = task::spawn_blocking(move || {
                let bytes = local.iter().map(|part| part.size).sum();
                let on_percent = |percent| report_progress(&id, percent, bytes, bytes, 0);
                extract(
                    local,
                    &into,
                    password.as_deref(),
                    &entries,
                    on_percent,
                    &*is_cancelled,
                )
            })
            .await??;
            if extraction == Extraction::Stopped {
                return Ok(());
            }

            journal.record(&archive.id)?;
            fs_err::remove_dir_all(&parts)?;
        }
        Ok(())
    }
}

fn extract(
    parts: Vec<Part>,
    into: &Path,
    password: Option<&str>,
    entries: &Path,
    mut on_percent: impl FnMut(f64),
    is_cancelled: impl Fn() -> bool,
) -> Result<Extraction> {
    let first = parts[0].path.clone();
    let native = SplitZip::new(parts);
    if entries.exists() || native.streamable()? {
        return native.extract(
            into,
            entries,
            |at, total| on_percent(at as f64 / total.max(1) as f64 * 100.0),
            is_cancelled,
        );
    }
    zip::extract(&first, into, password, on_percent).map(|()| Extraction::Finished)
}
