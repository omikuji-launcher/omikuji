use anyhow::{Result, anyhow};
use fs_err::File;
use futures_util::stream::{self, StreamExt};
use mitsuki_module::plan::{PatchSet, PatchedFile, Source};
use reqwest::header::RANGE;
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::AsyncWriteExt;

use crate::components;
use crate::downloads::limits::GachaLimits;
use crate::downloads::throttle;
use crate::external::hpatchz;
use crate::fs_util::{create_parent, sanitize_rel};
use crate::gacha::checksum::{self, Hash};
use crate::http::{self, ResponseExt};

pub(super) const DEFAULT_RETRIES: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Verifying,
    Downloading,
    Patching,
    Deleting,
}

#[derive(Debug, Clone, Copy)]
pub struct ProgressReport {
    pub stage: Stage,
    pub current: u64,
    pub total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
}

pub type ProgressFn = Arc<dyn Fn(ProgressReport) + Send + Sync + 'static>;
pub type CancelFn = Arc<dyn Fn() -> bool + Send + Sync + 'static>;

#[derive(Clone)]
struct FileTask {
    seq: usize,
    url: String,
    artifact: PathBuf,
    file: PatchedFile,
}

impl FileTask {
    fn target_path(&self, game_dir: &Path) -> PathBuf {
        game_dir.join(sanitize_rel(&self.file.path))
    }

    fn original_path(&self, game_dir: &Path) -> Option<PathBuf> {
        let original = self.file.original.as_ref()?;
        Some(game_dir.join(sanitize_rel(&original.path)))
    }

    fn tmp_src_filename(&self) -> String {
        format!("{}-{}.tmp", self.seq, self.file.hash.hex())
    }

    fn tmp_out_filename(&self) -> String {
        format!("{}-{}.tmp.out", self.seq, self.file.hash.hex())
    }

    fn range_header(&self) -> String {
        let start = self.file.patch_offset;
        let end = start + self.file.patch_size.saturating_sub(1);
        format!("bytes={start}-{end}")
    }
}

fn build_tasks(
    set: &PatchSet,
    source: &Source,
    game_dir: &Path,
    patches_dir: &Path,
) -> Vec<FileTask> {
    set.files
        .iter()
        .enumerate()
        .map(|(seq, file)| FileTask {
            seq,
            url: source.url_for(&file.patch),
            artifact: if source.local {
                game_dir
                    .join(sanitize_rel(&source.url))
                    .join(sanitize_rel(&file.patch))
            } else {
                patches_dir.join(artifact_filename(file))
            },
            file: file.clone(),
        })
        .collect()
}

fn artifact_filename(file: &PatchedFile) -> String {
    let patch = file.patch.replace('/', "_");
    let hex = file.hash.hex();
    if file.original.is_some() {
        format!("{patch}-{hex}.hdiff")
    } else {
        format!("{hex}.bin")
    }
}

fn files_temp(temp_root: &Path, set_name: &str) -> PathBuf {
    temp_root.join(format!("updating-{}", set_name))
}

fn patches_temp(temp_root: &Path, set_name: &str) -> PathBuf {
    files_temp(temp_root, set_name).join("patches")
}

fn ensure_temp_dirs(temp_root: &Path, set_name: &str) -> std::io::Result<()> {
    fs_err::create_dir_all(files_temp(temp_root, set_name))?;
    fs_err::create_dir_all(patches_temp(temp_root, set_name))?;
    Ok(())
}

fn check_file(path: &Path, expected_size: u64, expected: &Hash) -> Result<bool> {
    let Ok(meta) = fs_err::metadata(path) else {
        return Ok(false);
    };
    if meta.len() != expected_size {
        return Ok(false);
    }
    checksum::matches(path, expected)
}

fn hash_of(path: &Path, like: &Hash) -> String {
    checksum::of_file(path, like).unwrap_or_else(|_| "<unreadable>".into())
}

