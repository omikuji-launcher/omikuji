use std::path::{Path, PathBuf};
use std::pin::Pin;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

use omikuji_core::defaults::Defaults;
use omikuji_core::gacha::module::TargetBuf;
use omikuji_core::gacha::pulls_history;
use omikuji_core::gacha::showcase::Showcase;
use omikuji_core::gacha::{actions, controls, strategies};
use omikuji_core::library::{Game, Library, SourceKind, generate_id};
use omikuji_core::media::MediaSlot;
use omikuji_core::{anyhow, background, gacha, install_sizes, shell_args};

use super::Draft;
use crate::bridge::{csv_ids, expand_path};

impl super::qobject::GameModel {
    pub fn get_gacha_manifest(&self, manifest_id: &QString) -> QString {
        let id = manifest_id.to_string();
        match gacha::manifest::find(&id) {
            Some(m) => match serde_json::to_string(&m) {
                Ok(s) => QString::from(&s),
                Err(e) => {
                    tracing::error!("serialize failed: {}", e);
                    QString::default()
                }
            },
            None => QString::default(),
        }
    }

    pub fn gacha_manifest_for_app_id(&self, app_id: &QString) -> QString {
        let Ok(owned) = TargetBuf::for_app_id(&app_id.to_string()) else {
            return QString::default();
        };
        let target = owned.target();
        QString::from(&format!(
            r#"{{"manifest_id":"{}","edition_id":"{}"}}"#,
            target.manifest.id, target.edition.id
        ))
    }

    pub fn gacha_packs(&self, game_id: &QString) -> QString {
        let gid = game_id.to_string();
        let Some(game) = self.library.game(&gid) else {
            return QString::default();
        };
        QString::from(
            &serde_json::to_string(&strategies::packs(game)).unwrap_or_else(|_| "[]".into()),
        )
    }

    pub fn gacha_actions(&self, game_id: &QString) -> QString {
        let actions = self
            .library
            .game(&game_id.to_string())
            .map(actions::list)
            .unwrap_or_default();
        QString::from(&serde_json::to_string(&actions).unwrap_or_else(|_| "[]".into()))
    }

    pub fn run_gacha_action(&self, game_id: &QString, action: &QString) {
        let id = game_id.to_string();
        match self.library.game(&id) {
            Some(game) => actions::start(game.clone(), action.to_string()),
            None => tracing::warn!("game '{}' not found", id),
        }
    }

    pub fn gacha_pack_removal(&self, pack: &QString) -> QString {
        let pack = pack.to_string();
        let Some(draft) = &self.rust().draft else {
            return QString::default();
        };
        let control = controls::active_pack_control(&draft.game, &pack);
        let active = control.is_some();
        let fallback = control
            .and_then(|control| controls::pack_fallback(&draft.game, control, &pack))
            .map(|c| c.label);
        QString::from(&serde_json::json!({ "active": active, "fallback": fallback }).to_string())
    }

    pub fn remove_gacha_pack(
        mut self: Pin<&mut Self>,
        game_id: &QString,
        pack: &QString,
    ) -> QString {
        let gid = game_id.to_string();
        let pack = pack.to_string();
        let saved_active = self
            .library
            .game(&gid)
            .is_some_and(|g| controls::active_pack_control(g, &pack).is_some());
        if let Some(draft) = self.as_mut().rust_mut().get_mut().draft.as_mut()
            && draft.game.metadata.id == gid
        {
            if let Some(control) = controls::active_pack_control(&draft.game, &pack) {
                let id = control.id.clone();
                let fallback = controls::pack_fallback(&draft.game, control, &pack).map(|c| c.id);
                if let Err(e) = select_on_draft(draft, &id, fallback.as_deref()) {
                    return QString::from(&format!("{e:#}"));
                }
            }
            if saved_active {
                let launch = draft.game.launch.clone();
                self.as_mut().update_game(&gid, |g| {
                    g.launch.args = launch.args;
                    g.launch.env = launch.env;
                });
            }
        }
        let Some(game) = self.library.game(&gid) else {
            return QString::from("game not found");
        };
        match strategies::remove_pack(game, &pack) {
            Ok(()) => QString::default(),
            Err(e) => {
                tracing::error!("removing {} from {}: {e:?}", pack, game.metadata.name);
                QString::from(&format!("{e:#}"))
            }
        }
    }

