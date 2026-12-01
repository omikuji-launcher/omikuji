use std::path::PathBuf;
use std::pin::Pin;

use cxx_qt::{CxxQtThread, Threading};
use cxx_qt_lib::QString;
use omikuji_core::anyhow::Result;
use omikuji_core::components;
use omikuji_core::saves::{self, Progress, SaveEntry, SaveTarget};
use serde::Deserialize;
use serde::de::DeserializeOwned;

const NATIVE_KIND: &str = "native";

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, tool_ready, cxx_name = "toolReady")]
        #[qproperty(bool, tool_installing, cxx_name = "toolInstalling")]
        #[qproperty(bool, busy)]
        type SavesBridge = super::SavesRust;
    }

    unsafe extern "RustQt" {
        #[qsignal]
        #[cxx_name = "savesListed"]
        fn saves_listed(self: Pin<&mut SavesBridge>, path: QString, json: QString, error: QString);

        #[qsignal]
        #[cxx_name = "backupsListed"]
        fn backups_listed(self: Pin<&mut SavesBridge>, json: QString, error: QString);

        #[qsignal]
        fn progress(self: Pin<&mut SavesBridge>, game: QString, done: f64, total: f64);

        #[qsignal]
        fn finished(self: Pin<&mut SavesBridge>, ok: bool, error: QString);

        #[qsignal]
        #[cxx_name = "toolInstallFailed"]
        fn tool_install_failed(self: Pin<&mut SavesBridge>, error: QString);

        #[qinvokable]
        #[cxx_name = "refreshTool"]
        fn refresh_tool(self: Pin<&mut SavesBridge>);

        #[qinvokable]
        #[cxx_name = "installTool"]
        fn install_tool(self: Pin<&mut SavesBridge>);

        #[qinvokable]
        #[cxx_name = "listSaves"]
        fn list_saves(self: Pin<&mut SavesBridge>, kind: &QString, path: &QString);

        #[qinvokable]
        #[cxx_name = "listBackups"]
        fn list_backups(self: Pin<&mut SavesBridge>);

        #[qinvokable]
        #[cxx_name = "backUp"]
        fn back_up(
            self: Pin<&mut SavesBridge>,
            kind: &QString,
            path: &QString,
            games_json: &QString,
        );

        #[qinvokable]
        fn restore(
            self: Pin<&mut SavesBridge>,
            kind: &QString,
            path: &QString,
            picks_json: &QString,
        );

        #[qinvokable]
        fn forget(self: Pin<&mut SavesBridge>, games_json: &QString, snapshot: &QString);
    }

    impl cxx_qt::Threading for SavesBridge {}
}

#[derive(Default)]
pub struct SavesRust {
    tool_ready: bool,
    tool_installing: bool,
    busy: bool,
}

type Qt = CxxQtThread<qobject::SavesBridge>;

#[derive(Deserialize)]
struct SnapshotPick {
    game: String,
    snapshot: String,
}

fn listing(result: Result<Vec<SaveEntry>>) -> (QString, QString) {
    match result.and_then(|entries| Ok(serde_json::to_string(&entries)?)) {
        Ok(json) => (QString::from(&json), QString::default()),
        Err(e) => (QString::from("[]"), QString::from(&format!("{e:#}"))),
    }
}

fn target_of(kind: &QString, path: &QString) -> SaveTarget {
    if kind.to_string() == NATIVE_KIND {
        SaveTarget::Native
    } else {
        SaveTarget::Prefix(PathBuf::from(path.to_string()))
    }
}

fn from_json<T: DeserializeOwned + Default>(json: &QString) -> T {
    serde_json::from_str(&json.to_string()).unwrap_or_default()
}

impl qobject::SavesBridge {
    fn refresh_tool(self: Pin<&mut Self>) {
        let ready = components::ready(&components::noisette_tools());
        self.set_tool_ready(ready);
    }

