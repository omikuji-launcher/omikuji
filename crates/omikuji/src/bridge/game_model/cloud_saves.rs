use std::path::PathBuf;
use std::pin::Pin;

use cxx_qt::Threading;
use cxx_qt_lib::QString;

use omikuji_core::i18n::Phrase;
use omikuji_core::store::cloud_saves;
use omikuji_core::{desktop, notifications};

use super::ok_bool;

impl super::qobject::GameModel {
    pub fn set_cloud_saves(mut self: Pin<&mut Self>, game_id: &QString, enable: bool) -> bool {
        let id = game_id.to_string();
        // persist the flag first; only look for the folder if save_path is still empty
        let Some(game) = self
            .as_mut()
            .update_game(&id, |g| g.source.cloud_saves = enable)
        else {
            return false;
        };
        if !enable || !game.source.save_path.is_empty() {
            return true;
        }

        let qt_thread = self.as_mut().qt_thread();
        std::thread::spawn(move || {
            notifications::info(
                Phrase::CloudSaves,
                Phrase::SavePathDiscovering.with([&game.metadata.name]),
            );

            match cloud_saves::discover(&game) {
                Ok(paths) if !paths.is_empty() => {
                    let shown: Vec<_> = paths.iter().map(|p| p.to_string_lossy()).collect();
                    let shown = shown.join("\n");
                    notifications::success(
                        Phrase::CloudSaves,
                        Phrase::SavePathResolved.with([&shown]),
                    );
                    if game.is_epic() {
                        let _ = qt_thread.queue(move |obj: Pin<&mut super::qobject::GameModel>| {
                            obj.update_game(&id, |g| g.source.save_path = shown);
                        });
                    }
                }
                Ok(_) if game.is_gog() => {
                    notifications::warning(
                        Phrase::CloudSaves,
                        Phrase::CloudSavesUnsupported.with([&game.metadata.name]),
                    );
                    let _ = qt_thread.queue(move |obj: Pin<&mut super::qobject::GameModel>| {
                        obj.update_game(&id, |g| g.source.cloud_saves = false);
                    });
                }
                Ok(_) => {
                    notifications::warning(Phrase::CloudSaves, Phrase::SavePathMissing);
                }
                Err(e) => {
                    notifications::error(Phrase::CloudSaves, Phrase::SavePathFailed.with([e]));
                }
            }
        });

        true
    }

    pub fn has_save_backups(&self, game_id: &QString) -> bool {
        self.save_backups_dir(game_id).is_some()
    }

    pub fn open_save_backups(&self, game_id: &QString) -> bool {
        self.save_backups_dir(game_id)
            .is_some_and(|dir| ok_bool("open_save_backups", desktop::browse_files(&dir)))
    }

    fn save_backups_dir(&self, game_id: &QString) -> Option<PathBuf> {
        self.library
            .game(&game_id.to_string())
            .and_then(cloud_saves::existing_backups_dir)
    }
}
