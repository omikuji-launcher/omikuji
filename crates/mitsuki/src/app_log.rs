use fs_err::File;
use std::backtrace::Backtrace;
use std::borrow::Cow;
use std::ffi::{CStr, c_char, c_int};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use tracing::Level;
use tracing_subscriber::filter::{EnvFilter, FilterExt, Targets, filter_fn};
use tracing_subscriber::fmt::{
    self,
    writer::{MakeWriter, OptionalWriter},
};
use tracing_subscriber::prelude::*;

use mitsuki_core::{log_files, system_info};

use crate::log_fmt::ShortTarget;

const STEM: &str = "mitsuki";
const MAX_BYTES: u64 = 64 * 1024 * 1024;

// these already reach stderr through qt's own handler and the default panic hook
const QT_TARGET: &str = "qt";
const PANIC_TARGET: &str = "panic";

const QT_DEBUG: c_int = 0;
const QT_WARNING: c_int = 1;
const QT_INFO: c_int = 4;

unsafe extern "C" {
    fn mitsuki_install_qt_log();
    fn mitsuki_uninstall_qt_log();
}

struct SessionLog {
    file: File,
    path: PathBuf,
    written: AtomicU64,
}

impl Write for &SessionLog {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let len = buf.len() as u64;
        let before = self.written.fetch_add(len, Ordering::Relaxed);
        if before >= MAX_BYTES {
            return Ok(buf.len());
        }
        (&self.file).write_all(buf)?;
        if before + len >= MAX_BYTES {
            (&self.file)
                .write_all(b"log size cap reached, the rest of this session is not written\n")?;
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        (&self.file).flush()
    }
}

static SESSION: OnceLock<SessionLog> = OnceLock::new();

pub fn session_path() -> Option<&'static Path> {
    SESSION.get().map(|log| log.path.as_path())
}

struct SessionWriter;

impl<'a> MakeWriter<'a> for SessionWriter {
    type Writer = OptionalWriter<&'a SessionLog>;

    fn make_writer(&'a self) -> Self::Writer {
        SESSION.get().into()
    }
}

pub fn init() {
    let stderr_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("warn"))
        .and(filter_fn(|meta| {
            !matches!(meta.target(), QT_TARGET | PANIC_TARGET)
        }));
    let file_filter = Targets::new()
        .with_target("mitsuki", Level::DEBUG)
        .with_target("mitsuki_core", Level::DEBUG)
        .with_target(QT_TARGET, Level::DEBUG)
        .with_target(PANIC_TARGET, Level::ERROR)
        .with_default(Level::WARN);

    tracing_subscriber::registry()
        .with(
            fmt::layer()
                .event_format(ShortTarget)
                .with_filter(stderr_filter),
        )
        .with(
            fmt::layer()
                .event_format(ShortTarget)
                .with_ansi(false)
                .with_writer(SessionWriter)
                .with_filter(file_filter),
        )
        .init();
}

pub fn start_session() {
    let path = match log_files::next_log_path(&log_files::app_logs_dir(), STEM) {
        Ok(path) => path,
        Err(e) => {
            tracing::warn!("{e}");
            return;
        }
    };
    let file = match File::create(&path) {
        Ok(file) => file,
        Err(e) => {
            tracing::warn!("{e}");
            return;
        }
    };
    let log = SessionLog {
        file,
        path: path.clone(),
        written: AtomicU64::new(0),
    };
    if SESSION.set(log).is_err() {
        return;
    }

    install_panic_hook();
    unsafe { mitsuki_install_qt_log() };
    tracing::info!(
        "mitsuki {} session log at {}",
        env!("CARGO_PKG_VERSION"),
        path.display()
    );
    std::thread::spawn(|| tracing::info!("system:\n{}", system_report()));
}

pub fn detach_qt_log() {
    unsafe { mitsuki_uninstall_qt_log() };
}

pub fn system_report() -> String {
    let qt = option_env!("MITSUKI_QT_VERSION").unwrap_or("unknown");
    system_info::report(env!("CARGO_PKG_VERSION"), qt)
}

fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!(target: PANIC_TARGET, "{info}\n{}", Backtrace::force_capture());
        default_hook(info);
    }));
}

fn c_text<'a>(ptr: *const c_char) -> Cow<'a, str> {
    if ptr.is_null() {
        return Cow::Borrowed("");
    }
    unsafe { CStr::from_ptr(ptr) }.to_string_lossy()
}

#[unsafe(no_mangle)]
pub extern "C" fn mitsuki_qt_log_message(
    level: c_int,
    category: *const c_char,
    message: *const c_char,
) {
    let category = c_text(category);
    let message = c_text(message);
    match level {
        QT_DEBUG => tracing::debug!(target: QT_TARGET, "{category}: {message}"),
        QT_INFO => tracing::info!(target: QT_TARGET, "{category}: {message}"),
        QT_WARNING => tracing::warn!(target: QT_TARGET, "{category}: {message}"),
        _ => tracing::error!(target: QT_TARGET, "{category}: {message}"),
    }
}