fn add_user_write_perm(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    let mut perms = fs_err::metadata(path)?.permissions();
    if perms.readonly() {
        let mode = perms.mode() | 0o200;
        perms.set_mode(mode);
        fs_err::set_permissions(path, perms)?;
    }
    Ok(())
}

fn finalize_file(tmp: &Path, target: &Path, size: u64, hash: &Hash) -> Result<()> {
    if !check_file(tmp, size, hash)? {
        return Err(anyhow!(
            "file hash mismatch for {}: expected {}, got {}",
            tmp.display(),
            hash.hex(),
            hash_of(tmp, hash)
        ));
    }
    create_parent(target)?;
    add_user_write_perm(target)?;
    fs_err::copy(tmp, target)?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Payload {
    Raw(u64),
    Zstd(u64),
}

impl Payload {
    fn len(self) -> u64 {
        match self {
            Self::Raw(len) | Self::Zstd(len) => len,
        }
    }
}

fn hdiff13_payload(reader: &mut impl Read) -> Option<Payload> {
    let mut buf = Vec::new();
    reader.take(128).read_to_end(&mut buf).ok()?;
    if !buf.starts_with(b"HDIFF13") {
        return None;
    }
    let header_start = buf.iter().position(|b| *b == 0)?;
    let mut cursor = Cursor::new(&buf[header_start..]);
    for _ in 0..10 {
        let _ = read_varint(&mut cursor);
    }
    let new_size = read_varint(&mut cursor).ok()?;
    let compressed_size = read_varint(&mut cursor).ok()?;
    Some(if compressed_size == 0 {
        Payload::Raw(new_size)
    } else {
        Payload::Zstd(compressed_size)
    })
}

fn read_varint<R: Read>(reader: &mut R) -> std::io::Result<u64> {
    const CONTINUE: u8 = 0b1000_0000;
    const MASK: u8 = !CONTINUE;
    let mut byte = read_u8(reader)?;
    let mut out = (byte & MASK) as u64;
    while byte & CONTINUE != 0 {
        byte = read_u8(reader)?;
        out <<= 7;
        out |= (byte & MASK) as u64;
    }
    Ok(out)
}

fn read_u8<R: Read>(reader: &mut R) -> std::io::Result<u8> {
    let mut b = [0_u8];
    reader.read_exact(&mut b)?;
    Ok(b[0])
}

fn unwrap_hdiff13(artifact: &Path, payload: Payload) -> std::io::Result<PathBuf> {
    let mut src = File::open(artifact)?;
    let file_size = src.metadata()?.len();
    src.seek(SeekFrom::Start(file_size - payload.len()))?;

    let mut tmp_name = artifact.file_name().unwrap().to_owned();
    tmp_name.push(".unwrapped");
    let tmp_path = artifact.parent().unwrap().join(tmp_name);

    let mut out = File::create(&tmp_path)?;
    out.set_len(payload.len())?;
    match payload {
        Payload::Zstd(_) => {
            std::io::copy(&mut zstd::Decoder::new(&mut src)?, &mut out)?;
        }
        Payload::Raw(_) => {
            std::io::copy(&mut src, &mut out)?;
        }
    }
    out.flush()?;
    Ok(tmp_path)
}

async fn download_artifact(
    task: &FileTask,
    bytes_done: &AtomicU64,
    on_progress: &ProgressFn,
    bytes_total: u64,
) -> Result<()> {
    let artifact_path = &task.artifact;
    let present =
        fs_err::metadata(artifact_path).is_ok_and(|meta| meta.len() == task.file.patch_size);
    if !present {
        let _ = fs_err::remove_file(artifact_path);
        http::with_retries(DEFAULT_RETRIES, |_| async {
            let result = try_download_once(task, artifact_path).await;
            if result.is_err() {
                let _ = fs_err::remove_file(artifact_path);
            }
            result
        })
        .await?;
    }
    bytes_done.fetch_add(task.file.patch_size, Ordering::SeqCst);
    on_progress(ProgressReport {
        stage: Stage::Downloading,
        current: 0,
        total: 0,
        bytes_done: bytes_done.load(Ordering::SeqCst),
        bytes_total,
    });
    Ok(())
}

async fn try_download_once(task: &FileTask, out: &Path) -> Result<()> {
    let url = task.url.clone();
    let resp = http::plain_client()
        .get(&url)
        .header(RANGE, task.range_header())
        .send()
        .await
        .map_err(|e| anyhow!("GET {} failed: {}", url, e))?
        .check()?;

    if let Some(len) = resp.content_length()
        && len != task.file.patch_size
    {
        return Err(anyhow!(
            "content-length {} != expected {}",
            len,
            task.file.patch_size
        ));
    }

    let mut file = fs_err::tokio::File::create(out).await?;
    let mut stream = resp.bytes_stream();
    let mut written: u64 = 0;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| anyhow!("stream error: {}", e))?;
        file.write_all(&chunk)
            .await
            .map_err(|e| anyhow!("write: {}", e))?;
        written += chunk.len() as u64;
        throttle::global().take(chunk.len()).await;
    }
    file.flush().await.map_err(|e| anyhow!("flush: {}", e))?;

    if written != task.file.patch_size {
        return Err(anyhow!(
            "wrote {} bytes, expected {}",
            written,
            task.file.patch_size
        ));
    }
    Ok(())
}

