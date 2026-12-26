use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread::{self, JoinHandle};

use anyhow::{Context, Result, anyhow, bail};
use fs_err::File;
use futures_util::{StreamExt, stream};
use mitsuki_module::files::{FileRef, Files};
use mitsuki_module::plan::{Build, File as PlannedFile, Source};
use mitsuki_module_host::{OnWrite, Workshop};
use tokio::task;

use super::Worker;
use super::install::{Existing, apply_install};
use super::journal::Journal;
use super::patch::{CancelFn, ProgressFn, ProgressReport, Stage};
use crate::downloads::limits::cpu_threads;
use crate::fs_util::{move_dir_all, move_file, sanitize_rel};
use crate::gacha::checksum::Hasher;

const JOURNAL: &str = "done";
const UNHASHED_WRITES: usize = 8;

type Write = (usize, Vec<u8>);

fn pending(builds: Vec<Build>, journal: &Journal) -> Vec<Build> {
    let done: HashSet<String> = journal.entries();
    builds
        .into_iter()
        .filter(|b| !done.contains(&b.id))
        .collect()
}

pub async fn fetch(
    builds: &[Build],
    sources: Vec<Source>,
    staging: &Path,
    worker: Arc<dyn Worker>,
    on_progress: ProgressFn,
    is_cancelled: CancelFn,
) -> Result<()> {
    let fetched = staging.join("fetched");
    fs_err::create_dir_all(&fetched)?;
    let downloads: Vec<PlannedFile> = builds.iter().flat_map(|b| b.fetch.clone()).collect();
    if downloads.is_empty() {
        return Ok(());
    }
    apply_install(
        downloads,
        sources,
        fetched,
        Existing::TrustSize,
        Some(worker),
        on_progress,
        is_cancelled,
    )
    .await
}

pub async fn run(
    builds: Vec<Build>,
    sources: Vec<Source>,
    root: &Path,
    staging: &Path,
    worker: Arc<dyn Worker>,
    on_progress: ProgressFn,
    is_cancelled: CancelFn,
) -> Result<Vec<PlannedFile>> {
    let fetched = staging.join("fetched");
    let made = staging.join("made");
    fs_err::create_dir_all(&made)?;

    let journal = Journal::at(staging.join(JOURNAL));
    let mut builds = pending(builds, &journal);
    builds.sort_by_key(|b| Reverse(b.makes.iter().map(|f| f.size).sum::<u64>()));
    fetch(
        &builds,
        sources,
        staging,
        worker.clone(),
        on_progress.clone(),
        is_cancelled.clone(),
    )
    .await?;

    let mut waiting: HashMap<String, usize> = HashMap::new();
    for original in builds.iter().flat_map(|b| &b.originals) {
        *waiting.entry(original.path.clone()).or_default() += 1;
    }
    let progress = Progress {
        done: Arc::default(),
        total: builds.iter().flat_map(|b| &b.makes).map(|f| f.size).sum(),
        on_progress,
        is_cancelled: is_cancelled.clone(),
    };
    let mut running = stream::iter(builds)
        .map(|build| {
            let (root, fetched, made) = (root.to_path_buf(), fetched.clone(), made.clone());
            let (worker, progress) = (worker.clone(), progress.clone());
            task::spawn_blocking(move || {
                let outcome = run_one(&build, &root, &fetched, &made, &*worker, &progress);
                (build, outcome)
            })
        })
        .buffer_unordered(cpu_threads().min(4));

    let mut ready: Vec<String> = Vec::new();
    let mut failed = Vec::new();
    while let Some(finished) = running.next().await {
        let (build, outcome) = finished?;
        if is_cancelled() && outcome.is_err() {
            continue;
        }
        for original in &build.originals {
            if let Some(left) = waiting.get_mut(&original.path) {
                *left -= 1;
            }
        }
        match outcome {
            Ok(()) => {
                journal.record(&build.id)?;
                ready.extend(build.makes.into_iter().map(|f| f.path));
                for file in &build.fetch {
                    let _ = fs_err::remove_file(fetched.join(sanitize_rel(&file.path)));
                }
            }
            Err(e) => {
                tracing::warn!("building {} failed, downloading its files: {e:#}", build.id);
                for file in &build.makes {
                    let _ = fs_err::remove_file(made.join(sanitize_rel(&file.path)));
                }
                failed.extend(build.makes);
            }
        }
        release(&mut ready, &waiting, &made, root);
    }
    drop(running);
    if !is_cancelled() {
        move_dir_all(&made, root)?;
    }
    Ok(failed)
}

