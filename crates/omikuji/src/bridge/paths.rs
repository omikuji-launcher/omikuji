use cxx_qt_lib::QString;
use omikuji_core::{config_root, settings};

use super::path_qstring;
use crate::relaunch::relaunch;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type PathsBridge = super::PathsRust;
    }

    unsafe extern "RustQt" {
        #[qinvokable]
        #[cxx_name = "legacyRootPending"]
        fn legacy_root_pending(self: &PathsBridge) -> bool;

        #[qinvokable]
        #[cxx_name = "adoptRoot"]
        fn adopt_root(self: &PathsBridge);

        #[qinvokable]
        #[cxx_name = "seededThisRun"]
        fn seeded_this_run(self: &PathsBridge) -> bool;

        #[qinvokable]
        #[cxx_name = "rootDir"]
        fn root_dir(self: &PathsBridge) -> QString;

        #[qinvokable]
        #[cxx_name = "dataDir"]
        fn data_dir(self: &PathsBridge) -> QString;

        #[qinvokable]
        #[cxx_name = "useXdgPaths"]
        fn use_xdg_paths(self: &PathsBridge) -> QString;

        #[qinvokable]
        #[cxx_name = "restartApp"]
        fn restart_app(self: &PathsBridge);
    }
}

#[derive(Default)]
pub struct PathsRust;

impl qobject::PathsBridge {
    fn legacy_root_pending(&self) -> bool {
        config_root::legacy_pending()
    }

    fn adopt_root(&self) {
        settings::adopt_root();
    }

    fn seeded_this_run(&self) -> bool {
        settings::seeded_this_run()
    }

    fn root_dir(&self) -> QString {
        path_qstring(config_root::dir())
    }

    fn data_dir(&self) -> QString {
        path_qstring(&omikuji_core::data_dir())
    }

    fn use_xdg_paths(&self) -> QString {
        match settings::save_xdg_paths() {
            Ok(()) => QString::from(""),
            Err(e) => QString::from(&format!("{e:#}")),
        }
    }

    fn restart_app(&self) {
        relaunch();
    }
}
