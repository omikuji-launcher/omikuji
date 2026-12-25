#![allow(clippy::too_many_arguments)]

use std::cmp::Reverse;
use std::path::PathBuf;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QModelIndex, QString, QVariant};

use omikuji_core::app_settings::AppSettings;
use omikuji_core::downloads::{self, DownloadEntry, DownloadEvent, DownloadKind, DownloadStatus};
use omikuji_core::gacha::module::TargetBuf;
use omikuji_core::gacha::strategies;
use omikuji_core::store::nile;

use super::{csv_ids, path_qstring};
use crate::notify;

include!(concat!(env!("OUT_DIR"), "/download_model_bridge.rs"));

fn status_label(s: &DownloadStatus) -> &'static str {
    s.short()
}

fn error_text(s: &DownloadStatus) -> String {
    if let DownloadStatus::Failed(e) = s {
        e.clone()
    } else {
        String::new()
    }
}

fn kind_label(k: &DownloadKind) -> &'static str {
    match k {
        DownloadKind::Install => "install",
        DownloadKind::Update { .. } => "update",
        DownloadKind::PreDownload { .. } => "predownload",
        DownloadKind::Repair => "repair",
        DownloadKind::ImportExisting => "import",
        DownloadKind::AddPack { .. } => "add_pack",
    }
}

fn role_banner(e: &DownloadEntry) -> QVariant {
    QVariant::from(&QString::from(e.banner_url.as_deref().unwrap_or("")))
}

fn role_status(e: &DownloadEntry) -> QVariant {
    QVariant::from(&QString::from(status_label(&e.status)))
}

fn role_speed(e: &DownloadEntry) -> QVariant {
    QVariant::from(&(e.speed_bps as f64))
}

fn role_bytes_downloaded(e: &DownloadEntry) -> QVariant {
    QVariant::from(&(e.bytes_downloaded as f64))
}

fn role_bytes_total(e: &DownloadEntry) -> QVariant {
    QVariant::from(&(e.bytes_total as f64))
}

fn role_error(e: &DownloadEntry) -> QVariant {
    QVariant::from(&QString::from(&error_text(&e.status)))
}

fn role_kind(e: &DownloadEntry) -> QVariant {
    QVariant::from(&QString::from(kind_label(&e.kind)))
}

impl Default for DownloadModelRust {
    fn default() -> Self {
        let entries = downloads::manager().list();
        let c = recompute(&entries, "");
        Self {
            count: entries.len() as i32,
            active_count: c.active,
            completed_count: c.completed,
            running_count: c.running,
            queued_count: c.queued,
            failed_count: c.failed,
            hero_id: QString::from(&c.hero_id),
            entries,
        }
    }
}

#[derive(Default)]
struct Counts {
    active: i32,
    completed: i32,
    running: i32,
    queued: i32,
    failed: i32,
    hero_id: String,
}

fn recompute(entries: &[DownloadEntry], prev_hero: &str) -> Counts {
    let mut c = Counts {
        hero_id: entries
            .iter()
            .find(|e| e.status.is_running())
            .or_else(|| {
                entries
                    .iter()
                    .find(|e| e.id == prev_hero && e.status == DownloadStatus::Paused)
            })
            .or_else(|| {
                entries
                    .iter()
                    .filter(|e| e.status == DownloadStatus::Paused)
                    .min_by_key(|e| Reverse(e.last_started_ms))
            })
            .map(|e| e.id.clone())
            .unwrap_or_default(),
        ..Counts::default()
    };
    for e in entries {
        if e.status.is_active() {
            c.active += 1;
        }
        if e.status.is_running() {
            c.running += 1;
        }
        match &e.status {
            s if s.is_finished() => c.completed += 1,
            DownloadStatus::Failed(_) => c.failed += 1,
            DownloadStatus::Queued | DownloadStatus::Paused if e.id != c.hero_id => c.queued += 1,
            _ => {}
        }
    }
    c
}

impl qobject::DownloadModel {
    fn enqueue_gacha(
        self: Pin<&mut Self>,
        manifest_id: &QString,
        edition_id: &QString,
        packs_csv: &QString,
        install_path: &QString,
        runner_version: &QString,
        prefix_path: &QString,
        temp_path: &QString,
        import_existing: bool,
        options_csv: &QString,
        merge_with: &QString,
    ) -> QString {
        let owned = match TargetBuf::find(&manifest_id.to_string(), &edition_id.to_string()) {
            Ok(owned) => owned,
            Err(e) => {
                tracing::error!("build request failed: {e:#}");
                return QString::default();
            }
        };
        let prefix = prefix_path.to_string();
        let temp = temp_path.to_string();

        let mut req = strategies::build_install_request(
            owned.target(),
            csv_ids(packs_csv),
            PathBuf::from(install_path.to_string()),
            if prefix.is_empty() {
                None
            } else {
                Some(PathBuf::from(prefix))
            },
            runner_version.to_string(),
            if temp.trim().is_empty() {
                None
            } else {
                Some(PathBuf::from(temp))
            },
        );
        req.options = csv_ids(options_csv);
        req.merge_with = merge_with.to_string();
        if import_existing {
            req.kind = downloads::DownloadKind::ImportExisting;
            req.destructive_cleanup = false;
        }
        let id = downloads::manager().enqueue(req);
        QString::from(&id)
    }