#[derive(Clone)]
struct Progress {
    done: Arc<AtomicU64>,
    total: u64,
    on_progress: ProgressFn,
    is_cancelled: CancelFn,
}

impl Progress {
    fn on_write(&self, hashing: SyncSender<Write>) -> OnWrite {
        let progress = self.clone();
        Box::new(move |output, data| {
            if (progress.is_cancelled)() {
                bail!("interrupted");
            }
            hashing.send((output, data.to_vec()))?;
            let bytes = data.len() as u64;
            let done = progress.done.fetch_add(bytes, Ordering::Relaxed) + bytes;
            (progress.on_progress)(ProgressReport {
                stage: Stage::Patching,
                current: 0,
                total: 0,
                bytes_done: done.min(progress.total),
                bytes_total: progress.total,
            });
            Ok(())
        })
    }
}

fn run_one(
    build: &Build,
    root: &Path,
    fetched: &Path,
    made: &Path,
    worker: &dyn Worker,
    progress: &Progress,
) -> Result<()> {
    if (progress.is_cancelled)() {
        bail!("interrupted");
    }
    let refs = |files: &[PlannedFile]| -> Vec<FileRef> {
        files
            .iter()
            .map(|f| FileRef {
                path: f.path.clone(),
                size: f.size,
            })
            .collect()
    };
    let files = Files {
        fetched: refs(&build.fetch),
        originals: build.originals.clone(),
        outputs: refs(&build.makes),
    };
    let inputs = files
        .fetched
        .iter()
        .map(|f| open_input(fetched, f))
        .chain(files.originals.iter().map(|f| open_input(root, f)))
        .collect::<Result<_>>()?;
    let outputs = files
        .outputs
        .iter()
        .map(|f| Ok((create_output(made, f)?, f.size)))
        .collect::<Result<_>>()?;

    let (written, hashers) = hash_writes(&build.makes);
    let built = worker.build(
        &build.id,
        files,
        Workshop::new(inputs, outputs, progress.on_write(written)),
    );
    let hashers = hashers.join().map_err(|_| anyhow!("hashing panicked"))?;
    built?;
    for (file, hasher) in build.makes.iter().zip(hashers) {
        let path = made.join(sanitize_rel(&file.path));
        let whole = fs_err::metadata(&path).is_ok_and(|meta| meta.len() == file.size);
        if !whole || !hasher.finish_matches(&file.hash) {
            bail!("{} came out wrong", file.path);
        }
    }
    Ok(())
}

fn hash_writes(makes: &[PlannedFile]) -> (SyncSender<Write>, JoinHandle<Vec<Hasher>>) {
    let mut hashers: Vec<Hasher> = makes.iter().map(|f| Hasher::like(&f.hash)).collect();
    let (written, writes) = sync_channel::<Write>(UNHASHED_WRITES);
    let hashing = thread::spawn(move || {
        for (output, data) in writes {
            hashers[output].update(&data);
        }
        hashers
    });
    (written, hashing)
}

fn open_input(dir: &Path, file: &FileRef) -> Result<File> {
    let input = File::open(dir.join(sanitize_rel(&file.path)))?;
    let size = input.metadata()?.len();
    if size != file.size {
        bail!("{} is {size} bytes, expected {}", file.path, file.size);
    }
    Ok(input)
}

fn create_output(dir: &Path, file: &FileRef) -> Result<File> {
    let path: PathBuf = dir.join(sanitize_rel(&file.path));
    fs_err::create_dir_all(path.parent().context("output has no folder")?)?;
    Ok(File::create(path)?)
}

fn release(ready: &mut Vec<String>, waiting: &HashMap<String, usize>, made: &Path, root: &Path) {
    ready.retain(|path| {
        if waiting.get(path).is_some_and(|left| *left > 0) {
            return true;
        }
        let rel = sanitize_rel(path);
        move_file(&made.join(&rel), &root.join(&rel)).is_err()
    });
}
