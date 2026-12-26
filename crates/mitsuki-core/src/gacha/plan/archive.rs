use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Result, bail};
use futures_util::stream::{self, StreamExt};
use mitsuki_module::plan::{Archive, File, Source};
use tokio::task;

use super::Worker;
use super::install::{CHUNKS_PER_FILE, Existing, apply_install};
use super::journal::Journal;
use super::patch::{CancelFn, ProgressFn, ProgressReport};
use crate::archive::split_zip::{Extraction, Part, SplitZip};
use crate::downloads::limits::GachaLimits;
use crate::downloads::{DownloadStatus, report_progress, set_status};
use crate::external::zip;
use crate::fs_util::sanitize_rel;

const JOURNAL: &str = "extracted";
const ENTRIES: &str = ".extracting";
const BATCH_BYTES: u64 = 1 << 30;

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

    fn journal(&self) -> Journal {
        Journal::at(self.scratch.join(JOURNAL))
    }

    pub async fn fetch(&self, archives: &[Archive]) -> Result<()> {
        self.fetch_batch(archives, self.on_progress.clone()).await
    }

    async fn fetch_batch(&self, archives: &[Archive], on_progress: ProgressFn) -> Result<()> {
        if let Some(archive) = archives.iter().find(|a| a.parts.is_empty()) {
            bail!("archive {} has no parts", archive.id);
        }
        let parts: Vec<File> = archives
            .iter()
            .filter(|archive| !self.parts_dir(archive).join(ENTRIES).exists())
            .flat_map(|archive| {
                archive.parts.iter().map(|part| File {
                    path: format!("{}/{}", archive.id, part.path),
                    ..part.clone()
                })
            })
            .collect();
        if parts.is_empty() {
            return Ok(());
        }
        set_status(&self.entry_id, DownloadStatus::Downloading);
        apply_install(
            parts,
            self.sources.clone(),
            self.scratch.join(PARTS),
            Existing::TrustSize,
            self.worker.clone(),
            on_progress,
            self.is_cancelled.clone(),
        )
        .await
    }

    pub async fn run(&self, archives: Vec<Archive>, root: &Path) -> Result<()> {
        let done: HashSet<String> = self.journal().entries();
        let pending: Vec<Archive> = archives
            .into_iter()
            .filter(|archive| !done.contains(&archive.id))
            .collect();
        let total = pending.iter().map(size).sum();
        let (parallel, _) = GachaLimits::load().nested(CHUNKS_PER_FILE);
        let mut before = 0;
        for batch in batches(pending) {
            self.fetch_batch(&batch, self.progress_within(before, total))
                .await?;
            if (self.is_cancelled)() {
                return Ok(());
            }
            before += batch.iter().map(size).sum::<u64>();

            set_status(&self.entry_id, DownloadStatus::Extracting);
            let alone = batch.len() == 1;
            let results: Vec<Result<Extraction>> = stream::iter(batch)
                .map(|archive| self.unpack(archive, root, alone))
                .buffer_unordered(parallel)
                .collect()
                .await;
            for extraction in results {
                if extraction? == Extraction::Stopped {
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    fn progress_within(&self, before: u64, total: u64) -> ProgressFn {
        let on_progress = self.on_progress.clone();
        Arc::new(move |report| {
            on_progress(ProgressReport {
                bytes_done: before + report.bytes_done,
                bytes_total: total,
                ..report
            })
        })
    }

    async fn unpack(&self, archive: Archive, root: &Path, reports: bool) -> Result<Extraction> {
        let parts = self.parts_dir(&archive);
        let entries = parts.join(ENTRIES);
        let bytes = size(&archive);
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
            let on_percent = |percent| {
                if reports {
                    report_progress(&id, percent, bytes, bytes, 0);
                }
            };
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
        if extraction == Extraction::Finished {
            self.journal().record(&archive.id)?;
            fs_err::remove_dir_all(&parts)?;
        }
        Ok(extraction)
    }
}

fn size(archive: &Archive) -> u64 {
    archive.parts.iter().map(|part| part.size).sum()
}

fn batches(archives: Vec<Archive>) -> Vec<Vec<Archive>> {
    let mut batches: Vec<Vec<Archive>> = Vec::new();
    let mut filled = 0;
    for archive in archives {
        let size = size(&archive);
        match batches.last_mut() {
            Some(batch) if filled + size <= BATCH_BYTES => {
                filled += size;
                batch.push(archive);
            }
            _ => {
                filled = size;
                batches.push(vec![archive]);
            }
        }
    }
    batches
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
