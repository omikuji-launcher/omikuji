use std::env;
use std::process::Command;

pub fn relaunch() -> ! {
    if let Ok(exe) = env::current_exe() {
        let _ = Command::new(exe).spawn();
    }
    unsafe { libc::_exit(0) }
}
