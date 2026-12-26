// epic installs via the legendary cli, https://github.com/derrod/legendary

use anyhow::{Result, anyhow};
use async_trait::async_trait;
use std::collections::HashSet;
use std::iter;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};

use super::{legendary_async, repair_file, resume_file};
use crate::downloads::io_stats::track_child;
use crate::downloads::limits::StoreLimits;
use crate::downloads::proc_tree::shutdown;
use crate::downloads::proxy;
use crate::downloads::rate::{RateMeter, seeded_update};
use crate::downloads::session::SessionTally;
use crate::downloads::{
    ControlSignal, DownloadEntry, DownloadSource, DownloadStatus, check_control, report_progress,
    set_display_name, set_status,
};
use crate::store::size_text;

pub struct LegendarySource;

#[async_trait]
impl DownloadSource for LegendarySource {
    fn cleanup_state(&self, entry: &DownloadEntry) {
        let dlcs = installed_dlc_ids(&entry.app_id);
        for app_name in iter::once(&entry.app_id).chain(&entry.dlcs).chain(&dlcs) {
            for state in [resume_file(app_name), repair_file(app_name)] {
                if !state.exists() {
                    continue;
                }
                if let Err(e) = fs_err::remove_file(&state) {
                    tracing::error!("failed to clear resume state: {e}");
                } else {
                    tracing::debug!("cleared {}", state.display());
                }
            }
        }
    }

    fn supports_repair(&self) -> bool {
        true
    }

    async fn install(&self, entry: &DownloadEntry) -> Result<()> {
        if let Some(info) = super::find_installed_info(&entry.app_id)
            && !info.install_path.exists()
        {
            tracing::warn!(
                "stale installed.json entry for {} - clearing before reinstall",
                entry.app_id
            );
            let _ = legendary_async()?
                .args(["-y", "uninstall", &entry.app_id, "--keep-files"])
                .output()
                .await;
        }

        if let Err(e) = fs_err::create_dir_all(&entry.install_path) {
            return Err(anyhow!(
                "failed to create install dir {}: {e}",
                entry.install_path.display()
            ));
        }

        run_download(install_command(&entry.app_id, entry)?, entry).await?;

        // legendary can exit 0 without writing installed.json, and then completion imports a game that isnt installed
        if super::find_installed_info(&entry.app_id).is_none() {
            return Err(anyhow!(
                "legendary exited cleanly but installed.json has no record for {} \u{2014} try cancelling and starting again",
                entry.app_id
            ));
        }

        let (installed, missing): (Vec<_>, Vec<_>) = entry
            .dlcs
            .iter()
            .cloned()
            .partition(|dlc| super::find_installed_info(dlc).is_some());
        run_dlcs(entry, &installed, DlcPass::Update).await?;
        run_dlcs(entry, &missing, DlcPass::Install).await
    }

    async fn update(&self, entry: &DownloadEntry) -> Result<()> {
        run_download(legendary_job("update", &entry.app_id)?, entry).await?;
        run_dlcs(entry, &installed_dlc_ids(&entry.app_id), DlcPass::Update).await
    }

    async fn repair(&self, entry: &DownloadEntry) -> Result<()> {
        run_dlcs(entry, &installed_dlc_ids(&entry.app_id), DlcPass::Repair).await?;
        run_download(legendary_job("repair", &entry.app_id)?, entry).await
    }