    fn gacha_supports_import(&self, manifest_id: &QString, edition_id: &QString) -> bool {
        TargetBuf::find(&manifest_id.to_string(), &edition_id.to_string())
            .is_ok_and(|owned| strategies::abilities(owned.target()).import)
    }

    fn pause(self: Pin<&mut Self>, id: &QString) {
        downloads::manager().pause(&id.to_string());
    }

    fn resume(self: Pin<&mut Self>, id: &QString) {
        downloads::manager().resume(&id.to_string());
    }

    fn cancel(self: Pin<&mut Self>, id: &QString) {
        downloads::manager().cancel(&id.to_string());
    }

    fn reorder(self: Pin<&mut Self>, id: &QString, target: &QString) {
        downloads::manager().reorder(&id.to_string(), &target.to_string());
        self.drain_events();
    }

    fn move_row(mut self: Pin<&mut Self>, from: usize, to: usize) {
        let root = QModelIndex::default();
        let dest = if to > from { to + 1 } else { to };
        if !self
            .as_mut()
            .begin_move_rows(&root, from as i32, from as i32, &root, dest as i32)
        {
            return;
        }
        let entries = &mut self.as_mut().rust_mut().get_mut().entries;
        let entry = entries.remove(from);
        entries.insert(to, entry);
        self.as_mut().end_move_rows();
    }

    fn retry(self: Pin<&mut Self>, id: &QString) {
        downloads::manager().retry(&id.to_string());
    }

    fn dismiss(self: Pin<&mut Self>, id: &QString) {
        downloads::manager().dismiss(&id.to_string());
    }

    fn clear_completed(self: Pin<&mut Self>) {
        downloads::manager().clear_completed();
    }

