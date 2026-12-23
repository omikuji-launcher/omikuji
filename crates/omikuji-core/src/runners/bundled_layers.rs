use crate::dll_packs::{self, DllKind, Layer};
use crate::library::Game;
use anyhow::Result;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn bundle_dirs(runner_dir: &Path, kind: DllKind) -> Option<(PathBuf, Option<PathBuf>)> {
    let bundle = runner_dir.join("files/lib/wine").join(kind.bundle_subdir());
    if !bundle.is_dir() {
        return None;
    }
    let pe64 = bundle.join("x86_64-windows");
    if pe64.is_dir() {
        let pe32 = bundle.join("i386-windows");
        return Some((pe64, pe32.is_dir().then_some(pe32)));
    }
    let classic64 = runner_dir
        .join("files/lib64/wine")
        .join(kind.bundle_subdir());
    let dir64 = if classic64.is_dir() {
        classic64
    } else {
        bundle.clone()
    };
    Some((dir64, Some(bundle)))
}

pub fn apply_for_launch(
    runner_dir: &Path,
    game: &Game,
    env: &HashMap<String, String>,
) -> Result<()> {
    let Some(prefix) = env.get("WINEPREFIX").map(PathBuf::from) else {
        return Ok(());
    };
    let system32 = prefix.join("drive_c/windows/system32");
    if !system32.is_dir() {
        return Ok(());
    }
    let syswow64 = prefix.join("drive_c/windows/syswow64");
    for k in DllKind::ALL {
        if matches!(dll_packs::resolved_layer(game, k), Layer::Pack(_)) {
            continue;
        }
        let Some((src64, src32)) = bundle_dirs(runner_dir, k) else {
            continue;
        };
        dll_packs::copy_dll_dir(&src64, &system32)?;
        if let (Some(src32), true) = (src32, syswow64.is_dir()) {
            dll_packs::copy_dll_dir(&src32, &syswow64)?;
        }
    }
    Ok(())
}