    async fn import_existing(&self, entry: &DownloadEntry) -> Result<()> {
        let mut import = legendary_async()?;

        // lets a game living somewhere else than installed.json says stilll import at the new path ig
        if super::find_installed_info(&entry.app_id).is_some() {
            let _ = legendary_async()?
                .args([
                    "-y",
                    "uninstall",
                    "--keep-files",
                    "--skip-uninstaller",
                    &entry.app_id,
                ])
                .output()
                .await;
        }

        let output = import
            .args(["-y", "import", "--platform", "Windows", &entry.app_id])
            .arg(&entry.install_path)
            .output()
            .await
            .map_err(|e| anyhow!("failed to run legendary import: {}", e))?;

        if !output.status.success() {
            let err = String::from_utf8_lossy(&output.stderr);
            let line = err
                .lines()
                .rev()
                .find(|l| l.contains("ERROR"))
                .or_else(|| err.lines().rev().find(|l| !l.trim().is_empty()))
                .unwrap_or("no output");
            let msg = line.splitn(2, "ERROR: ").last().unwrap_or(line).trim();
            anyhow::bail!("import failed: {}", msg);
        }

        if super::find_installed_info(&entry.app_id).is_none() {
            anyhow::bail!(
                "legendary import exited cleanly but installed.json has no record for {}",
                entry.app_id
            );
        }

        Ok(())
    }
}

#[derive(Clone, Copy)]
enum DlcPass {
    Install,
    Update,
    Repair,
}

fn installed_dlc_ids(app_name: &str) -> Vec<String> {
    super::installed_dlcs(app_name)
        .into_iter()
        .map(|dlc| dlc.id)
        .collect()
}

async fn run_dlcs(entry: &DownloadEntry, dlcs: &[String], pass: DlcPass) -> Result<()> {
    if dlcs.is_empty() || is_interrupted(entry) {
        return Ok(());
    }

    let base_files = match pass {
        DlcPass::Update => super::manifest_files(&entry.app_id).await?,
        DlcPass::Install | DlcPass::Repair => HashSet::new(),
    };

    let mut result = Ok(());
    for (i, dlc) in dlcs.iter().enumerate() {
        set_display_name(
            &entry.id,
            &format!("{} · DLC {}/{}", entry.display_name, i + 1, dlcs.len()),
        );
        result = run_dlc(entry, dlc, pass, &base_files)
            .await
            .map_err(|e| anyhow!("dlc {dlc} failed: {e:#}"));
        if result.is_err() || is_interrupted(entry) {
            break;
        }
    }
    set_display_name(&entry.id, &entry.display_name);
    result
}

async fn run_dlc(
    entry: &DownloadEntry,
    dlc: &str,
    pass: DlcPass,
    base_files: &HashSet<String>,
) -> Result<()> {
    let mut cmd = match pass {
        DlcPass::Install => return run_download(install_command(dlc, entry)?, entry).await,
        DlcPass::Repair => legendary_job("repair", dlc)?,
        DlcPass::Update if !super::manifest_files(dlc).await?.is_disjoint(base_files) => {
            let mut cmd = legendary_job("repair", dlc)?;
            cmd.arg("--repair-and-update");
            cmd
        }
        DlcPass::Update => legendary_job("update", dlc)?,
    };

    let tags = super::installed_record(&entry.app_id)
        .map(|r| r.install_tags)
        .unwrap_or_default();
    for tag in &tags {
        cmd.args(["--install-tag", tag]);
    }
    run_download(cmd, entry).await
}

fn legendary_job(verb: &str, app_name: &str) -> Result<Command> {
    let mut cmd = legendary_async()?;
    cmd.args([verb, app_name, "-y", "--skip-sdl", "--skip-dlcs"]);
    Ok(cmd)
}

fn install_command(app_name: &str, entry: &DownloadEntry) -> Result<Command> {
    let path = &entry.install_path;
    let base_path = path
        .parent()
        .ok_or_else(|| anyhow!("install path has no parent directory: {}", path.display()))?;
    let game_folder = path
        .file_name()
        .ok_or_else(|| anyhow!("install path has no final component: {}", path.display()))?;

    let mut cmd = legendary_job("install", app_name)?;
    cmd.args(["--platform", "Windows", "--base-path"])
        .arg(base_path)
        .arg("--game-folder")
        .arg(game_folder);
    Ok(cmd)
}

fn is_interrupted(entry: &DownloadEntry) -> bool {
    check_control(&entry.id) != ControlSignal::None
}