fn apply_file_task_blocking(
    task: &FileTask,
    game_dir: &Path,
    files_dir: &Path,
    hold_for_last: bool,
) -> Result<()> {
    let target = task.target_path(game_dir);
    if check_file(&target, task.file.size, &task.file.hash).unwrap_or(false) {
        return Ok(());
    }

    let artifact = &task.artifact;
    let effective_target = if hold_for_last {
        files_dir.join("last_file.tmp")
    } else {
        target.clone()
    };

    if let (Some(orig), Some(expected)) = (task.original_path(game_dir), &task.file.original) {
        if !check_file(&orig, expected.size, &expected.hash)? {
            return Err(anyhow!(
                "original file {} hash mismatch (expected {}, got {})",
                orig.display(),
                expected.hash.hex(),
                hash_of(&orig, &expected.hash)
            ));
        }

        let tmp_src = files_dir.join(task.tmp_src_filename());
        let tmp_out = files_dir.join(task.tmp_out_filename());

        fs_err::copy(&orig, &tmp_src).map_err(|e| anyhow!("copy orig to tmp: {}", e))?;
        hpatchz::patch(&tmp_src, artifact, &tmp_out).map_err(|e| anyhow!("hpatchz: {}", e))?;

        finalize_file(&tmp_out, &effective_target, task.file.size, &task.file.hash)?;

        let _ = fs_err::remove_file(&tmp_src);
        let _ = fs_err::remove_file(&tmp_out);
    } else {
        let mut f = File::open(artifact).map_err(|e| anyhow!("open artifact: {}", e))?;
        let blob_path = match hdiff13_payload(&mut f) {
            Some(payload) => {
                unwrap_hdiff13(artifact, payload).map_err(|e| anyhow!("unwrap HDIFF13: {}", e))?
            }
            None => artifact.clone(),
        };
        finalize_file(
            &blob_path,
            &effective_target,
            task.file.size,
            &task.file.hash,
        )?;
        if blob_path != *artifact {
            let _ = fs_err::remove_file(&blob_path);
        }
    }
    Ok(())
}

struct DownloadedPatches {
    tasks: Vec<FileTask>,
    files_dir: PathBuf,
    bytes_done: Arc<AtomicU64>,
    bytes_total: u64,
}

