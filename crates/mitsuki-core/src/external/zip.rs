use std::io::{BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

use crate::downloads::io_stats::track_child;

pub fn extract(
    first_part: &Path,
    dest: &Path,
    password: Option<&str>,
    mut on_percent: impl FnMut(f64),
) -> Result<()> {
    fs_err::create_dir_all(dest)?;
    let whole_zip = first_part.extension().is_some_and(|ext| ext == "zip");
    if whole_zip && let Ok(unzip) = which::which("unzip") {
        let mut command = Command::new(unzip);
        command.args(["-o", "-q"]);
        if let Some(password) = password {
            command.arg("-P").arg(password);
        }
        let output = command
            .arg(first_part)
            .arg("-d")
            .arg(dest)
            .stdin(Stdio::null())
            .output()
            .context("running unzip")?;
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        tracing::warn!("unzip failed, trying 7z: {}", stderr.trim());
    }

    let sevenzip = which::which("7z")
        .or_else(|_| which::which("7za"))
        .context("7z not found. Install p7zip-full (apt), 7zip (pacman) or p7zip (dnf)")?;
    let mut command = Command::new(sevenzip);
    command
        .arg("x")
        .arg(first_part)
        .arg(format!("-o{}", dest.display()))
        .args(["-aoa", "-bso0", "-bsp1"]);
    if let Some(password) = password {
        command.arg(format!("-p{password}"));
    }
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("running 7z")?;
    track_child(child.id());

    if let Some(stdout) = child.stdout.take() {
        let mut reader = BufReader::new(stdout);
        let mut buffer = [0u8; 4096];
        let mut last = -1.0;
        while let Ok(n) = reader.read(&mut buffer)
            && n > 0
        {
            if let Some(percent) = last_percent(&String::from_utf8_lossy(&buffer[..n]))
                && percent != last
            {
                last = percent;
                on_percent(percent);
            }
        }
    }
    let status = child.wait().context("waiting for 7z")?;
    if !status.success() {
        bail!("7z extraction failed with {status}");
    }
    Ok(())
}

fn last_percent(text: &str) -> Option<f64> {
    text.split('%')
        .rev()
        .skip(1)
        .find_map(|before| {
            let start = before
                .rfind(|c: char| !(c.is_ascii_digit() || c == '.'))
                .map_or(0, |at| at + 1);
            before[start..].parse::<f64>().ok()
        })
        .filter(|percent| (0.0..=100.0).contains(percent))
}