async fn run_download(mut cmd: Command, entry: &DownloadEntry) -> Result<()> {
    if is_interrupted(entry) {
        return Ok(());
    }

    cmd.args(StoreLimits::epic().args())
        .envs(proxy::env_vars().await)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true);

    let child = cmd
        .spawn()
        .map_err(|e| anyhow!("failed to spawn legendary: {}", e))?;

    run_with_progress(child, entry).await
}

async fn run_with_progress(mut child: Child, entry: &DownloadEntry) -> Result<()> {
    if let Some(pid) = child.id() {
        track_child(pid);
    }
    let stdout = child.stdout.take().expect("stdout piped");
    let stderr = child.stderr.take().expect("stderr piped");
    let mut out_lines = BufReader::new(stdout).split(b'\r');
    let mut err_lines = BufReader::new(stderr).lines();

    let mut tally = SessionTally::new(entry.bytes_total);
    let mut meter: Option<RateMeter> = None;

    let mut control_tick = tokio::time::interval(std::time::Duration::from_millis(250));
    control_tick.tick().await;

    let mut verifying = false;
    let mut handle = |line: &str| -> bool {
        if let Some(pct) = verify_percent(line) {
            if !verifying {
                set_status(&entry.id, DownloadStatus::Verifying);
                verifying = true;
            }
            report_progress(&entry.id, pct, 0, 0, 0);
            return true;
        }
        let parsed = feed_line(&mut tally, line);
        if parsed && let Some((pct, done, total)) = tally.snapshot() {
            if verifying {
                set_status(&entry.id, DownloadStatus::Downloading);
                verifying = false;
            }
            let speed = seeded_update(&mut meter, tally.session_done());
            report_progress(&entry.id, pct, done, total, speed);
        }
        parsed
    };

    loop {
        tokio::select! {
            line = out_lines.next_segment() => {
                match line {
                    Ok(Some(l)) => {
                        handle(&String::from_utf8_lossy(&l));
                    }
                    Ok(None) | Err(_) => break,
                }
            }
            line = err_lines.next_line() => {
                match line {
                    Ok(Some(l)) => {
                        if !handle(&l) {
                            tracing::debug!("{}", l);
                        }
                    }
                    Ok(None) | Err(_) => break,
                }
            }
            _ = control_tick.tick() => {
                if is_interrupted(entry) {
                    shutdown(&mut child).await;
                    return Ok(());
                }
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| anyhow!("legendary wait failed: {}", e))?;

    if !status.success() {
        return Err(anyhow!("legendary exited with status: {}", status));
    }

    Ok(())
}

fn verify_percent(line: &str) -> Option<f64> {
    let (_, progress) = line.split_once("Verification progress:")?;
    let (_, percent) = progress.split_once('(')?;
    percent.split_once('%')?.0.parse().ok()
}

fn feed_line(tally: &mut SessionTally, line: &str) -> bool {
    if let Some(bytes) = size_text::parse_labeled(line, "Download size:") {
        tally.set_session_total(bytes);
        return true;
    }
    if let Some(bytes) = size_text::parse_labeled(line, "Downloaded:") {
        tally.set_session_done(bytes);
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    #[test]
    fn legendary_resume_lines_feed_the_tally() {
        let size = "[cli] INFO: Download size: 600.00 MiB (Compression savings: 12.0%)";
        let downloaded = "[DLManager] INFO: - Downloaded: 100.00 MiB, Written: 120.00 MiB";
        let install = "[cli] INFO: Install size: 1400.00 MiB";
        let mut tally = SessionTally::new(1000 * MIB);
        assert!(feed_line(&mut tally, size));
        assert!(feed_line(&mut tally, downloaded));
        assert!(!feed_line(&mut tally, install));
        assert_eq!(tally.snapshot(), Some((50.0, 500 * MIB, 1000 * MIB)));
    }

    #[test]
    fn verify_lines_report_a_percentage() {
        let line = "Verification progress: 12/754 (37.5%) [812.4 MiB/s]\t";
        assert_eq!(verify_percent(line), Some(37.5));
        assert_eq!(
            verify_percent("[cli] INFO: Download size: 600.00 MiB"),
            None
        );
    }
}