    pub fn fetch_gacha_pack_sizes(mut self: Pin<&mut Self>, game_id: &QString) {
        let gid = game_id.to_string();
        let Some(owned) = self.gacha_target(&gid) else {
            return;
        };
        let qt_thread = self.as_mut().qt_thread();
        background::spawn(
            move || async move {
                owned
                    .target()
                    .module()
                    .pack_sizes()
                    .await
                    .map_err(|e| format!("{e:#}"))
            },
            move |result| match result {
                Ok(sizes) => {
                    let payload = serde_json::to_string(&sizes).unwrap_or_default();
                    let _ = qt_thread.queue(move |mut m: Pin<&mut super::qobject::GameModel>| {
                        m.as_mut()
                            .pack_sizes_ready(&QString::from(&gid), &QString::from(&payload));
                    });
                }
                Err(e) => tracing::warn!("pack sizes for {gid}: {e}"),
            },
        );
    }

    pub fn pulls_history(&self, game_id: &QString, account: &QString) -> QString {
        let view = self
            .library
            .game(&game_id.to_string())
            .and_then(|game| pulls_history::view(game, &account.to_string()));
        QString::from(&serde_json::to_string(&view).unwrap_or_default())
    }

    pub fn refresh_pulls_history(mut self: Pin<&mut Self>, game_id: &QString) {
        let gid = game_id.to_string();
        let Some(game) = self.library.game(&gid).cloned() else {
            return;
        };
        let qt_thread = self.as_mut().qt_thread();
        background::spawn(
            move || async move {
                pulls_history::refresh(&game)
                    .await
                    .map_err(|e| format!("{e:#}"))
            },
            move |result| {
                let (account, error) = match result {
                    Ok(account) => (account.unwrap_or_default(), String::new()),
                    Err(e) => (String::new(), e),
                };
                let _ = qt_thread.queue(move |m: Pin<&mut super::qobject::GameModel>| {
                    m.pulls_history_refreshed(
                        &QString::from(&gid),
                        &QString::from(&account),
                        &QString::from(&error),
                    );
                });
            },
        );
    }

    pub fn gacha_showcase(&self, game_id: &QString, language: &QString) -> QString {
        let showcase = self
            .gacha_target(&game_id.to_string())
            .map(|owned| {
                let target = owned.target();
                Showcase::saved(target, &language.to_string()).with_cached_files(target)
            })
            .unwrap_or_default();
        QString::from(&serde_json::to_string(&showcase).unwrap_or_default())
    }

    pub fn refresh_gacha_showcase(self: Pin<&mut Self>, game_id: &QString, language: &QString) {
        self.update_showcase(game_id, language, |owned, language| async move {
            Showcase::refresh(owned.target(), &language).await
        });
    }

    pub fn fetch_gacha_video(self: Pin<&mut Self>, game_id: &QString, language: &QString) {
        self.update_showcase(game_id, language, |owned, language| async move {
            Showcase::fetch_video(owned.target(), &language).await
        });
    }

    fn update_showcase<F, Fut>(
        mut self: Pin<&mut Self>,
        game_id: &QString,
        language: &QString,
        update: F,
    ) where
        F: FnOnce(TargetBuf, String) -> Fut + Send + 'static,
        Fut: Future<Output = anyhow::Result<bool>> + Send + 'static,
    {
        let gid = game_id.to_string();
        let language = language.to_string();
        let Some(owned) = self.gacha_target(&gid) else {
            return;
        };
        let qt_thread = self.as_mut().qt_thread();
        background::spawn(
            move || async move { update(owned, language).await.map_err(|e| format!("{e:#}")) },
            move |result| match result {
                Ok(true) => {
                    let _ = qt_thread.queue(move |m: Pin<&mut super::qobject::GameModel>| {
                        m.showcase_changed(&QString::from(&gid));
                    });
                }
                Ok(false) => {}
                Err(e) => tracing::warn!("showcase for {gid}: {e}"),
            },
        );
    }

    fn gacha_target(&self, game_id: &str) -> Option<TargetBuf> {
        self.library
            .game(game_id)
            .and_then(|g| TargetBuf::for_game(g).ok())
    }

    pub fn gacha_launch_controls(&self) -> QString {
        let controls = self
            .rust()
            .draft
            .as_ref()
            .map(|d| controls::launch_controls(&d.game))
            .unwrap_or_default();
        QString::from(&serde_json::to_string(&controls).unwrap_or_else(|_| "[]".into()))
    }

