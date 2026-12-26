use fs_err::{DirEntry, ReadDir};
use nix::sys::statfs::{TMPFS_MAGIC, statfs};
use nix::sys::statvfs::{Statvfs, statvfs};
use std::collections::HashSet;
use std::ffi::OsStr;
use std::io::ErrorKind;
use std::iter;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

#[cfg(unix)]
pub fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(metadata) = fs_err::metadata(path) {
        let mode = metadata.permissions().mode();
        mode & 0o111 != 0
    } else {
        false
    }
}

#[cfg(not(unix))]
pub fn is_executable(_path: &Path) -> bool {
    true
}

const WINDOWS_EXTENSIONS: [&str; 5] = ["exe", "bat", "cmd", "msi", "com"];

pub fn is_windows_executable(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| WINDOWS_EXTENSIONS.iter().any(|w| e.eq_ignore_ascii_case(w)))
}

fn nearest_existing(path: &Path) -> Option<&Path> {
    path.ancestors().find(|p| p.exists())
}

fn disk_stats(path: &Path) -> Option<Statvfs> {
    let existing = nearest_existing(path)?;
    statvfs(existing)
        .inspect_err(|e| tracing::error!("statvfs failed for {}: {}", existing.display(), e))
        .ok()
}

pub fn disk_free_space(path: &Path) -> u64 {
    disk_stats(path).map_or(0, |stat| stat.fragment_size() * stat.blocks_available())
}

pub fn disk_total_space(path: &Path) -> u64 {
    disk_stats(path).map_or(0, |stat| stat.fragment_size() * stat.blocks())
}

pub fn is_tmpfs(path: &Path) -> bool {
    nearest_existing(path)
        .is_some_and(|p| statfs(p).is_ok_and(|fs| fs.filesystem_type() == TMPFS_MAGIC))
}

pub fn find_executable_in_paths(names: &[&str], extra_paths: &[&str]) -> Option<PathBuf> {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in path_var.split(':') {
            for name in names {
                let full_path = Path::new(dir).join(name);
                if full_path.exists() && is_executable(&full_path) {
                    return Some(full_path);
                }
            }
        }
    }
    for path in extra_paths {
        let expanded = shellexpand::tilde(path);
        let p = Path::new(expanded.as_ref());
        if p.exists() && is_executable(p) {
            return Some(p.to_path_buf());
        }
    }
    None
}

pub fn set_executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs_err::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

pub(crate) fn replace_via_tmp(
    path: &Path,
    write: impl FnOnce(&Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs_err::create_dir_all(parent)?;
    }
    let tmp = match path.extension() {
        Some(ext) => path.with_extension(format!("{}.tmp", ext.to_string_lossy())),
        None => path.with_extension("tmp"),
    };
    write(&tmp)?;
    fs_err::rename(&tmp, path)
}

pub fn write_atomic(path: &Path, body: impl AsRef<[u8]>) -> std::io::Result<()> {
    replace_via_tmp(path, |tmp| fs_err::write(tmp, body))
}

pub fn write_executable_atomic(path: &Path, body: impl AsRef<[u8]>) -> std::io::Result<()> {
    replace_via_tmp(path, |tmp| {
        fs_err::write(tmp, body)?;
        set_executable(tmp)
    })
}

pub fn walk(root: &Path) -> impl Iterator<Item = DirEntry> {
    let mut pending = vec![root.to_path_buf()];
    let mut current: Option<ReadDir> = None;
    iter::from_fn(move || {
        loop {
            match current.as_mut().and_then(Iterator::next) {
                Some(Ok(entry)) => {
                    if entry.file_type().is_ok_and(|t| t.is_dir()) {
                        pending.push(entry.path());
                    }
                    return Some(entry);
                }
                Some(Err(_)) => continue,
                None => current = fs_err::read_dir(pending.pop()?).ok(),
            }
        }
    })
}

pub fn subdirs(dir: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    fs_err::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
}

pub fn find_dirs_two_levels(root: &Path, matches: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    subdirs(root)
        .flat_map(|dir| {
            if matches(&dir) {
                vec![dir]
            } else {
                subdirs(&dir).filter(|p| matches(p)).collect()
            }
        })
        .collect()
}