async fn download_patches(
    set: &PatchSet,
    source: &Source,
    game_dir: &Path,
    temp_root: &Path,
    on_progress: &ProgressFn,
    is_cancelled: &CancelFn,
) -> Result<Option<DownloadedPatches>> {
    let limits = GachaLimits::load();
    ensure_temp_dirs(temp_root, &set.name)?;

    let files_dir = files_temp(temp_root, &set.name);
    let patches_dir = patches_temp(temp_root, &set.name);

    let all_tasks = build_tasks(set, source, game_dir, &patches_dir);
    let total_before = all_tasks.len();
    let tasks: Vec<FileTask> = all_tasks
        .into_iter()
        .filter(|t| t.original_path(game_dir).is_none_or(|p| p.exists()))
        .filter(|t| !source.local || t.artifact.is_file())
        .collect();
    if total_before > tasks.len() {
        tracing::info!(
            "skipped {} patch(es) with absent originals (in-game resource cleanup)",
            total_before - tasks.len()
        );
    }
    if tasks.is_empty() {
        return Ok(None);
    }

    let bytes_total: u64 = tasks.iter().map(|t| t.file.patch_size).sum();
    let bytes_done = Arc::new(AtomicU64::new(0));
    if !source.local {
        on_progress(ProgressReport {
            stage: Stage::Downloading,
            current: 0,
            total: 0,
            bytes_done: 0,
            bytes_total,
        });

        let dl_results: Vec<Result<()>> = stream::iter(tasks.clone())
            .map(|task| {
                let bytes_done = bytes_done.clone();
                let on_progress = on_progress.clone();
                let is_cancelled = is_cancelled.clone();
                async move {
                    if is_cancelled() {
                        return Err(anyhow!("cancelled"));
                    }
                    download_artifact(&task, &bytes_done, &on_progress, bytes_total).await
                }
            })
            .buffer_unordered(limits.connections)
            .collect()
            .await;

        for r in dl_results {
            r?;
        }

        if is_cancelled() {
            return Err(anyhow!("cancelled"));
        }
    }

    Ok(Some(DownloadedPatches {
        tasks,
        files_dir,
        bytes_done,
        bytes_total,
    }))
}

pub async fn download_update(
    set: &PatchSet,
    source: &Source,
    game_dir: &Path,
    temp_root: &Path,
    on_progress: &ProgressFn,
    is_cancelled: &CancelFn,
) -> Result<()> {
    download_patches(set, source, game_dir, temp_root, on_progress, is_cancelled)
        .await
        .map(|_| ())
}

pub async fn apply_update(
    set: &PatchSet,
    source: &Source,
    game_dir: PathBuf,
    temp_root: PathBuf,
    on_progress: ProgressFn,
    is_cancelled: CancelFn,
) -> Result<()> {
    let Some(DownloadedPatches {
        tasks,
        files_dir,
        bytes_done,
        bytes_total,
    }) = download_patches(
        set,
        source,
        &game_dir,
        &temp_root,
        &on_progress,
        &is_cancelled,
    )
    .await?
    else {
        delete_listed(set, &game_dir, &on_progress, 0);
        return Ok(());
    };
    components::ensure(&components::patch_tools()).await?;
    let limits = GachaLimits::load();

    let total_files = tasks.len() as u64;
    let patched = Arc::new(AtomicU64::new(0));
    let last_task = tasks.iter().find(|t| t.file.last).cloned();
    let readers = Arc::new(Mutex::new(reclaimable(set, &tasks)));

    let patch_results: Vec<Result<()>> = stream::iter(tasks.clone())
        .map(|task| {
            let game_dir = game_dir.clone();
            let files_dir = files_dir.clone();
            let readers = readers.clone();
            let on_progress = on_progress.clone();
            let is_cancelled = is_cancelled.clone();
            let bytes_done = bytes_done.clone();
            let patched = patched.clone();
            async move {
                if is_cancelled() {
                    return Err(anyhow!("cancelled"));
                }
                let hold = task.file.last;
                tokio::task::spawn_blocking(move || {
                    apply_file_task_blocking(&task, &game_dir, &files_dir, hold)?;
                    release_original(&task, &game_dir, &readers);
                    Ok::<_, anyhow::Error>(())
                })
                .await
                .map_err(|e| anyhow!("patch task panicked: {}", e))??;

                let done = patched.fetch_add(1, Ordering::SeqCst) + 1;
                on_progress(ProgressReport {
                    stage: Stage::Patching,
                    current: done,
                    total: total_files,
                    bytes_done: bytes_done.load(Ordering::SeqCst),
                    bytes_total,
                });
                Ok(())
            }
        })
        .buffer_unordered(limits.patch_threads)
        .collect()
        .await;

    for r in patch_results {
        r?;
    }

    if is_cancelled() {
        return Err(anyhow!("cancelled"));
    }

    if let Some(last) = last_task {
        let tmp = files_dir.join("last_file.tmp");
        if tmp.exists() {
            let target = last.target_path(&game_dir);
            let last_c = last.clone();
            tokio::task::spawn_blocking(move || -> Result<()> {
                finalize_file(&tmp, &target, last_c.file.size, &last_c.file.hash)
            })
            .await
            .map_err(|e| anyhow!("last-file finalize panicked: {}", e))??;
        }
    }

    delete_listed(set, &game_dir, &on_progress, bytes_total);
    let _ = fs_err::remove_dir_all(&files_dir);

    Ok(())
}