    pub fn select_gacha_launch_choice(
        mut self: Pin<&mut Self>,
        control_id: &QString,
        choice_id: &QString,
    ) -> QString {
        let Some(draft) = self.as_mut().rust_mut().get_mut().draft.as_mut() else {
            return QString::from("no game is being edited");
        };
        let choice = choice_id.to_string();
        let choice = Some(choice.as_str()).filter(|c| !c.is_empty());
        if let Err(e) = select_on_draft(draft, &control_id.to_string(), choice) {
            return QString::from(&format!("{e:#}"));
        }
        let id = QString::from(&draft.game.metadata.id);
        self.as_mut().draft_rebased(&id);
        self.bump_draft_revision();
        QString::default()
    }

    pub fn fetch_gacha_install_size(
        self: Pin<&mut Self>,
        request_id: &QString,
        manifest_id: &QString,
        edition_id: &QString,
        packs_csv: &QString,
    ) {
        let rid = request_id.to_string();
        let mid = manifest_id.to_string();
        let eid = edition_id.to_string();
        let packs = csv_ids(packs_csv);

        install_sizes::spawn_fetch(rid, move || async move {
            let owned = TargetBuf::find(&mid, &eid).map_err(|e| e.to_string())?;
            owned
                .target()
                .module()
                .install_size(&packs)
                .await
                .map(|s| (s.download_bytes, s.install_bytes))
                .map_err(|e| e.to_string())
        });
    }

    pub fn gacha_folder_name(&self, manifest_id: &QString, edition_id: &QString) -> QString {
        TargetBuf::find(&manifest_id.to_string(), &edition_id.to_string())
            .map(|owned| {
                let target = owned.target();
                QString::from(&target.manifest.folder_name_for(target.edition))
            })
            .unwrap_or_default()
    }

    pub fn gacha_other_edition(&self, app_id: &QString) -> QString {
        self.library
            .other_edition(&app_id.to_string())
            .map(|game| QString::from(game.card_id()))
            .unwrap_or_default()
    }

    pub fn gacha_pack_picker(&self, manifest_id: &QString, edition_id: &QString) -> QString {
        let picker = TargetBuf::find(&manifest_id.to_string(), &edition_id.to_string())
            .map(|owned| strategies::pack_picker(owned.target()))
            .unwrap_or_default();
        QString::from(&serde_json::to_string(&picker).unwrap_or_else(|_| "[]".into()))
    }

    pub fn gacha_detect_edition(&self, manifest_id: &QString, install_path: &QString) -> QString {
        let path = expand_path(install_path);
        gacha::manifest::find(&manifest_id.to_string())
            .and_then(|m| strategies::detect_edition(&m, Path::new(&path)))
            .map(|e| QString::from(&e))
            .unwrap_or_default()
    }