pub fn resolve_windows_path(root: &Path, rel: &str) -> PathBuf {
    rel.split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
        .fold(root.to_path_buf(), |dir, part| {
            find_entry_ignoring_case(&dir, part).unwrap_or_else(|| dir.join(part))
        })
}

fn find_entry_ignoring_case(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.exists() {
        return Some(exact);
    }
    fs_err::read_dir(dir)
        .ok()?
        .flatten()
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name))
        .map(|e| e.path())
}

pub fn find_file_named(root: &Path, name: &str) -> Option<PathBuf> {
    walk(root)
        .find(|e| e.file_name() == name && e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
}

pub fn sanitize_rel(rel: &str) -> PathBuf {
    rel.split(['/', '\\'])
        .filter(|p| !p.is_empty() && *p != "." && *p != "..")
        .collect()
}

pub fn matching_dirs(root: &Path, pattern: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![root.to_path_buf()];
    for part in pattern.iter().filter_map(OsStr::to_str) {
        let Some((prefix, suffix)) = part.split_once('*') else {
            dirs = dirs.into_iter().map(|d| d.join(part)).collect();
            continue;
        };
        dirs = dirs
            .iter()
            .filter_map(|d| fs_err::read_dir(d).ok())
            .flat_map(|entries| entries.flatten())
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter(|e| {
                e.file_name()
                    .to_str()
                    .and_then(|name| name.strip_prefix(prefix))
                    .is_some_and(|rest| rest.ends_with(suffix))
            })
            .map(|e| e.path())
            .collect();
    }
    dirs.retain(|d| d.is_dir());
    dirs
}

pub fn dir_size(path: &Path) -> u64 {
    walk(path)
        .filter_map(|e| e.metadata().ok())
        .filter(|meta| meta.is_file())
        .map(|meta| meta.len())
        .sum()
}

pub fn disk_usage(path: &Path) -> u64 {
    let mut seen = HashSet::new();
    walk(path)
        .filter_map(|e| e.metadata().ok())
        .filter(|meta| meta.nlink() < 2 || seen.insert((meta.dev(), meta.ino())))
        .map(|meta| meta.blocks() * 512)
        .sum()
}

pub fn create_parent(path: &Path) -> std::io::Result<()> {
    match path.parent() {
        Some(parent) => fs_err::create_dir_all(parent),
        None => Ok(()),
    }
}

pub fn remove_all(path: &Path) -> std::io::Result<()> {
    let removed = if path.is_dir() {
        fs_err::remove_dir_all(path)
    } else {
        fs_err::remove_file(path)
    };
    match removed {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

pub fn move_file(src: &Path, dst: &Path) -> std::io::Result<()> {
    create_parent(dst)?;
    if fs_err::rename(src, dst).is_ok() {
        return Ok(());
    }
    fs_err::copy(src, dst)?;
    fs_err::remove_file(src)
}

pub fn move_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs_err::create_dir_all(dst)?;
    for entry in fs_err::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            move_dir_all(&from, &to)?;
            let _ = fs_err::remove_dir(&from);
        } else {
            move_file(&from, &to)?;
        }
    }
    Ok(())
}

pub fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs_err::create_dir_all(dst)?;
    for entry in fs_err::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let to = dst.join(entry.file_name());
        if ty.is_symlink() {
            let target = fs_err::read_link(entry.path())?;
            fs_err::os::unix::fs::symlink(target, &to)?;
        } else if ty.is_dir() {
            copy_dir_all(&entry.path(), &to)?;
        } else {
            fs_err::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_usage_skips_holes_and_counts_hardlinks_once() {
        let dir = tempfile::tempdir().unwrap();
        let sparse = fs_err::File::create(dir.path().join("sparse")).unwrap();
        sparse.set_len(4 << 20).unwrap();
        fs_err::write(dir.path().join("data"), vec![1u8; 64 << 10]).unwrap();
        fs_err::hard_link(dir.path().join("data"), dir.path().join("link")).unwrap();

        let apparent = dir_size(dir.path());
        let used = disk_usage(dir.path());
        assert_eq!(apparent, (4 << 20) + 2 * (64 << 10));
        assert!(used >= 64 << 10);
        assert!(used < 2 * (64 << 10) + (64 << 10));
    }
}
