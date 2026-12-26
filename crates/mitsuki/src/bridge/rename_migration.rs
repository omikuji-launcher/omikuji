use std::pin::Pin;
use std::thread;

use cxx_qt::Threading;
use cxx_qt_lib::QString;
use mitsuki_core::rename_migration::{self, Pending};
use serde::Serialize;

use crate::relaunch;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type RenameMigrationBridge = super::RenameMigrationRust;
    }

    impl cxx_qt::Threading for RenameMigrationBridge {}

    unsafe extern "RustQt" {
        #[qsignal]
        #[cxx_name = "stepped"]
        fn stepped(self: Pin<&mut RenameMigrationBridge>, step: QString);

        #[qsignal]
        #[cxx_name = "finished"]
        fn finished(self: Pin<&mut RenameMigrationBridge>, left_json: QString);

        #[qinvokable]
        #[cxx_name = "blockersJson"]
        fn blockers_json(self: &RenameMigrationBridge) -> QString;

        #[qinvokable]
        #[cxx_name = "oldRootVar"]
        fn old_root_var(self: &RenameMigrationBridge) -> QString;

        #[qinvokable]
        fn resuming(self: &RenameMigrationBridge) -> bool;

        #[qinvokable]
        #[cxx_name = "foldersMoved"]
        fn folders_moved(self: &RenameMigrationBridge) -> bool;

        #[qinvokable]
        fn start(self: Pin<&mut RenameMigrationBridge>);

        #[qinvokable]
        #[cxx_name = "openMitsuki"]
        fn open_mitsuki(self: &RenameMigrationBridge);
    }
}

#[derive(Default)]
pub struct RenameMigrationRust;

fn json(value: &impl Serialize) -> QString {
    QString::from(&serde_json::to_string(value).unwrap_or_default())
}

impl qobject::RenameMigrationBridge {
    fn blockers_json(&self) -> QString {
        json(&rename_migration::blockers())
    }

    fn old_root_var(&self) -> QString {
        QString::from(&rename_migration::old_root_var().unwrap_or_default())
    }

    fn resuming(&self) -> bool {
        rename_migration::pending() == Some(Pending::Unfinished)
            && rename_migration::blockers().is_empty()
    }

    fn folders_moved(&self) -> bool {
        rename_migration::folders_moved()
    }

    fn start(self: Pin<&mut Self>) {
        let qt_thread = self.qt_thread();
        thread::spawn(move || {
            let report = rename_migration::run(|step| {
                let step = serde_json::to_value(step)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_owned))
                    .unwrap_or_default();
                let _ = qt_thread.queue(move |obj| obj.stepped(QString::from(&step)));
            });
            let _ = qt_thread.queue(move |obj| obj.finished(json(&report.left)));
        });
    }

    fn open_mitsuki(&self) {
        relaunch::after_migration();
    }
}