fn delete_listed(set: &PatchSet, game_dir: &Path, on_progress: &ProgressFn, bytes_total: u64) {
    let total = set.delete.len() as u64;
    for (path, deleted) in set.delete.iter().zip(1..) {
        let _ = fs_err::remove_file(game_dir.join(sanitize_rel(path)));
        on_progress(ProgressReport {
            stage: Stage::Deleting,
            current: deleted,
            total,
            bytes_done: bytes_total,
            bytes_total,
        });
    }
}

fn reclaimable(set: &PatchSet, tasks: &[FileTask]) -> HashMap<String, usize> {
    let doomed: HashSet<&str> = set.delete.iter().map(String::as_str).collect();
    let written: HashSet<&str> = tasks.iter().map(|t| t.file.path.as_str()).collect();
    let mut readers = HashMap::new();
    for original in tasks.iter().filter_map(|t| t.file.original.as_ref()) {
        let path = original.path.as_str();
        if doomed.contains(path) && !written.contains(path) {
            *readers.entry(path.to_string()).or_default() += 1;
        }
    }
    readers
}

fn release_original(task: &FileTask, game_dir: &Path, readers: &Mutex<HashMap<String, usize>>) {
    let Some(original) = &task.file.original else {
        return;
    };
    let mut readers = readers.lock().unwrap();
    let Some(left) = readers.get_mut(&original.path) else {
        return;
    };
    *left -= 1;
    if *left == 0 {
        readers.remove(&original.path);
        let _ = fs_err::remove_file(game_dir.join(sanitize_rel(&original.path)));
    }
}

#[cfg(test)]
mod tests {
    use super::{Payload, hdiff13_payload, unwrap_hdiff13};

    #[test]
    fn unwraps_files_smaller_than_the_header_window() {
        let mut wrapped = b"HDIFF13&zstd\0".to_vec();
        wrapped.extend([0; 9]);
        wrapped.extend([5, 0]);
        wrapped.extend(b"hello");
        let payload = hdiff13_payload(&mut wrapped.as_slice()).unwrap();
        assert_eq!(payload, Payload::Raw(5));

        let dir = tempfile::tempdir().unwrap();
        let artifact = dir.path().join("tiny.bin");
        fs_err::write(&artifact, &wrapped).unwrap();
        let inner = unwrap_hdiff13(&artifact, payload).unwrap();
        assert_eq!(fs_err::read(inner).unwrap(), b"hello");
    }
}
