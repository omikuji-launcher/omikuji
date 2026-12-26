use std::env;
use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::sync::OnceLock;

use mitsuki_core::config_root;
use mitsuki_core::rename_migration::{self, Pending};

const MIGRATED_VAR: &str = "MITSUKI_MIGRATED";

static OWN_ROOT: OnceLock<Option<OsString>> = OnceLock::new();

pub fn relaunch() -> ! {
    if let Ok(exe) = env::current_exe() {
        let _ = Command::new(exe).spawn();
    }
    unsafe { libc::_exit(0) }
}

pub fn after_migration() -> ! {
    if let Ok(exe) = env::current_exe() {
        let mut command = Command::new(exe);
        command.args(env::args_os().skip(1)).env(MIGRATED_VAR, "1");
        match OWN_ROOT.get().cloned().flatten() {
            Some(root) => command.env(config_root::ROOT_VAR, root),
            None => command.env_remove(config_root::ROOT_VAR),
        };
        let e = command.exec();
        tracing::error!("couldn't restart after the migration: {e}");
    }
    unsafe { libc::_exit(1) }
}

pub fn migration_window_needed() -> bool {
    let just_migrated = env::var_os(MIGRATED_VAR).is_some();
    unsafe { env::remove_var(MIGRATED_VAR) };
    if just_migrated {
        return false;
    }
    let Some(pending) = rename_migration::pending() else {
        return false;
    };

    let _ = OWN_ROOT.set(env::var_os(config_root::ROOT_VAR));
    rename_migration::read_old_config();
    if pending == Pending::Unfinished
        && rename_migration::folders_moved()
        && !rename_migration::blockers().is_empty()
    {
        after_migration();
    }
    true
}