    fn drain_events(mut self: Pin<&mut Self>) {
        let events = downloads::manager().take_events();
        if events.is_empty() {
            return;
        }

        for ev in events {
            match ev {
                DownloadEvent::Added(id) => {
                    if let Some(entry) = downloads::manager().get(&id) {
                        let row = self.entries.len() as i32;
                        self.as_mut()
                            .begin_insert_rows(&QModelIndex::default(), row, row);
                        self.as_mut().rust_mut().get_mut().entries.push(entry);
                        let new_count = self.entries.len() as i32;
                        self.as_mut().set_count(new_count);
                        self.as_mut().end_insert_rows();
                    }
                }
                DownloadEvent::StatusChanged(id, status) => {
                    if let Some(idx) = self.entries.iter().position(|e| e.id == id) {
                        self.as_mut().rust_mut().get_mut().entries[idx].status = status;
                        self.as_mut().notify_row_changed(idx as i32);
                    }
                }
                DownloadEvent::Progress {
                    id,
                    progress,
                    bytes_downloaded,
                    bytes_total,
                    speed_bps,
                } => {
                    if let Some(idx) = self.entries.iter().position(|e| e.id == id) {
                        let entry = &mut self.as_mut().rust_mut().get_mut().entries[idx];
                        entry.progress = progress;
                        entry.bytes_downloaded = bytes_downloaded;
                        if bytes_total > 0 {
                            entry.bytes_total = bytes_total;
                        }
                        entry.speed_bps = speed_bps;
                        self.as_mut().notify_row_changed(idx as i32);
                    }
                }
                DownloadEvent::Completed(done) => {
                    if let Some(idx) = self.entries.iter().position(|e| e.id == done.id) {
                        let entry = &mut self.as_mut().rust_mut().get_mut().entries[idx];
                        entry.status = DownloadStatus::Completed;
                        entry.progress = 100.0;
                        self.as_mut().notify_row_changed(idx as i32);
                    }
                    if AppSettings::load().behavior.notify_on_download_complete {
                        notify::send(&done.display_name, "Download finished");
                    }
                    let id = QString::from(&done.id);
                    let source = QString::from(&done.source);
                    let app_id = QString::from(&done.app_id);
                    let name = QString::from(&done.display_name);
                    let path = path_qstring(&done.install_path);
                    let prefix = done
                        .prefix_path
                        .as_deref()
                        .map(path_qstring)
                        .unwrap_or_default();
                    let runner = QString::from(&done.runner_version);
                    let dlcs = QString::from(
                        &serde_json::to_string(&done.dlcs).unwrap_or_else(|_| "[]".to_string()),
                    );
                    let options = QString::from(&done.options.join(","));
                    let packs = QString::from(&done.packs.join(","));
                    self.as_mut().download_completed(
                        &id, &source, &app_id, &name, &path, &prefix, &runner, &dlcs, &options,
                        &packs,
                    );
                    if done.kind.creates_install() {
                        self.as_mut().install_created(
                            &id,
                            &source,
                            &app_id,
                            &name,
                            &path,
                            &prefix,
                            &runner,
                            &dlcs,
                            &options,
                            &packs,
                            &QString::from(&done.merge_with),
                        );
                    }
                }
                DownloadEvent::Failed(id, err) => {
                    if let Some(idx) = self.entries.iter().position(|e| e.id == id) {
                        let entry = &mut self.as_mut().rust_mut().get_mut().entries[idx];
                        entry.status = DownloadStatus::Failed(err.clone());
                        self.as_mut().notify_row_changed(idx as i32);
                    }
                    self.as_mut()
                        .download_failed(&QString::from(&id), &QString::from(&err));
                }
                DownloadEvent::Renamed(id, name) => {
                    if let Some(idx) = self.entries.iter().position(|e| e.id == id) {
                        let entry = &mut self.as_mut().rust_mut().get_mut().entries[idx];
                        entry.display_name = name;
                        self.as_mut().notify_row_changed(idx as i32);
                    }
                }
                DownloadEvent::Reordered { id, target } => {
                    if let Some((from, to)) =
                        downloads::reorder_positions(&self.entries, &id, &target)
                    {
                        self.as_mut().move_row(from, to);
                    }
                }
                DownloadEvent::Replaced(entry) => {
                    if let Some(idx) = self.entries.iter().position(|e| e.id == entry.id) {
                        self.as_mut().rust_mut().get_mut().entries[idx] = *entry;
                        self.as_mut().notify_row_changed(idx as i32);
                    }
                }
                DownloadEvent::Removed(id) => {
                    if let Some(idx) = self.entries.iter().position(|e| e.id == id) {
                        let row = idx as i32;
                        self.as_mut()
                            .begin_remove_rows(&QModelIndex::default(), row, row);
                        self.as_mut().rust_mut().get_mut().entries.remove(idx);
                        let new_count = self.entries.len() as i32;
                        self.as_mut().set_count(new_count);
                        self.as_mut().end_remove_rows();
                    }
                }
            }
        }

        let prev_hero = self.hero_id.to_string();
        let c = recompute(&self.entries, &prev_hero);
        self.as_mut().set_active_count(c.active);
        self.as_mut().set_completed_count(c.completed);
        self.as_mut().set_running_count(c.running);
        self.as_mut().set_queued_count(c.queued);
        self.as_mut().set_failed_count(c.failed);
        self.as_mut().set_hero_id(QString::from(&c.hero_id));
        self.as_mut().state_changed();
    }

    fn source_state_json(&self, source: &QString) -> QString {
        let source = source.to_string();
        let mut map = serde_json::Map::new();
        for e in self.entries.iter().filter(|e| e.source == source) {
            if e.status.is_active() {
                map.insert(
                    e.app_id.clone(),
                    serde_json::json!({
                        "status": status_label(&e.status),
                        "progress": e.progress,
                    }),
                );
            }
        }
        QString::from(&serde_json::Value::Object(map).to_string())
    }

    fn active_for_game_id(&self, game_id: &QString) -> QString {
        let needle = game_id.to_string();
        if needle.is_empty() {
            return QString::from("");
        }

        let hit = self
            .entries
            .iter()
            .find(|e| e.status.is_active() && e.kind.writes_install() && e.game_id == needle);

        let Some(e) = hit else {
            return QString::from("");
        };

        let payload = serde_json::json!({
            "id": e.id,
            "status": status_label(&e.status),
            "progress": e.progress,
            "kind": kind_label(&e.kind),
        });
        QString::from(&payload.to_string())
    }

    fn speed_history_json(&self) -> QString {
        QString::from(&downloads::io_stats::history_json())
    }

    fn partial_bytes(&self, id: &QString) -> QString {
        let needle = id.to_string();
        let entries = downloads::manager().list();
        let bytes = entries
            .iter()
            .find(|e| e.id == needle && e.source == "nile")
            .map(|e| nile::inflight_bytes(&e.install_path))
            .unwrap_or(0);
        QString::from(&bytes.to_string())
    }
}
