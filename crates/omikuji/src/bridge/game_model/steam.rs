use std::path::PathBuf;
use std::pin::Pin;

use cxx_qt::Threading;
use cxx_qt_lib::QString;

use omikuji_core::defaults::Defaults;
use omikuji_core::library::{Game, Library, SourceKind};
use omikuji_core::store::steam;
use omikuji_core::{media, settings};

use crate::bridge::path_qstring;

impl super::qobject::GameModel {
    pub fn steam_local_library_image(&self, appid: &QString) -> QString {
        let appid_str = appid.to_string();
        match steam::local::find_local_library_image(&appid_str) {
            Some(path) => path_qstring(&path),
            None => QString::default(),
        }
    }

    pub fn steam_import_game(mut self: Pin<&mut Self>, appid: &QString, name: &QString) -> bool {
        let appid_str = appid.to_string();
        let name_str = name.to_string();

        tracing::info!("importing {} - {}", appid_str, name_str);

        let already_imported = self.library.game(&appid_str).is_some();

        if already_imported {
            tracing::info!("already imported: {}", appid_str);
            return true;
        }

        use omikuji_core::library::{
            GraphicsConfig, LaunchConfig, Metadata, RunnerConfig, RunnerType, SourceConfig,
            SystemConfig, WineConfig,
        };

        let mut game = Game {
            metadata: Metadata::new(appid_str.clone(), name_str.clone(), PathBuf::new()),
            source: SourceConfig {
                kind: SourceKind::Steam,
                app_id: appid_str.clone(),
                ..SourceConfig::default()
            },
            runner: RunnerConfig {
                runner_type: RunnerType::Steam,
            },
            wine: WineConfig {
                version: format!("steam:{}", appid_str),
                ..WineConfig::default()
            },
            launch: LaunchConfig::default(),
            graphics: GraphicsConfig::default(),
            system: SystemConfig::default(),
        };
        game.seed_from_defaults(&Defaults::load());

        if let Err(e) = Library::save_game(&game) {
            tracing::error!("failed to save game: {}", e);
            return false;
        }

        let appid_for_media = appid_str.clone();
        let qt_thread = self.as_mut().qt_thread();
        let on_asset = super::media_changed_notifier(qt_thread, appid_str.clone());
        std::thread::spawn(move || {
            let result = media::fetch_steam_media_blocking_with(
                media::MediaSlot::Live,
                &appid_for_media,
                on_asset,
            );
            if result.banner.is_none() && result.coverart.is_none() {
                tracing::warn!("no steam media found for appid {}", appid_for_media);
            }
        });

        self.as_mut().add_game(game);

        tracing::info!("imported '{}' (steam appid: {})", name_str, appid_str);
        true
    }

    pub fn has_steam_api_key(&self) -> bool {
        !settings::get().steam.api_key.is_empty()
    }

    pub fn steam_sync_playtime(mut self: Pin<&mut Self>) {
        let api_key = settings::get().steam.api_key.clone();
        if api_key.is_empty() {
            return;
        }

        tracing::info!("syncing playtime from steam api...");
        let qt_thread = self.as_mut().qt_thread();

        // blocking reqwest inside #[tokio::main] panics; escape to an os thread, then marshal the mutation back via qt_thread.queue
        std::thread::spawn(move || {
            let fetch_result = steam::fetch_playtime_data(&api_key);

            let _ = qt_thread.queue(move |mut obj: Pin<&mut super::qobject::GameModel>| {
                let steam_data = match fetch_result {
                    Ok(d) => d,
                    Err(e) => {
                        tracing::error!("steam sync failed: {}", e);
                        return;
                    }
                };

                let steam_ids: Vec<String> = obj
                    .library
                    .game
                    .iter()
                    .filter(|g| g.runner.runner_type.is_steam())
                    .map(|g| g.metadata.id.clone())
                    .collect();

                let mut updated = 0;
                for id in &steam_ids {
                    if let Some(&entry) = steam_data.get(id) {
                        obj.as_mut()
                            .update_game(id, |g| steam::apply_playtime(g, entry));
                        updated += 1;
                    }
                }
                tracing::info!("updated {}/{} steam games", updated, steam_ids.len());
            });
        });
    }
}
