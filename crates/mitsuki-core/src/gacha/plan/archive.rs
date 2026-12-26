use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use anyhow::{Result, bail};
use futures_util::stream::{self, StreamExt};
use mitsuki_module::plan::{Archive, File, Source};
use tokio::task;

use super::Worker;
use super::install::{CHUNKS_PER_FILE, download, finished};
use super::journal::Journal;
use super::patch::{CancelFn, ProgressFn, ProgressReport};
use crate::archive::split_zip::{Extraction, Part, SplitZip, WaitForPart, resume_offset};
use crate::downloads::limits::{GachaLimits, cpu_threads};
use crate::downloads::{DownloadStatus, report_progress, set_status};
use crate::external::zip;
use crate::fs_util::sanitize_rel;

const JOURNAL: &str = "extracted";
const ENTRIES: &str = ".extracting";
const BATCH_BYTES: u64 = 1 << 30;
const PART_POLL: Duration = Duration::from_millis(100);
const PARTS_AHEAD: usize = 3;

pub const PARTS: &str = "archives";

pub struct Stage {
    pub entry_id: String,
    pub sources: Vec<Source>,
    pub scratch: PathBuf,
    pub worker: Option<Arc<dyn Worker>>,
    pub unpack_early: bool,
    pub on_progress: ProgressFn,
    pub is_cancelled: CancelFn,
}

impl Stage {
    fn parts_dir(&self, archive: &Archive) -> PathBuf {
        self.scratch.join(PARTS).join(&archive.id)
    }

    fn local_parts(&self, archive: &Archive) -> Vec<Part> {
        let dir = self.parts_dir(archive);
        archive
            .parts
            .iter()
            .map(|part| Part {
                path: dir.join(sanitize_rel(&part.path)),
                size: part.size,
            })
            .collect()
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
            .flat_map(|archive| archive.parts.iter().map(|part| scratch_file(archive, part)))
            .collect();
        let is_cancelled = self.is_cancelled.clone();
        self.fetch_parts(parts, CHUNKS_PER_FILE, on_progress, is_cancelled)
            .await
    }