    pub fn gacha_check_existing_install(
        &self,
        manifest_id: &QString,
        edition_id: &QString,
        install_path: &QString,
        temp_path: &QString,
    ) -> QString {
        let mid = manifest_id.to_string();
        let eid = edition_id.to_string();
        let path_s = expand_path(install_path);
        let temp_s = expand_path(temp_path);
        if path_s.trim().is_empty() {
            return QString::from(r#"{"bytes":0,"segments":0,"has_install":false}"#);
        }
        let Ok(owned) = TargetBuf::find(&mid, &eid) else {
            return QString::from(r#"{"bytes":0,"segments":0,"has_install":false}"#);
        };
        let install = PathBuf::from(path_s.trim());
        let temp = if temp_s.trim().is_empty() {
            None
        } else {
            Some(PathBuf::from(temp_s.trim()))
        };
        let info = strategies::inspect_existing(owned.target(), &install, temp.as_deref());
        let json = serde_json::json!({
            "bytes": info.scratch_bytes,
            "segments": info.segments,
            "has_install": info.has_install,
            "installed_version": info.installed_version,
            "installed_packs": info.installed_packs,
        });
        QString::from(&json.to_string())
    }

    pub fn gacha_import_after_install(
        mut self: Pin<&mut Self>,
        manifest_id: &QString,
        edition_id: &QString,
        install_path: &QString,
        runner_version: &QString,
        prefix_path: &QString,
        options_csv: &QString,
        packs_csv: &QString,
        merge_with: &QString,
    ) -> QString {
        use omikuji_core::library::{
            GraphicsConfig, LaunchConfig, Metadata, RunnerConfig, RunnerType, SourceConfig,
            SystemConfig, WineConfig,
        };

        let mid = manifest_id.to_string();
        let eid = edition_id.to_string();
        let install_s = expand_path(install_path);
        let prefix_s = prefix_path.to_string();
        let runner_s = runner_version.to_string();

        let owned = match TargetBuf::find(&mid, &eid) {
            Ok(owned) => owned,
            Err(e) => {
                tracing::warn!("{e:#}");
                return QString::default();
            }
        };
        let target = owned.target();
        let (manifest, edition) = (target.manifest, target.edition);
        let display_s = manifest.display_name_for(edition);
        let app_id = target.app_id();

        let exe = Path::new(&install_s).join(&edition.exe);

        let existing = self
            .library
            .game
            .iter()
            .find(|g| g.source.kind == SourceKind::Gacha && g.metadata.exe == exe)
            .map(|g| g.metadata.id.clone());
        if let Some(id) = existing {
            tracing::info!("already in library: {}", exe.display());
            if strategies::abilities(target).import {
                self.update_game(&id, |game| game.source.app_id = app_id);
            }
            return QString::default();
        }

        let categories = [edition.publisher.as_str(), "Gacha"]
            .into_iter()
            .filter(|category| !category.is_empty())
            .map(String::from)
            .collect();
        let game_id = generate_id();

        let mut game = Game {
            metadata: Metadata {
                categories,
                ..Metadata::new(game_id.clone(), manifest.display_name.clone(), exe)
            },
            source: SourceConfig {
                kind: SourceKind::Gacha,
                app_id: app_id.clone(),
                ..SourceConfig::default()
            },
            runner: RunnerConfig {
                runner_type: RunnerType::Wine,
            },
            wine: WineConfig {
                version: runner_s,
                prefix: prefix_s,
                ..WineConfig::default()
            },
            launch: LaunchConfig::default(),
            graphics: GraphicsConfig::default(),
            system: SystemConfig::default(),
        };
        edition.effect.apply(&mut game.launch);
        let accepted = csv_ids(options_csv);
        let companion = edition.apply_options(&accepted, &mut game.launch).cloned();
        if let Err(e) =
            strategies::apply_pack_effects(target, &csv_ids(packs_csv), &mut game.launch)
        {
            tracing::warn!(
                "{} registered without its pack's launch args: {e:#}",
                display_s
            );
        }
        game.seed_from_defaults(&Defaults::load());

        if let Err(e) = Library::save_game(&game) {
            tracing::error!("failed to save: {}", e);
            return QString::default();
        }

        if let Some(spec) = companion {
            tokio::spawn(async move {
                match spec.ensure().await {
                    Ok(path) => tracing::info!("fetched {} to {}", spec.name, path.display()),
                    Err(e) => tracing::error!("couldn't fetch {}: {:#}", spec.name, e),
                }
            });
        }

        let install_path_buf = PathBuf::from(&install_s);
        if gacha::state::read_installed_version(&manifest.id, &edition.id).is_none() {
            if let Some(version) = strategies::read_install_version(target, &install_path_buf) {
                gacha::state::write_installed_version(&manifest.id, &edition.id, &version);
                tracing::info!(
                    "detected version {} for {} {}",
                    version,
                    manifest.id,
                    edition.id
                );
            } else {
                tracing::warn!(
                    "couldn't detect version on disk for {} {}, update check skipped until next install",
                    manifest.id,
                    edition.id
                );
            }
        }

        let id_for_media = game.metadata.id.clone();
        let qt_thread = self.as_mut().qt_thread();
        let on_asset = super::media_changed_notifier(qt_thread, id_for_media.clone());
        std::thread::spawn(move || {
            gacha::art::fetch_into_library_cache(
                MediaSlot::Live,
                owned.target(),
                &id_for_media,
                on_asset,
            );
        });

        self.as_mut().add_game(game);
        tracing::info!("imported '{}' ({}) as id '{}'", display_s, app_id, game_id);

        let id = QString::from(&game_id);
        self.merge_games(&id, merge_with);
        id
    }
}

fn select_on_draft(
    draft: &mut Draft,
    control_id: &str,
    choice: Option<&str>,
) -> anyhow::Result<()> {
    let control = controls::launch_controls(&draft.game)
        .into_iter()
        .find(|c| c.id == control_id)
        .ok_or_else(|| anyhow::anyhow!("unknown launch control {control_id}"))?;
    let mut launch = draft.game.launch.clone();
    control.select(&mut launch, choice)?;
    draft.edit("launch.args".into(), shell_args::join(&launch.args));
    draft.edit(
        "launch.env".into(),
        serde_json::to_string(&launch.env).unwrap_or_default(),
    );
    Ok(())
}