    fn install_tool(mut self: Pin<&mut Self>) {
        if self.tool_installing {
            return;
        }
        self.as_mut().set_tool_installing(true);
        let qt = self.as_mut().qt_thread();
        tokio::spawn(async move {
            let result = components::ensure(&components::noisette_tools()).await;
            let _ = qt.queue(move |mut obj: Pin<&mut qobject::SavesBridge>| {
                obj.as_mut().set_tool_installing(false);
                obj.as_mut().set_tool_ready(result.is_ok());
                if let Err(e) = result {
                    tracing::error!("noisette install failed: {e:#}");
                    obj.as_mut()
                        .tool_install_failed(QString::from(&format!("{e:#}")));
                }
            });
        });
    }

    fn list_saves(self: Pin<&mut Self>, kind: &QString, path: &QString) {
        let target = target_of(kind, path);
        let path = path.clone();
        self.spawn_listing(
            move || saves::list_saves(&target),
            move |mut obj, json, error| obj.as_mut().saves_listed(path, json, error),
        );
    }

    fn list_backups(self: Pin<&mut Self>) {
        self.spawn_listing(saves::list_backups, |mut obj, json, error| {
            obj.as_mut().backups_listed(json, error)
        });
    }

    fn spawn_listing(
        mut self: Pin<&mut Self>,
        list: impl FnOnce() -> Result<Vec<SaveEntry>> + Send + 'static,
        emit: impl FnOnce(Pin<&mut Self>, QString, QString) + Send + 'static,
    ) {
        let qt = self.as_mut().qt_thread();
        std::thread::spawn(move || {
            let (json, error) = listing(list());
            let _ = qt.queue(move |obj: Pin<&mut qobject::SavesBridge>| emit(obj, json, error));
        });
    }

    fn back_up(self: Pin<&mut Self>, kind: &QString, path: &QString, games_json: &QString) {
        let target = target_of(kind, path);
        let games: Vec<String> = from_json(games_json);
        self.run_job(move |on_progress| saves::back_up(&target, &games, on_progress));
    }

    fn restore(self: Pin<&mut Self>, kind: &QString, path: &QString, picks_json: &QString) {
        let target = target_of(kind, path);
        let picks: Vec<SnapshotPick> = from_json(picks_json);
        self.run_job(move |on_progress| {
            picks.iter().try_for_each(|pick| {
                saves::restore(&target, &pick.game, &pick.snapshot, &mut *on_progress)
            })
        });
    }

    fn forget(self: Pin<&mut Self>, games_json: &QString, snapshot: &QString) {
        let games: Vec<String> = from_json(games_json);
        let snapshot = Some(snapshot.to_string()).filter(|id| !id.is_empty());
        self.run_job(move |_| saves::forget(&games, snapshot.as_deref()));
    }

    fn run_job<F>(mut self: Pin<&mut Self>, job: F)
    where
        F: FnOnce(&mut dyn FnMut(Progress)) -> Result<()> + Send + 'static,
    {
        if self.busy {
            return;
        }
        self.as_mut().set_busy(true);
        let qt = self.as_mut().qt_thread();
        std::thread::spawn(move || {
            let progress_qt = qt.clone();
            let (ok, error) = match job(&mut |p: Progress| report_progress(&progress_qt, p)) {
                Ok(()) => (true, String::new()),
                Err(e) => (false, format!("{e:#}")),
            };
            let _ = qt.queue(move |mut obj: Pin<&mut qobject::SavesBridge>| {
                obj.as_mut().set_busy(false);
                obj.as_mut().finished(ok, QString::from(&error));
            });
        });
    }
}

fn report_progress(qt: &Qt, progress: Progress) {
    let _ = qt.queue(move |mut obj: Pin<&mut qobject::SavesBridge>| {
        obj.as_mut().progress(
            QString::from(&progress.game),
            progress.done as f64,
            progress.total as f64,
        );
    });
}
