use anyhow::{Result, anyhow};
use fs_err::OpenOptions;
use fs_err::os::unix::fs::FileExt;
use futures_util::stream::{self, StreamExt};
use mitsuki_module::plan::{Chunk, File, Range, Source, Unpack};
use reqwest::StatusCode;
use reqwest::header::RANGE;
use std::cmp::Reverse;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::Worker;
use super::journal::Journal;
use super::patch::{CancelFn, DEFAULT_RETRIES, ProgressFn, ProgressReport, Stage};
use crate::downloads::limits::{GachaLimits, cpu_threads};
use crate::downloads::throttle;
use crate::fs_util::{create_parent, sanitize_rel};
use crate::gacha::checksum::{self, Hash};
use crate::http::{self, ResponseExt};

pub const CHUNKS_PER_FILE: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Existing {
    TrustSize,
    Verify,
}

struct Progress {
    done: AtomicU64,
    total: u64,
    files: u64,
    on_progress: ProgressFn,
    is_cancelled: CancelFn,
}

impl Progress {
    fn report(&self, current: u64, bytes_done: u64) {
        (self.on_progress)(ProgressReport {
            stage: Stage::Downloading,
            current,
            total: self.files,
            bytes_done,
            bytes_total: self.total,
        });
    }

    fn add(&self, current: u64, bytes: u64) {
        let done = self.done.fetch_add(bytes, Ordering::Relaxed) + bytes;
        self.report(current, done);
    }
}

pub async fn apply_install(
    files: Vec<File>,
    sources: Vec<Source>,
    target_dir: PathBuf,
    existing: Existing,
    worker: Option<Arc<dyn Worker>>,
    on_progress: ProgressFn,
    is_cancelled: CancelFn,
) -> Result<()> {
    if files.is_empty() {
        return Err(anyhow!("nothing to install"));
    }

    fs_err::create_dir_all(&target_dir)?;
    let files = match existing {
        Existing::TrustSize => files,
        Existing::Verify => verify(files, &target_dir, &on_progress, &is_cancelled).await?,
    };
    download(
        files,
        sources,
        target_dir,
        CHUNKS_PER_FILE,
        worker,
        on_progress,
        is_cancelled,
    )
    .await
}

pub async fn download(
    files: Vec<File>,
    sources: Vec<Source>,
    target_dir: PathBuf,
    chunks_per_file: usize,
    worker: Option<Arc<dyn Worker>>,
    on_progress: ProgressFn,
    is_cancelled: CancelFn,
) -> Result<()> {
    if files.is_empty() {
        return Ok(());
    }

    let progress = Arc::new(Progress {
        done: AtomicU64::new(0),
        total: files.iter().map(|f| f.size).sum(),
        files: files.len() as u64,
        on_progress,
        is_cancelled,
    });
    progress.report(0, 0);

    let sources = Arc::new(sources);
    let (parallel_files, parallel_chunks) = GachaLimits::load().nested(chunks_per_file);

    let results: Vec<Result<()>> =
        stream::iter(files.into_iter().enumerate().map(|(idx, file)| {
            let sources = sources.clone();
            let target = target_dir.clone();
            let progress = progress.clone();
            let worker = worker.clone();
            async move {
                if (progress.is_cancelled)() {
                    return Ok(());
                }
                install_one_file(
                    &file,
                    &sources[file.source],
                    &target,
                    worker.as_ref(),
                    &progress,
                    idx as u64 + 1,
                    parallel_chunks,
                )
                .await
            }
        }))
        .buffer_unordered(parallel_files)
        .collect()
        .await;

    for r in results {
        r?;
    }

    Ok(())
}

