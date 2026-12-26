use std::io::{BufRead, BufReader, IsTerminal, Write, stdout};
use std::os::fd::OwnedFd;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result};
use fs_err::{File, OpenOptions};
use nix::unistd::setsid;

use super::log;
use crate::app_settings::AppSettings;
use crate::media::slugify;
use crate::{game_logs, log_files};

const FOLLOW_INTERVAL: Duration = Duration::from_millis(250);
const MAX_BATCH: usize = 4096;

pub(crate) fn own_session(cmd: &mut Command) {
    unsafe {
        cmd.pre_exec(|| {
            setsid()?;
            Ok(())
        });
    }
}

pub fn spawn_detached(mut cmd: Command, name: &str, follow_as: Option<&str>) -> Result<()> {
    cmd.stdin(Stdio::null());
    own_session(&mut cmd);

    let log_path = if follow_as.is_some() || AppSettings::load().behavior.save_game_logs {
        log_to_file(&mut cmd, name)
            .inspect_err(|e| tracing::warn!("run log: {e}"))
            .ok()
    } else {
        None
    };

    cmd.spawn()?;
    if let Some((id, path)) = follow_as.zip(log_path) {
        follow(id.to_string(), path)?;
    }
    Ok(())
}

// mitsuki quits right after so it cant carry the output itself
fn log_to_file(cmd: &mut Command, name: &str) -> Result<PathBuf> {
    let path = log_files::next_log_path(&log_files::runs_logs_dir(), &slugify(name))?;
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    for line in log::command_header(name, cmd) {
        writeln!(file, "{line}")?;
    }
    let output = if stdout().is_terminal() {
        tee_to(&path)?
    } else {
        file.into_parts().0.into()
    };
    cmd.stdout(output.try_clone()?);
    cmd.stderr(output);
    Ok(path)
}

fn tee_to(path: &Path) -> Result<OwnedFd> {
    let mut tee = Command::new("tee");
    tee.arg("-a").arg(path).stdin(Stdio::piped());
    own_session(&mut tee);
    let stdin = tee.spawn()?.stdin.take().context("tee has no stdin")?;
    Ok(stdin.into())
}

fn follow(id: String, path: PathBuf) -> Result<()> {
    let mut reader = BufReader::new(File::open(path)?);
    thread::spawn(move || {
        let mut partial = Vec::new();
        loop {
            match read_lines(&mut reader, &mut partial) {
                Ok(lines) if lines.is_empty() => thread::sleep(FOLLOW_INTERVAL),
                Ok(lines) => game_logs::append_lines(&id, lines),
                Err(e) => {
                    tracing::warn!("run log: {e}");
                    return;
                }
            }
        }
    });
    Ok(())
}

fn read_lines(reader: &mut impl BufRead, partial: &mut Vec<u8>) -> std::io::Result<Vec<String>> {
    let mut lines = Vec::new();
    while lines.len() < MAX_BATCH && reader.read_until(b'\n', partial)? > 0 {
        if partial.last() != Some(&b'\n') {
            break;
        }
        lines.push(String::from_utf8_lossy(partial).trim_end().to_string());
        partial.clear();
    }
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_written_lines_wait_for_their_end() {
        let mut partial = Vec::new();
        let first = read_lines(&mut &b"one\r\ntw"[..], &mut partial).unwrap();
        assert_eq!(first, ["one"]);
        let second = read_lines(&mut &b"o\nbad \xff\n"[..], &mut partial).unwrap();
        assert_eq!(second, ["two", "bad \u{fffd}"]);
        assert!(partial.is_empty());
    }
}