    async fn fetch_parts(
        &self,
        parts: Vec<File>,
        chunks_per_part: usize,
        on_progress: ProgressFn,
        is_cancelled: CancelFn,
    ) -> Result<()> {
        if parts.is_empty() {
            return Ok(());
        }
        set_status(&self.entry_id, DownloadStatus::Downloading);
        download(
            parts,
            self.sources.clone(),
            self.scratch.join(PARTS),
            chunks_per_part,
            self.worker.clone(),
            on_progress,
            is_cancelled,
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
        let mut before = 0;
        for batch in batches(pending) {
            if let [archive] = batch.as_slice()
                && self.can_unpack_early(archive)
                && let Some(extraction) = self
                    .unpack_while_fetching(archive, root, before, total)
                    .await?
            {
                if extraction == Extraction::Stopped {
                    return Ok(());
                }
                before += size(archive);
                continue;
            }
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
                .buffer_unordered(cpu_threads())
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

    fn can_unpack_early(&self, archive: &Archive) -> bool {
        self.unpack_early && archive.password.is_none() && archive.parts.len() > 1
    }

    async fn unpack_while_fetching(
        &self,
        archive: &Archive,
        root: &Path,
        before: u64,
        total: u64,
    ) -> Result<Option<Extraction>> {
        let chunks_per_part = chunks_per_part(archive);
        let entries = self.parts_dir(archive).join(ENTRIES);
        let zip = SplitZip::new(self.local_parts(archive));
        if !entries.exists() {
            let last = archive.parts.last().map(|part| scratch_file(archive, part));
            self.fetch_parts(
                last.into_iter().collect(),
                chunks_per_part,
                self.progress_within(before, total),
                self.is_cancelled.clone(),
            )
            .await?;
            if (self.is_cancelled)() {
                return Ok(Some(Extraction::Stopped));
            }
            if !zip.directory_is_streamable() {
                return Ok(None);
            }
        }

        let unpacked = resume_offset(&entries);
        let bytes = size(archive);
        let mut end = 0;
        let missing: Vec<File> = archive
            .parts
            .iter()
            .zip(self.local_parts(archive))
            .filter(|(part, local)| {
                end += part.size;
                end > unpacked && !finished(&local.path, part.size)
            })
            .map(|(part, _)| scratch_file(archive, part))
            .collect();
        let present = bytes - missing.iter().map(|part| part.size).sum::<u64>();

        let fetching = Arc::new(AtomicBool::new(true));
        let broken = Arc::new(AtomicBool::new(false));
        let stop_fetching: CancelFn = {
            let (is_cancelled, broken) = (self.is_cancelled.clone(), broken.clone());
            Arc::new(move || is_cancelled() || broken.load(Ordering::Relaxed))
        };
        let wait: WaitForPart = {
            let (is_cancelled, fetching) = (self.is_cancelled.clone(), fetching.clone());
            Arc::new(move |path, size| {
                while !finished(path, size) {
                    if is_cancelled() || !fetching.load(Ordering::Acquire) {
                        return finished(path, size);
                    }
                    thread::sleep(PART_POLL);
                }
                true
            })
        };

        let fetch = async {
            let on_progress = self.progress_within(before + present, total);
            let fetched = self
                .fetch_parts(missing, chunks_per_part, on_progress, stop_fetching)
                .await;
            fetching.store(false, Ordering::Release);
            if fetched.is_ok() && !(self.is_cancelled)() {
                set_status(&self.entry_id, DownloadStatus::Extracting);
            }
            fetched
        };
        let extract = async {
            let into = root.join(sanitize_rel(&archive.into));
            let (id, is_cancelled) = (self.entry_id.clone(), self.is_cancelled.clone());
            let fetching = fetching.clone();
            let extraction = task::spawn_blocking(move || {
                let on_progress = |at: u64, total: u64| {
                    if !fetching.load(Ordering::Relaxed) {
                        report_progress(&id, percent(at, total), bytes, bytes, 0);
                    }
                };
                zip.waiting(wait)
                    .extract(&into, &entries, on_progress, &*is_cancelled)
            })
            .await?;
            broken.store(extraction.is_err(), Ordering::Relaxed);
            extraction
        };
        let (fetched, extraction) = tokio::join!(fetch, extract);
        if extraction.is_err() && (self.is_cancelled)() {
            return Ok(Some(Extraction::Stopped));
        }
        fetched?;
        let extraction = extraction?;
        if extraction == Extraction::Finished {
            self.finish(archive)?;
        }
        Ok(Some(extraction))
    }

    fn finish(&self, archive: &Archive) -> Result<()> {
        self.journal().record(&archive.id)?;
        fs_err::remove_dir_all(self.parts_dir(archive))?;
        Ok(())
    }

    async fn unpack(&self, archive: Archive, root: &Path, reports: bool) -> Result<Extraction> {
        let entries = self.parts_dir(&archive).join(ENTRIES);
        let bytes = size(&archive);
        let local = self.local_parts(&archive);
        let into = root.join(sanitize_rel(&archive.into));
        let (id, password) = (self.entry_id.clone(), archive.password.clone());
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
            self.finish(&archive)?;
        }
        Ok(extraction)
    }
}

fn scratch_file(archive: &Archive, part: &File) -> File {
    File {
        path: format!("{}/{}", archive.id, part.path),
        ..part.clone()
    }
}

fn chunks_per_part(archive: &Archive) -> usize {
    let most = archive.parts.iter().map(|part| part.chunks.len()).max();
    let share = GachaLimits::load().connections / PARTS_AHEAD;
    most.unwrap_or(1).min(share).max(CHUNKS_PER_FILE)
}

fn percent(at: u64, total: u64) -> f64 {
    at as f64 / total.max(1) as f64 * 100.0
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
            |at, total| on_percent(percent(at, total)),
            is_cancelled,
        );
    }
    zip::extract(&first, into, password, on_percent).map(|()| Extraction::Finished)
}