async fn install_one_file(
    file: &File,
    source: &Source,
    target_dir: &Path,
    worker: Option<&Arc<dyn Worker>>,
    progress: &Arc<Progress>,
    file_index: u64,
    parallel_chunks: usize,
) -> Result<()> {
    let dest = target_dir.join(sanitize_rel(&file.path));
    create_parent(&dest)?;

    if finished(&dest, file.size) {
        progress.add(file_index, file.size);
        return Ok(());
    }

    let journal = Arc::new(parts(&dest));
    let _ = journal.start();

    let f = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(&dest)?;
    f.set_len(file.size)?;
    let handle = Arc::new(f);

    let completed: HashSet<usize> = journal.entries();
    let already_done: u64 = file
        .chunks
        .iter()
        .enumerate()
        .filter(|(i, _)| completed.contains(i))
        .map(|(_, ch)| ch.size)
        .sum();
    if already_done > 0 {
        progress.add(file_index, already_done);
    }

    let pending: Vec<(usize, Chunk)> = file
        .chunks
        .iter()
        .enumerate()
        .filter(|(i, _)| !completed.contains(i))
        .map(|(i, c)| (i, c.clone()))
        .collect();

    if !pending.is_empty() {
        let results: Vec<Result<()>> = stream::iter(pending.into_iter().map(|(idx, chunk)| {
            let url = source.url_for(&chunk.name);
            let unpack = source.unpack;
            let worker = worker.cloned();
            let handle = handle.clone();
            let progress = progress.clone();
            let journal = journal.clone();
            async move {
                if (progress.is_cancelled)() {
                    return Ok(());
                }
                let raw =
                    http::with_retries(DEFAULT_RETRIES, |_| fetch_chunk(&url, chunk.range)).await?;
                let name = chunk.name.clone();
                let unpacked = tokio::task::spawn_blocking(move || match (unpack, worker) {
                    (Unpack::None, _) => Ok(raw),
                    (Unpack::Zstd, _) => {
                        zstd::decode_all(&raw[..]).map_err(|e| anyhow!("zstd decode chunk: {e}"))
                    }
                    (Unpack::Module, Some(worker)) => worker.unpack(&name, raw),
                    (Unpack::Module, None) => Err(anyhow!("no module to unpack {name}")),
                })
                .await??;
                if unpacked.len() as u64 != chunk.size {
                    return Err(anyhow!(
                        "{} unpacked to {} bytes, expected {}",
                        chunk.name,
                        unpacked.len(),
                        chunk.size
                    ));
                }
                let offset = chunk.offset;
                tokio::task::spawn_blocking(move || handle.write_all_at(&unpacked, offset))
                    .await
                    .map_err(|e| anyhow!("join chunk write: {}", e))?
                    .map_err(|e| anyhow!("write chunk: {}", e))?;
                let _ = journal.record(idx);
                progress.add(file_index, chunk.size);
                Ok(())
            }
        }))
        .buffer_unordered(parallel_chunks)
        .collect()
        .await;

        for r in results {
            r?;
        }
    }

    drop(handle);

    if (progress.is_cancelled)() {
        return Ok(());
    }

    if !has_hash(&dest, &file.hash).await? {
        return Err(anyhow!(
            "{} came out wrong, expected {:?}",
            file.path,
            file.hash
        ));
    }

    journal.clear();
    Ok(())
}

async fn fetch_chunk(url: &str, range: Option<Range>) -> Result<Vec<u8>> {
    let mut request = http::plain_client().get(url);
    if let Some(range) = range {
        let end = range.start + range.len.saturating_sub(1);
        request = request.header(RANGE, format!("bytes={}-{end}", range.start));
    }
    let resp = request
        .send()
        .await
        .map_err(|e| anyhow!("GET {} failed: {}", url, e))?
        .check()?;
    if range.is_some() && resp.status() != StatusCode::PARTIAL_CONTENT {
        return Err(anyhow!("{url} ignored the requested range"));
    }
    let mut raw: Vec<u8> = Vec::new();
    let mut body = resp.bytes_stream();
    while let Some(part) = body.next().await {
        let part = part.map_err(|e| anyhow!("read chunk body: {}", e))?;
        throttle::global().take(part.len()).await;
        raw.extend_from_slice(&part);
    }
    Ok(raw)
}

async fn verify(
    mut files: Vec<File>,
    target_dir: &Path,
    on_progress: &ProgressFn,
    is_cancelled: &CancelFn,
) -> Result<Vec<File>> {
    let dest = |file: &File| target_dir.join(sanitize_rel(&file.path));
    let present: u64 = files
        .iter()
        .filter(|file| finished(&dest(file), file.size))
        .map(|file| file.size)
        .sum();
    let checked = AtomicU64::new(0);
    let total = files.len() as u64;
    files.sort_by_key(|file| Reverse(file.size));
    let results: Vec<Result<Option<File>>> = stream::iter(files.into_iter().enumerate())
        .map(|(idx, file)| {
            let (dest, checked) = (dest(&file), &checked);
            async move {
                if is_cancelled() || !finished(&dest, file.size) {
                    return Ok(Some(file));
                }
                let good = has_hash(&dest, &file.hash).await?;
                on_progress(ProgressReport {
                    stage: Stage::Verifying,
                    current: idx as u64 + 1,
                    total,
                    bytes_done: checked.fetch_add(file.size, Ordering::Relaxed) + file.size,
                    bytes_total: present,
                });
                if good {
                    return Ok(None);
                }
                parts(&dest).restart()?;
                Ok(Some(file))
            }
        })
        .buffer_unordered(cpu_threads())
        .collect()
        .await;
    results.into_iter().filter_map(Result::transpose).collect()
}

async fn has_hash(path: &Path, wanted: &Hash) -> Result<bool> {
    let (path, wanted) = (path.to_path_buf(), wanted.clone());
    tokio::task::spawn_blocking(move || checksum::matches(&path, &wanted)).await?
}

pub fn finished(path: &Path, size: u64) -> bool {
    fs_err::metadata(path).is_ok_and(|meta| meta.len() == size) && !parts(path).exists()
}

fn parts(dest: &Path) -> Journal {
    let mut name = dest
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(".mitsuki-parts");
    Journal::at(dest.with_file_name(name))
}
