#![allow(clippy::too_many_arguments)]

mod changelog;
mod cloud_saves;
mod drains;
mod epic;
mod gacha;
mod gog;
mod launch;
mod nile;
mod scripts;
mod shortcuts;
mod steam;
mod updates;
mod versions;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel;

        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qbytearray.h");
        type QByteArray = cxx_qt_lib::QByteArray;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[base = QAbstractListModel]
        #[qproperty(i32, count)]
        #[qproperty(bool, preparing)]
        #[qproperty(bool, wine_command_running, cxx_name = "wineCommandRunning")]
        #[qproperty(i32, draft_revision, cxx_name = "draftRevision")]
        type GameModel = super::GameModelRust;
    }

    unsafe extern "RustQt" {
        #[qsignal]
        fn game_stopped(self: Pin<&mut GameModel>, game_id: &QString);

        #[qsignal]
        #[cxx_name = "launchProceeding"]
        fn launch_proceeding(self: Pin<&mut GameModel>, game_id: &QString);

        // payload is json: { "download": "123", "install": "456", "error": "" }
        // sizes are stringified u64 becuase js Number loses precision above 2^53
        #[qsignal]
        fn install_size_result(self: Pin<&mut GameModel>, request_id: &QString, payload: &QString);

        #[qsignal]
        fn game_details_result(self: Pin<&mut GameModel>, request_id: &QString, payload: &QString);

        #[qsignal]
        fn notification(
            self: Pin<&mut GameModel>,
            level: &QString,
            title: &QString,
            message: &QString,
        );

        // download_size is stringified u64, same js precision reason as install_size_result
        #[qsignal]
        fn update_required(
            self: Pin<&mut GameModel>,
            game_id: &QString,
            app_id: &QString,
            display_name: &QString,
            from_version: &QString,
            to_version: &QString,
            download_size: &QString,
            can_diff: bool,
            delta_supported: bool,
            kind: &QString,
        );

        #[qsignal]
        fn updates_queued(
            self: Pin<&mut GameModel>,
            epic_count: i32,
            gog_count: i32,
            nile_count: i32,
            gacha_count: i32,
        );

        #[qsignal]
        #[cxx_name = "gameLogAppended"]
        fn game_log_appended(self: Pin<&mut GameModel>, game_id: &QString);

        #[qsignal]
        #[cxx_name = "mediaChanged"]
        fn media_changed(self: Pin<&mut GameModel>, game_id: &QString);

        #[qsignal]
        #[cxx_name = "draftRebased"]
        fn draft_rebased(self: Pin<&mut GameModel>, game_id: &QString);

        #[qsignal]
        #[cxx_name = "mediaCandidatesReady"]
        fn media_candidates_ready(
            self: Pin<&mut GameModel>,
            game_id: &QString,
            kind: &QString,
            payload: &QString,
        );

        #[qsignal]
        #[cxx_name = "mediaPickFailed"]
        fn media_pick_failed(self: Pin<&mut GameModel>, game_id: &QString, error: &QString);

        #[qsignal]
        #[cxx_name = "packSizesReady"]
        fn pack_sizes_ready(self: Pin<&mut GameModel>, game_id: &QString, payload: &QString);

        #[qsignal]
        #[cxx_name = "pullsHistoryRefreshed"]
        fn pulls_history_refreshed(
            self: Pin<&mut GameModel>,
            game_id: &QString,
            account: &QString,
            error: &QString,
        );

        #[qsignal]
        #[cxx_name = "showcaseChanged"]
        fn showcase_changed(self: Pin<&mut GameModel>, game_id: &QString);

        #[qsignal]
        #[cxx_name = "prepareOutput"]
        fn prepare_output(self: Pin<&mut GameModel>, line: &QString);

        #[qsignal]
        #[cxx_name = "prepareFinished"]
        fn prepare_finished(self: Pin<&mut GameModel>, ok: bool, error: &QString);

        #[qsignal]
        #[cxx_name = "wineCommandOutput"]
        fn wine_command_output(self: Pin<&mut GameModel>, line: &QString);

        #[qsignal]
        #[cxx_name = "wineCommandFinished"]
        fn wine_command_finished(self: Pin<&mut GameModel>, ok: bool, error: &QString);

        #[qsignal]
        fn error_required(
            self: Pin<&mut GameModel>,
            game_id: &QString,
            display_name: &QString,
            title: &QString,
            message: &QString,
            action: &QString,
        );

        #[qsignal]
        #[cxx_name = "saveConflict"]
        fn save_conflict(
            self: Pin<&mut GameModel>,
            game_id: &QString,
            option: &QString,
            local_secs: f64,
            cloud_secs: f64,
        );

        #[cxx_name = "rowCount"]
        #[cxx_override]
        fn row_count(self: &GameModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &GameModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_name = "roleNames"]
        #[cxx_override]
        fn role_names(self: &GameModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        fn begin_new_game(self: Pin<&mut GameModel>) -> QMap_QString_QVariant;

        #[qinvokable]
        fn get_draft_config(self: &GameModel) -> QMap_QString_QVariant;

        #[qinvokable]
        fn draft_dirty(self: &GameModel) -> bool;

        #[qinvokable]
        fn draft_env_as_shell(self: &GameModel) -> QString;

        #[qinvokable]
        fn update_draft_field(self: Pin<&mut GameModel>, key: &QString, value: &QString) -> bool;

        #[qinvokable]
        fn commit_new_game(self: Pin<&mut GameModel>) -> QString;

        #[qinvokable]
        fn discard_draft(self: Pin<&mut GameModel>);

        #[qinvokable]
        #[cxx_name = "applySortMode"]
        fn apply_sort_mode(self: Pin<&mut GameModel>, value: &QString);

        #[qinvokable]
        #[cxx_name = "moveGames"]
        fn move_games(self: Pin<&mut GameModel>, ids: &QString, to: i32);

        #[qinvokable]
        #[cxx_name = "commitOrder"]
        fn commit_order(self: Pin<&mut GameModel>);

        #[qinvokable]
        fn begin_edit_game(self: Pin<&mut GameModel>, index: i32) -> QMap_QString_QVariant;

        #[qinvokable]
        fn commit_edit_game(self: Pin<&mut GameModel>, game_id: &QString) -> bool;

        #[qinvokable]
        fn remove_game(self: Pin<&mut GameModel>, index: i32);

        #[qinvokable]
        fn remove_game_with_prefix(self: Pin<&mut GameModel>, index: i32);

        #[qinvokable]
        #[cxx_name = "removeGames"]
        fn remove_games(self: Pin<&mut GameModel>, ids: &QString, with_prefix: bool);

        #[qinvokable]
        #[cxx_name = "mergeGames"]
        fn merge_games(self: Pin<&mut GameModel>, ids: &QString, shown: &QString);

        #[qinvokable]
        #[cxx_name = "unmergeGames"]
        fn unmerge_games(self: Pin<&mut GameModel>, id: &QString);

        #[qinvokable]
        #[cxx_name = "showVersion"]
        fn show_version(self: Pin<&mut GameModel>, id: &QString);

        #[qinvokable]
        #[cxx_name = "versionsJson"]
        fn versions_json(self: &GameModel, index: i32) -> QString;

        #[qinvokable]
        #[cxx_name = "versionNamed"]
        fn version_named(self: &GameModel, index: i32, text: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "prefixesFor"]
        fn prefixes_for(self: &GameModel, ids: &QString) -> QString;

        #[qinvokable]
        fn refresh(self: Pin<&mut GameModel>, selected_index: i32) -> QString;

        #[qinvokable]
        fn get_game(self: &GameModel, index: i32) -> QMap_QString_QVariant;

        #[qinvokable]
        #[cxx_name = "gameSummariesJson"]
        fn game_summaries_json(self: &GameModel) -> QString;

        #[qinvokable]
        fn cache_dir(self: &GameModel) -> QString;

        #[qinvokable]
        fn library_dir(self: &GameModel) -> QString;

        #[qinvokable]
        fn launch_game(self: Pin<&mut GameModel>, index: i32, option: &QString) -> bool;

        #[qinvokable]
        fn launch_game_force(self: &GameModel, index: i32, option: &QString) -> bool;

        #[qinvokable]
        fn launch_keeping_save(
            self: &GameModel,
            index: i32,
            option: &QString,
            side: &QString,
        ) -> bool;

        #[qinvokable]
        fn launch_options(self: &GameModel, index: i32) -> QString;

        #[qinvokable]
        fn launch_choice_missing(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn missing_component(self: &GameModel, index: i32) -> QString;

        #[qinvokable]
        fn needs_prefix_prep(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn prepare_prefix(self: Pin<&mut GameModel>, index: i32);

        #[qinvokable]
        fn exe_needs_prefix_prep(
            self: &GameModel,
            target: &QString,
            runner: &QString,
            prefix: &QString,
        ) -> bool;

        #[qinvokable]
        fn prepare_exe_prefix(
            self: Pin<&mut GameModel>,
            target: &QString,
            runner: &QString,
            prefix: &QString,
        );

        #[qinvokable]
        fn launch_exe(
            self: &GameModel,
            target: &QString,
            runner: &QString,
            prefix: &QString,
            show_logs: bool,
        ) -> bool;

        #[qinvokable]
        fn launch_exe_in_game(
            self: &GameModel,
            target: &QString,
            game_id: &QString,
            show_logs: bool,
        ) -> bool;

        #[qinvokable]
        fn run_target_label(self: &GameModel) -> QString;

        #[qinvokable]
        fn prefix_games_json(self: &GameModel) -> QString;

        #[qinvokable]
        fn run_exe_path(self: &GameModel) -> QString;

        #[qinvokable]
        fn quit_now(self: &GameModel);

        #[qinvokable]
        fn check_game_update(self: &GameModel, game_id: &QString) -> bool;

        #[qinvokable]
        fn dismiss_predownload(self: Pin<&mut GameModel>, game_id: &QString, version: &QString);

        #[qinvokable]
        fn scan_all_for_updates(self: Pin<&mut GameModel>);

        #[qinvokable]
        #[cxx_name = "syncPlaytime"]
        fn sync_playtime(self: &GameModel);

        #[qinvokable]
        #[cxx_name = "refreshLatestRunners"]
        fn refresh_latest_runners(self: Pin<&mut GameModel>);

        #[qsignal]
        #[cxx_name = "latestRefreshQueued"]
        fn latest_refresh_queued(self: Pin<&mut GameModel>, sources: &QString);

        #[qsignal]
        #[cxx_name = "latestRefreshDone"]
        fn latest_refresh_done(self: Pin<&mut GameModel>, source: &QString);

        #[qinvokable]
        fn is_running(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn is_any_running(self: &GameModel) -> bool;

        #[qinvokable]
        fn is_launching(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn logs_dir(self: &GameModel) -> QString;

        #[qinvokable]
        fn get_game_config(self: &GameModel, index: i32) -> QMap_QString_QVariant;

        #[qinvokable]
        fn update_game_field(
            self: Pin<&mut GameModel>,
            index: i32,
            key: &QString,
            value: &QString,
        ) -> bool;

        // id is safer than index here; index can shift during a concurrent refresh
        #[qinvokable]
        fn save_game(self: Pin<&mut GameModel>, game_id: &QString) -> bool;

        #[qinvokable]
        fn refetch_media(self: Pin<&mut GameModel>, game_id: &QString);

        #[qinvokable]
        fn resolve_media(
            self: &GameModel,
            game_id: &QString,
            manual_override: &QString,
            kind: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "searchMediaCandidates"]
        fn search_media_candidates(
            self: Pin<&mut GameModel>,
            game_id: &QString,
            kind: &QString,
            sgdb_game_id: i64,
        );

        #[qinvokable]
        #[cxx_name = "pickMediaCandidate"]
        fn pick_media_candidate(
            self: Pin<&mut GameModel>,
            game_id: &QString,
            kind: &QString,
            url: &QString,
        );

        #[qinvokable]
        #[cxx_name = "removeMedia"]
        fn remove_media(self: Pin<&mut GameModel>, game_id: &QString, kind: &QString);

        #[qinvokable]
        #[cxx_name = "applyDefaultsToExistingGames"]
        fn apply_defaults_to_existing_games(
            self: Pin<&mut GameModel>,
            keys_csv: &QString,
            game_ids_csv: &QString,
            replace_maps: bool,
        ) -> i32;

        #[qinvokable]
        fn list_runners(self: &GameModel) -> QString;

        #[qinvokable]
        fn runner_is_proton(self: &GameModel, version: &QString) -> bool;

        #[qinvokable]
        fn proton_patch_state(self: &GameModel, version: &QString) -> QString;

        #[qinvokable]
        fn dll_versions_for_kind(self: &GameModel, kind: &QString) -> QString;

        #[qinvokable]
        fn prefix_layer(self: &GameModel, prefix: &QString, kind: &QString) -> QString;

        #[qinvokable]
        fn list_gpus(self: &GameModel) -> QString;

        #[qinvokable]
        fn system_info(self: &GameModel) -> QString;

        #[qinvokable]
        fn app_version(self: &GameModel) -> QString;

        #[qinvokable]
        fn session_log_path(self: &GameModel) -> QString;

        #[qinvokable]
        fn logs_size(self: &GameModel) -> u64;

        #[qinvokable]
        fn clear_closed_logs(self: &GameModel) -> u64;

        #[qinvokable]
        fn changelog_pending(self: &GameModel) -> QString;

        #[qinvokable]
        fn mark_changelog_seen(self: &GameModel);

        #[qinvokable]
        #[cxx_name = "cpuCoreCount"]
        fn cpu_core_count(self: &GameModel) -> i32;

        #[qinvokable]
        fn stop_game(self: &GameModel, game_id: &QString);

        #[qinvokable]
        fn run_wine_tool(self: &GameModel, game_id: &QString, tool: &QString);

        #[qinvokable]
        fn run_wine_command(self: Pin<&mut GameModel>, game_id: &QString, command: &QString);

        #[qinvokable]
        #[cxx_name = "expandVars"]
        fn expand_vars(self: &GameModel, text: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "expandGameVars"]
        fn expand_game_vars(self: &GameModel, game_id: &QString, text: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "expandGlobalVars"]
        fn expand_global_vars(self: &GameModel, text: &QString) -> QString;

        #[qinvokable]
        fn run_wine_exe(self: &GameModel, game_id: &QString, exe_path: &QString);

        #[qinvokable]
        fn check_exited_games(self: Pin<&mut GameModel>);

        #[qinvokable]
        fn drain_game_log_events(self: Pin<&mut GameModel>);

        #[qinvokable]
        fn game_log_since(self: &GameModel, game_id: &QString, seq: u64) -> QString;

        #[qinvokable]
        fn clear_game_log(self: &GameModel, game_id: &QString);

        #[qinvokable]
        fn save_game_log(self: &GameModel, game_id: &QString) -> QString;

        #[qinvokable]
        fn drain_notifications(self: Pin<&mut GameModel>);

        #[qinvokable]
        fn drain_launch_requests(self: Pin<&mut GameModel>);

        #[qinvokable]
        fn drain_update_notifications(self: Pin<&mut GameModel>);

        #[qinvokable]
        fn drain_errors(self: Pin<&mut GameModel>);

        #[qinvokable]
        fn drain_save_conflicts(self: Pin<&mut GameModel>);

        #[qinvokable]
        fn index_of_id(self: &GameModel, game_id: &QString) -> i32;

        #[qinvokable]
        fn enqueue_game_update(
            self: Pin<&mut GameModel>,
            game_id: &QString,
            from_version: &QString,
        ) -> QString;

        #[qinvokable]
        fn enqueue_game_predownload(
            self: Pin<&mut GameModel>,
            game_id: &QString,
            from_version: &QString,
            to_version: &QString,
        ) -> QString;

        #[qinvokable]
        fn enqueue_game_repair(self: Pin<&mut GameModel>, game_id: &QString) -> QString;

        #[qinvokable]
        fn add_gacha_pack(self: Pin<&mut GameModel>, game_id: &QString, pack: &QString) -> QString;

        #[qinvokable]
        fn game_supports_repair(self: &GameModel, game_id: &QString) -> bool;

        #[qinvokable]
        fn browse_files(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn has_logs_folder(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn open_logs_folder(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn create_desktop_shortcut(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn create_menu_shortcut(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn remove_desktop_shortcut(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn remove_menu_shortcut(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn has_desktop_shortcut(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn has_menu_shortcut(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn create_steam_shortcut(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn remove_steam_shortcut(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn has_steam_shortcut(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn steam_shortcut_available(self: &GameModel, index: i32) -> bool;

        #[qinvokable]
        fn duplicate_game(self: Pin<&mut GameModel>, index: i32) -> bool;

        #[qinvokable]
        fn steam_import_game(self: Pin<&mut GameModel>, appid: &QString, name: &QString) -> bool;

        #[qinvokable]
        fn steam_local_library_image(self: &GameModel, appid: &QString) -> QString;

        #[qinvokable]
        fn is_flatpak(self: &GameModel) -> bool;

        // blocking http inside the tokio runtime panics; we escape to an os thread first
        #[qinvokable]
        fn steam_sync_playtime(self: Pin<&mut GameModel>);

        #[qinvokable]
        #[cxx_name = "hasSteamApiKey"]
        fn has_steam_api_key(self: &GameModel) -> bool;

        #[qinvokable]
        fn disk_free_space(self: &GameModel, path: &QString) -> QString;

        #[qinvokable]
        fn disk_total_space(self: &GameModel, path: &QString) -> QString;

        #[qinvokable]
        fn is_tmpfs(self: &GameModel, path: &QString) -> bool;

        #[qinvokable]
        fn epic_check_existing_install(
            self: &GameModel,
            app_name: &QString,
            install_path: &QString,
        ) -> QString;

        #[qinvokable]
        fn installed_dlcs(self: &GameModel, game_id: &QString) -> QString;

        #[qinvokable]
        fn uninstall_dlc(self: Pin<&mut GameModel>, game_id: &QString, dlc_id: &QString) -> bool;

        #[qinvokable]
        fn uninstall_store_game(self: &GameModel, game_id: &QString) -> bool;

        #[qinvokable]
        fn epic_dir_has_game(
            self: &GameModel,
            launch_exe: &QString,
            install_path: &QString,
        ) -> bool;

        #[qinvokable]
        fn fetch_epic_install_size(
            self: Pin<&mut GameModel>,
            request_id: &QString,
            app_name: &QString,
        );

        #[qinvokable]
        fn fetch_epic_game_details(
            self: Pin<&mut GameModel>,
            request_id: &QString,
            app_name: &QString,
        );

        #[qinvokable]
        fn drain_install_sizes(self: Pin<&mut GameModel>);

        #[qinvokable]
        fn drain_game_details(self: Pin<&mut GameModel>);

        // calls glibc malloc_trim to return freed heap to the os
        #[qinvokable]
        fn trim_heap(self: &GameModel);

        #[qinvokable]
        fn register_game_json(self: Pin<&mut GameModel>, game_json: &QString) -> QString;

        #[qinvokable]
        fn epic_import_after_install(
            self: Pin<&mut GameModel>,
            app_name: &QString,
            display_name: &QString,
            prefix_path: &QString,
            runner_version: &QString,
            dlcs: &QString,
        ) -> QString;

        #[qinvokable]
        fn gog_check_existing_install(
            self: &GameModel,
            app_name: &QString,
            install_path: &QString,
        ) -> QString;

        #[qinvokable]
        fn gog_dir_has_game(self: &GameModel, app_id: &QString, install_path: &QString) -> bool;

        #[qinvokable]
        fn fetch_gog_install_size(
            self: Pin<&mut GameModel>,
            request_id: &QString,
            app_name: &QString,
        );

        #[qinvokable]
        fn fetch_gog_game_details(
            self: Pin<&mut GameModel>,
            request_id: &QString,
            app_name: &QString,
        );

        #[qinvokable]
        fn gog_import_after_install(
            self: Pin<&mut GameModel>,
            app_name: &QString,
            display_name: &QString,
            prefix_path: &QString,
            runner_version: &QString,
            dlcs: &QString,
        ) -> QString;

        #[qinvokable]
        fn nile_check_existing_install(
            self: &GameModel,
            app_name: &QString,
            install_path: &QString,
        ) -> QString;

        #[qinvokable]
        fn nile_dir_has_game(self: &GameModel, app_id: &QString, install_path: &QString) -> bool;

        #[qinvokable]
        fn fetch_nile_install_size(
            self: Pin<&mut GameModel>,
            request_id: &QString,
            app_name: &QString,
        );

        #[qinvokable]
        fn nile_import_after_install(
            self: Pin<&mut GameModel>,
            app_name: &QString,
            display_name: &QString,
            prefix_path: &QString,
            runner_version: &QString,
        ) -> QString;

        #[qinvokable]
        fn get_gacha_manifest(self: &GameModel, manifest_id: &QString) -> QString;

        #[qinvokable]
        fn gacha_manifest_for_app_id(self: &GameModel, app_id: &QString) -> QString;

        #[qinvokable]
        fn gacha_packs(self: &GameModel, game_id: &QString) -> QString;

        #[qinvokable]
        fn gacha_actions(self: &GameModel, game_id: &QString) -> QString;

        #[qinvokable]
        fn run_gacha_action(self: &GameModel, game_id: &QString, action: &QString);

        #[qinvokable]
        fn remove_gacha_pack(
            self: Pin<&mut GameModel>,
            game_id: &QString,
            pack: &QString,
        ) -> QString;

        #[qinvokable]
        fn gacha_pack_removal(self: &GameModel, pack: &QString) -> QString;

        #[qinvokable]
        fn fetch_gacha_pack_sizes(self: Pin<&mut GameModel>, game_id: &QString);

        #[qinvokable]
        fn pulls_history(self: &GameModel, game_id: &QString, account: &QString) -> QString;

        #[qinvokable]
        fn refresh_pulls_history(self: Pin<&mut GameModel>, game_id: &QString);

        #[qinvokable]
        fn gacha_showcase(self: &GameModel, game_id: &QString, language: &QString) -> QString;

        #[qinvokable]
        fn refresh_gacha_showcase(self: Pin<&mut GameModel>, game_id: &QString, language: &QString);

        #[qinvokable]
        fn fetch_gacha_video(self: Pin<&mut GameModel>, game_id: &QString, language: &QString);

        #[qinvokable]
        fn gacha_launch_controls(self: &GameModel) -> QString;

        #[qinvokable]
        fn select_gacha_launch_choice(
            self: Pin<&mut GameModel>,
            control_id: &QString,
            choice_id: &QString,
        ) -> QString;

        #[qinvokable]
        fn fetch_gacha_install_size(
            self: Pin<&mut GameModel>,
            request_id: &QString,
            manifest_id: &QString,
            edition_id: &QString,
            packs_csv: &QString,
        );

        #[qinvokable]
        fn gacha_folder_name(
            self: &GameModel,
            manifest_id: &QString,
            edition_id: &QString,
        ) -> QString;

        #[qinvokable]
        #[cxx_name = "gachaOtherEdition"]
        fn gacha_other_edition(self: &GameModel, app_id: &QString) -> QString;

        #[qinvokable]
        fn gacha_pack_picker(
            self: &GameModel,
            manifest_id: &QString,
            edition_id: &QString,
        ) -> QString;

        #[qinvokable]
        fn gacha_check_existing_install(
            self: &GameModel,
            manifest_id: &QString,
            edition_id: &QString,
            install_path: &QString,
            temp_path: &QString,
        ) -> QString;

        #[qinvokable]
        fn gacha_detect_edition(
            self: &GameModel,
            manifest_id: &QString,
            install_path: &QString,
        ) -> QString;

        #[qinvokable]
        fn gacha_import_after_install(
            self: Pin<&mut GameModel>,
            manifest_id: &QString,
            edition_id: &QString,
            install_path: &QString,
            runner_version: &QString,
            prefix_path: &QString,
            options_csv: &QString,
            packs_csv: &QString,
            merge_with: &QString,
        ) -> QString;

        #[qinvokable]
        fn epic_toggle_overlay(self: Pin<&mut GameModel>, game_id: &QString, enable: bool) -> bool;

        #[qinvokable]
        fn epic_overlay_is_installed(self: &GameModel) -> bool;

        #[qinvokable]
        fn set_cloud_saves(self: Pin<&mut GameModel>, game_id: &QString, enable: bool) -> bool;

        #[qinvokable]
        fn has_save_backups(self: &GameModel, game_id: &QString) -> bool;

        #[qinvokable]
        fn open_save_backups(self: &GameModel, game_id: &QString) -> bool;
    }

    unsafe extern "RustQt" {
        #[cxx_name = "beginInsertRows"]
        #[inherit]
        fn begin_insert_rows(
            self: Pin<&mut GameModel>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );

        #[cxx_name = "endInsertRows"]
        #[inherit]
        fn end_insert_rows(self: Pin<&mut GameModel>);

        #[cxx_name = "beginRemoveRows"]
        #[inherit]
        fn begin_remove_rows(
            self: Pin<&mut GameModel>,
            parent: &QModelIndex,
            first: i32,
            last: i32,
        );

        #[cxx_name = "endRemoveRows"]
        #[inherit]
        fn end_remove_rows(self: Pin<&mut GameModel>);

        #[cxx_name = "beginMoveRows"]
        #[inherit]
        fn begin_move_rows(
            self: Pin<&mut GameModel>,
            source_parent: &QModelIndex,
            source_first: i32,
            source_last: i32,
            destination_parent: &QModelIndex,
            destination_child: i32,
        ) -> bool;

        #[cxx_name = "endMoveRows"]
        #[inherit]
        fn end_move_rows(self: Pin<&mut GameModel>);

        #[cxx_name = "beginResetModel"]
        #[inherit]
        fn begin_reset_model(self: Pin<&mut GameModel>);

        #[cxx_name = "endResetModel"]
        #[inherit]
        fn end_reset_model(self: Pin<&mut GameModel>);

        #[cxx_name = "index"]
        #[inherit]
        fn model_index(
            self: &GameModel,
            row: i32,
            column: i32,
            parent: &QModelIndex,
        ) -> QModelIndex;

        #[cxx_name = "dataChanged"]
        #[inherit]
        fn data_changed(
            self: Pin<&mut GameModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    impl cxx_qt::Threading for GameModel {}
}

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::pin::Pin;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QMap, QMapPair_QString_QVariant, QModelIndex,
    QString, QVariant,
};

use mitsuki_core::app_settings::AppSettings;
use mitsuki_core::defaults::Defaults;
use mitsuki_core::gacha::art;
use mitsuki_core::gacha::module::TargetBuf;
use mitsuki_core::i18n::Phrase;
use mitsuki_core::launch::{
    WineVariant, effective_prefix, format_env_as_shell, missing_component, prefix_path_for,
};
use mitsuki_core::library::{Game, Library, SourceKind, rfc3339_now, version_labels};
use mitsuki_core::media::{self, MediaType};
use mitsuki_core::process::{self, ErrorAction, ErrorNotification};
use mitsuki_core::template_vars::TemplateVars;
use mitsuki_core::{
    desktop, dll_packs, fs_util, log_files, notifications, packaging, prefixes, runners,
    shell_args, store,
};

use super::{csv_ids, expand_path, path_qstring};
use crate::app_log;

const ROLE_ID: i32 = 0x0100;
const ROLE_NAME: i32 = 0x0101;
const ROLE_BANNER: i32 = 0x0102;
const ROLE_COLOR: i32 = 0x0103;
const ROLE_PLAYTIME: i32 = 0x0104;
const ROLE_LAST_PLAYED: i32 = 0x0105;
const ROLE_RUNNER: i32 = 0x0106;
const ROLE_EXE: i32 = 0x0107;
const ROLE_COVERART: i32 = 0x0108;
const ROLE_ICON: i32 = 0x0109;
const ROLE_FAVOURITE: i32 = 0x010A;
const ROLE_CATEGORIES: i32 = 0x010B;
const ROLE_RUNNER_TYPE: i32 = 0x010C;
const ROLE_HIDDEN: i32 = 0x010D;
const ROLE_SHOWCASE_BACKGROUND: i32 = 0x010E;
const ROLE_VERSION: i32 = 0x010F;

#[derive(Clone, Copy, PartialEq, Default)]
enum SortMode {
    #[default]
    Added,
    NameAsc,
    NameDesc,
    Custom,
}

impl SortMode {
    fn parse(v: &str) -> Self {
        match v {
            "a-z" => Self::NameAsc,
            "z-a" => Self::NameDesc,
            "custom" => Self::Custom,
            _ => Self::Added,
        }
    }
}

// merged games sort last so the visible cards are always the first rows
struct CardOrder {
    mode: SortMode,
    first_added: HashMap<String, (String, String)>,
}

impl CardOrder {
    fn new(mode: SortMode, games: &[Game]) -> Self {
        let mut first_added: HashMap<String, (String, String)> = HashMap::new();
        for game in games.iter().filter(|g| g.is_merged()) {
            let (added, id) = game.added_key();
            let key = (added.to_string(), id.to_string());
            first_added
                .entry(game.card_id().to_string())
                .and_modify(|first| *first = first.clone().min(key.clone()))
                .or_insert(key);
        }
        Self { mode, first_added }
    }

    fn added<'a>(&'a self, game: &'a Game) -> (&'a str, &'a str) {
        let own = game.added_key();
        self.first_added
            .get(game.id())
            .map_or(own, |(added, id)| own.min((added, id)))
    }

    fn cmp(&self, a: &Game, b: &Game) -> Ordering {
        let by_mode = match self.mode {
            SortMode::Added => Ordering::Equal,
            SortMode::NameAsc => a.display_sort_key().cmp(&b.display_sort_key()),
            SortMode::NameDesc => b.display_sort_key().cmp(&a.display_sort_key()),
            SortMode::Custom => {
                let position = |g: &Game| g.metadata.custom_pos.unwrap_or(u32::MAX);
                position(a).cmp(&position(b))
            }
        };
        a.is_merged()
            .cmp(&b.is_merged())
            .then(by_mode)
            .then_with(|| self.added(a).cmp(&self.added(b)))
    }

    fn is_sorted(&self, games: &[Game]) -> bool {
        games.is_sorted_by(|a, b| self.cmp(a, b) != Ordering::Greater)
    }
}

fn sort_games(mode: SortMode, games: &mut [Game]) {
    let order = CardOrder::new(mode, games);
    games.sort_by(|a, b| order.cmp(a, b));
}

fn card_count(games: &[Game]) -> i32 {
    games.iter().filter(|g| !g.is_merged()).count() as i32
}

// edits live apart from the snapshot so commit replays them onto the library game instead of clobbering whatever changed it meanwhile
struct Draft {
    game: Game,
    edits: Vec<(String, String)>,
}

impl Draft {
    fn new(game: Game) -> Self {
        Self {
            game,
            edits: Vec::new(),
        }
    }

    fn edit(&mut self, key: String, value: String) -> bool {
        if !apply_field_to_game(&mut self.game, &key, &value) {
            return false;
        }
        self.edits.retain(|(k, _)| *k != key);
        self.edits.push((key, value));
        true
    }

    fn rebase(&mut self, base: &Game) {
        self.game = base.clone();
        for (key, value) in &self.edits {
            apply_field_to_game(&mut self.game, key, value);
        }
    }
}

pub struct GameModelRust {
    library: Library,
    count: i32,
    // in-memory staging slot for the add-game page. cleared on commit/discard.
    draft: Option<Draft>,
    preparing: bool,
    wine_command_running: bool,
    draft_revision: i32,
    sort_mode: SortMode,
    dirty_order: HashSet<String>,
    version_labels: HashMap<String, String>,
}

impl Default for GameModelRust {
    fn default() -> Self {
        let mut library = Library::load().unwrap_or_default();
        report_load_errors(&library.load_errors, &[]);
        let sort_mode = SortMode::parse(&AppSettings::load().display.card_sort);
        sort_games(sort_mode, &mut library.game);
        tracing::info!("library: {} games", library.game.len());
        Self {
            count: card_count(&library.game),
            version_labels: version_labels(&library.game),
            library,
            draft: None,
            preparing: false,
            wine_command_running: false,
            draft_revision: 0,
            sort_mode,
            dirty_order: Default::default(),
        }
    }
}

fn report_load_errors(errors: &[String], already_reported: &[String]) {
    for error in errors.iter().filter(|e| !already_reported.contains(e)) {
        notifications::error(Phrase::GameLoadFailed, error.clone());
    }
}

fn runner_display(game: &Game) -> String {
    use mitsuki_core::library::RunnerType;
    match game.runner.runner_type {
        RunnerType::Steam => "Steam".to_string(),
        RunnerType::Flatpak => "Flatpak".to_string(),
        RunnerType::Native => "Native".to_string(),
        RunnerType::Wine => runners::display_name(&game.wine.version),
    }
}

macro_rules! field_get {
    (str, $m:ident, $key:literal, $v:expr) => {
        $m.insert(QString::from($key), QVariant::from(&QString::from(&*$v)));
    };
    (path, $m:ident, $key:literal, $v:expr) => {
        $m.insert(QString::from($key), QVariant::from(&path_qstring(&$v)));
    };
    (bool, $m:ident, $key:literal, $v:expr) => {
        $m.insert(QString::from($key), QVariant::from(&$v));
    };
    (int, $m:ident, $key:literal, $v:expr) => {
        $m.insert(QString::from($key), QVariant::from(&($v as i32)));
    };
    (float, $m:ident, $key:literal, $v:expr) => {
        $m.insert(QString::from($key), QVariant::from(&$v));
    };
    (json, $m:ident, $key:literal, $v:expr) => {
        if let Ok(json) = serde_json::to_string(&$v) {
            $m.insert(QString::from($key), QVariant::from(&QString::from(&*json)));
        }
    };
    (args, $m:ident, $key:literal, $v:expr) => {
        $m.insert(
            QString::from($key),
            QVariant::from(&QString::from(&*shell_args::join(&$v))),
        );
    };
    (choice, $m:ident, $key:literal, $v:expr) => {
        $m.insert(
            QString::from($key),
            QVariant::from(&QString::from($v.as_str())),
        );
    };
}

macro_rules! field_set {
    ($kind:ident readonly, $game:ident, $key:ident, $value:ident, $lit:literal, $($path:ident).+) => {};
    (str, $game:ident, $key:ident, $value:ident, $lit:literal, $($path:ident).+) => {
        if $key == $lit {
            $game.$($path).+ = $value.to_string();
            return true;
        }
    };
    (path, $game:ident, $key:ident, $value:ident, $lit:literal, $($path:ident).+) => {
        if $key == $lit {
            $game.$($path).+ = PathBuf::from($value);
            return true;
        }
    };
    (bool, $game:ident, $key:ident, $value:ident, $lit:literal, $($path:ident).+) => {
        if $key == $lit {
            $game.$($path).+ = $value == "true";
            return true;
        }
    };
    (int, $game:ident, $key:ident, $value:ident, $lit:literal, $($path:ident).+) => {
        if $key == $lit {
            $game.$($path).+ = $value.parse().unwrap_or(0);
            return true;
        }
    };
    (float, $game:ident, $key:ident, $value:ident, $lit:literal, $($path:ident).+) => {
        if $key == $lit {
            $game.$($path).+ = $value.parse().unwrap_or(0.0);
            return true;
        }
    };
    (json, $game:ident, $key:ident, $value:ident, $lit:literal, $($path:ident).+) => {
        if $key == $lit {
            if let Ok(parsed) = serde_json::from_str($value) {
                $game.$($path).+ = parsed;
            }
            return true;
        }
    };
    (args, $game:ident, $key:ident, $value:ident, $lit:literal, $($path:ident).+) => {
        if $key == $lit {
            $game.$($path).+ = shell_args::split($value);
            return true;
        }
    };
    (choice, $game:ident, $key:ident, $value:ident, $lit:literal, $($path:ident).+) => {
        if $key == $lit {
            $game.$($path).+ = $value.parse().unwrap_or_default();
            return true;
        }
    };
}

macro_rules! game_fields {
    ($( $key:literal => $kind:ident $($flag:ident)?, $($path:ident).+ ),* $(,)?) => {
        fn populate_config_map(game: &Game, m: &mut QMap<QMapPair_QString_QVariant>) {
            $( field_get!($kind, m, $key, game.$($path).+); )*
        }

        fn apply_field_to_game(game: &mut Game, key: &str, value: &str) -> bool {
            $( field_set!($kind $($flag)?, game, key, value, $key, $($path).+); )*
            tracing::warn!("unknown or read-only config key: {}", key);
            false
        }
    };
}

game_fields! {
    "meta.id" => str readonly, metadata.id,
    "meta.name" => str, metadata.name,
    "meta.sort_name" => str, metadata.sort_name,
    "meta.slug" => str, metadata.slug,
    "meta.exe" => path, metadata.exe,
    "meta.color" => str, metadata.color,
    "meta.banner" => str, metadata.banner,
    "meta.coverart" => str, metadata.coverart,
    "meta.icon" => str, metadata.icon,
    "meta.showcase_background" => str, metadata.showcase_background,
    "meta.favourite" => bool, metadata.favourite,
    "meta.hidden" => bool, metadata.hidden,
    "meta.categories" => json, metadata.categories,
    "meta.playtime" => float, metadata.playtime,

    "source.kind" => choice readonly, source.kind,
    "source.app_id" => str, source.app_id,
    "source.eos_overlay" => bool readonly, source.eos_overlay,
    "source.comet" => bool, source.comet,
    "source.cloud_saves" => bool readonly, source.cloud_saves,
    "source.save_path" => str, source.save_path,

    "runner.type" => choice, runner.runner_type,

    "wine.version" => str, wine.version,
    "wine.prefix" => str, wine.prefix,
    "wine.prefix_arch" => str, wine.prefix_arch,
    "wine.esync" => bool, wine.esync,
    "wine.fsync" => bool, wine.fsync,
    "wine.ntsync" => bool, wine.ntsync,
    "wine.dxvk" => bool, wine.dxvk,
    "wine.dxvk_version" => str, wine.dxvk_version,
    "wine.vkd3d" => bool, wine.vkd3d,
    "wine.vkd3d_version" => str, wine.vkd3d_version,
    "wine.dxvk_nvapi" => bool, wine.dxvk_nvapi,
    "wine.dxvk_nvapi_version" => str, wine.dxvk_nvapi_version,
    "wine.fsr" => bool, wine.fsr,
    "wine.battleye" => bool, wine.battleye,
    "wine.easyanticheat" => bool, wine.easyanticheat,
    "wine.dpi_scaling" => bool, wine.dpi_scaling,
    "wine.dpi" => int, wine.dpi,
    "wine.audio_driver" => str, wine.audio_driver,
    "wine.graphics_driver" => str, wine.graphics_driver,
    "wine.dll_overrides" => json, wine.dll_overrides,
    "wine.dll_override_sets" => json, wine.dll_override_sets,

    "launch.args" => args, launch.args,
    "launch.working_dir" => str, launch.working_dir,
    "launch.command_prefix" => str, launch.command_prefix,
    "launch.pre_launch_script" => str, launch.pre_launch_script,
    "launch.post_exit_script" => str, launch.post_exit_script,
    "launch.companion" => str, launch.companion,
    "launch.companion_args" => args, launch.companion_args,
    "launch.companion_when" => choice, launch.companion_when,
    "launch.companion_delay" => int, launch.companion_delay,
    "launch.env" => json, launch.env,
    "launch.env_sets" => json, launch.env_sets,
    "launch.store_option" => str, launch.store_option,

    "graphics.mangohud" => bool, graphics.mangohud,
    "graphics.gpu" => str, graphics.gpu,

    "graphics.gamescope.enabled" => bool, graphics.gamescope.enabled,
    "graphics.gamescope.width" => int, graphics.gamescope.width,
    "graphics.gamescope.height" => int, graphics.gamescope.height,
    "graphics.gamescope.game_width" => int, graphics.gamescope.game_width,
    "graphics.gamescope.game_height" => int, graphics.gamescope.game_height,
    "graphics.gamescope.fps" => int, graphics.gamescope.fps,
    "graphics.gamescope.refresh_rate" => int, graphics.gamescope.refresh_rate,
    "graphics.gamescope.fullscreen" => bool, graphics.gamescope.fullscreen,
    "graphics.gamescope.borderless" => bool, graphics.gamescope.borderless,
    "graphics.gamescope.integer_scaling" => bool, graphics.gamescope.integer_scaling,
    "graphics.gamescope.hdr" => bool, graphics.gamescope.hdr,
    "graphics.gamescope.filter" => str, graphics.gamescope.filter,
    "graphics.gamescope.fsr_sharpness" => int, graphics.gamescope.fsr_sharpness,

    "system.gamemode" => bool, system.gamemode,
    "system.prevent_sleep" => bool, system.prevent_sleep,
    "system.pulse_latency" => bool, system.pulse_latency,
    "system.cpu_limit" => int, system.cpu_limit,
    "system.discord_rpc" => bool, system.discord_rpc,
}

fn unit_variant_name(value: &impl serde::Serialize) -> QString {
    QString::from(
        serde_json::to_string(value)
            .unwrap_or_default()
            .trim_matches('"'),
    )
}

fn config_map(game: &Game) -> QMap<QMapPair_QString_QVariant> {
    let mut m = QMap::<QMapPair_QString_QVariant>::default();
    populate_config_map(game, &mut m);
    if !game.metadata.id.is_empty() || !game.wine.prefix.is_empty() {
        let resolved = prefix_path_for(game);
        m.insert(
            QString::from("wine.prefix.resolved"),
            QVariant::from(&path_qstring(&resolved)),
        );
    }
    m
}

fn media_changed_notifier(
    qt_thread: cxx_qt::CxxQtThread<qobject::GameModel>,
    game_id: String,
) -> impl FnMut(&media::MediaType) {
    move |_| {
        let id_inner = game_id.clone();
        let _ = qt_thread.queue(move |mut obj: Pin<&mut qobject::GameModel>| {
            let Some(row) = obj.library.index_of(&id_inner) else {
                return;
            };
            let idx = obj
                .as_ref()
                .model_index(row as i32, 0, &QModelIndex::default());
            let roles = cxx_qt_lib::QList::<i32>::default();
            obj.as_mut().data_changed(&idx, &idx, &roles);
            obj.as_mut().media_changed(&QString::from(&id_inner));
            obj.refresh_shortcuts(row as i32);
        });
    }
}

fn media_candidates_payload(
    games: &[media::SgdbGame],
    sgdb_game_id: u64,
    assets: &[media::SgdbAsset],
    error: &str,
) -> String {
    serde_json::json!({
        "error": error,
        "sgdbGameId": sgdb_game_id,
        "games": games,
        "assets": assets,
    })
    .to_string()
}

fn media_candidates(name: &str, media_type: &MediaType, sgdb_game_id: i64) -> String {
    let mut games = Vec::new();
    let resolved = if sgdb_game_id > 0 {
        sgdb_game_id as u64
    } else {
        match media::sgdb_search_games(name) {
            Ok(found) => {
                let Some(first) = found.first().map(|g| g.id) else {
                    return media_candidates_payload(&found, 0, &[], "");
                };
                games = found;
                first
            }
            Err(e) => return media_candidates_payload(&[], 0, &[], &e.to_string()),
        }
    };

    match media::sgdb_assets_for(media_type, resolved) {
        Ok(assets) => media_candidates_payload(&games, resolved, &assets, ""),
        Err(e) => media_candidates_payload(&games, resolved, &[], &e.to_string()),
    }
}

fn ok_bool<T, E: std::fmt::Display>(op: &str, result: Result<T, E>) -> bool {
    match result {
        Ok(_) => true,
        Err(e) => {
            tracing::error!("{}: {}", op, e);
            false
        }
    }
}

impl qobject::GameModel {
    pub(crate) fn game_at(&self, index: i32) -> Option<&Game> {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.library.game.get(i))
    }

    fn cards(&self) -> &[Game] {
        &self.library.game[..self.count as usize]
    }

    fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.count
    }

    fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let row = index.row() as usize;
        let Some(game) = self.library.game.get(row) else {
            return QVariant::default();
        };

        match role {
            ROLE_ID => QVariant::from(&QString::from(&*game.metadata.id)),
            ROLE_NAME => QVariant::from(&QString::from(&*game.metadata.name)),
            ROLE_COLOR => QVariant::from(&QString::from(&*game.metadata.color)),
            ROLE_PLAYTIME => QVariant::from(&game.metadata.playtime),
            ROLE_LAST_PLAYED => QVariant::from(&QString::from(&*game.metadata.last_played)),
            ROLE_RUNNER => QVariant::from(&QString::from(&*runner_display(game))),
            ROLE_EXE => QVariant::from(&path_qstring(&game.metadata.exe)),

            // resolve order: manual override > cached file > empty string
            ROLE_BANNER => {
                let path = media::resolve_image(
                    &game.metadata.id,
                    &game.metadata.banner,
                    &MediaType::Banner,
                );
                QVariant::from(&QString::from(&*path))
            }
            ROLE_COVERART => {
                let path = media::resolve_image(
                    &game.metadata.id,
                    &game.metadata.coverart,
                    &MediaType::Coverart,
                );
                QVariant::from(&QString::from(&*path))
            }
            ROLE_ICON => {
                let path =
                    media::resolve_image(&game.metadata.id, &game.metadata.icon, &MediaType::Icon);
                QVariant::from(&QString::from(&*path))
            }
            ROLE_SHOWCASE_BACKGROUND => {
                let path = media::resolve_image(
                    &game.metadata.id,
                    &game.metadata.showcase_background,
                    &MediaType::ShowcaseBackground,
                );
                QVariant::from(&QString::from(&*path))
            }
            ROLE_FAVOURITE => QVariant::from(&game.metadata.favourite),
            ROLE_HIDDEN => QVariant::from(&game.metadata.hidden),
            ROLE_VERSION => QVariant::from(&QString::from(self.card_version(game))),
            ROLE_RUNNER_TYPE => QVariant::from(&QString::from(game.runner.runner_type.as_str())),
            ROLE_CATEGORIES => match serde_json::to_string(&game.metadata.categories) {
                Ok(json) => QVariant::from(&QString::from(&json)),
                Err(_) => QVariant::from(&QString::from("[]")),
            },
            _ => QVariant::default(),
        }
    }

    fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        let mut hash = QHash::<QHashPair_i32_QByteArray>::default();
        hash.insert_clone(&ROLE_ID, &QByteArray::from("gameId"));
        hash.insert_clone(&ROLE_NAME, &QByteArray::from("name"));
        hash.insert_clone(&ROLE_BANNER, &QByteArray::from("banner"));
        hash.insert_clone(&ROLE_COLOR, &QByteArray::from("color"));
        hash.insert_clone(&ROLE_PLAYTIME, &QByteArray::from("playtime"));
        hash.insert_clone(&ROLE_LAST_PLAYED, &QByteArray::from("lastPlayed"));
        hash.insert_clone(&ROLE_RUNNER, &QByteArray::from("runner"));
        hash.insert_clone(&ROLE_EXE, &QByteArray::from("exe"));
        hash.insert_clone(&ROLE_COVERART, &QByteArray::from("coverart"));
        hash.insert_clone(&ROLE_ICON, &QByteArray::from("icon"));
        hash.insert_clone(&ROLE_FAVOURITE, &QByteArray::from("favourite"));
        hash.insert_clone(&ROLE_HIDDEN, &QByteArray::from("hidden"));
        hash.insert_clone(&ROLE_CATEGORIES, &QByteArray::from("categories"));
        hash.insert_clone(&ROLE_RUNNER_TYPE, &QByteArray::from("runnerType"));
        hash.insert_clone(&ROLE_VERSION, &QByteArray::from("version"));
        hash.insert_clone(
            &ROLE_SHOWCASE_BACKGROUND,
            &QByteArray::from("showcaseBackground"),
        );
        hash
    }

    fn begin_new_game(mut self: Pin<&mut Self>) -> QMap<QMapPair_QString_QVariant> {
        let mut game = Game::new(String::new(), PathBuf::new());
        game.seed_from_defaults(&Defaults::load());
        let m = config_map(&game);
        self.as_mut().rust_mut().get_mut().draft = Some(Draft::new(game));
        self.bump_draft_revision();
        m
    }

    fn get_draft_config(&self) -> QMap<QMapPair_QString_QVariant> {
        match &self.rust().draft {
            Some(draft) => config_map(&draft.game),
            None => QMap::<QMapPair_QString_QVariant>::default(),
        }
    }

    fn draft_dirty(&self) -> bool {
        let Some(draft) = &self.rust().draft else {
            return false;
        };
        let id = &draft.game.metadata.id;
        self.library
            .game(id)
            .is_some_and(|base| draft.game != *base || media::has_pending(id))
    }

    fn draft_env_as_shell(&self) -> QString {
        self.rust()
            .draft
            .as_ref()
            .map(|draft| {
                let vars = TemplateVars::for_game(&draft.game);
                QString::from(&format_env_as_shell(&draft.game, &vars))
            })
            .unwrap_or_default()
    }

    fn update_draft_field(mut self: Pin<&mut Self>, key: &QString, value: &QString) -> bool {
        let Some(draft) = self.as_mut().rust_mut().get_mut().draft.as_mut() else {
            return false;
        };
        let edited = draft.edit(key.to_string(), value.to_string());
        if edited {
            self.bump_draft_revision();
        }
        edited
    }

    fn bump_draft_revision(mut self: Pin<&mut Self>) {
        let next = self.draft_revision().wrapping_add(1);
        self.as_mut().set_draft_revision(next);
    }

    fn rebase_draft(mut self: Pin<&mut Self>) {
        let rust = self.as_mut().rust_mut().get_mut();
        let Some(draft) = rust.draft.as_mut() else {
            return;
        };
        let id = draft.game.metadata.id.clone();
        let Some(base) = rust.library.game(&id) else {
            return;
        };
        draft.rebase(base);
        self.as_mut().draft_rebased(&QString::from(&id));
        self.bump_draft_revision();
    }

    pub(crate) fn update_game(
        mut self: Pin<&mut Self>,
        game_id: &str,
        change: impl FnOnce(&mut Game),
    ) -> Option<Game> {
        let row = self.library.index_of(game_id)?;
        let game = &mut self.as_mut().rust_mut().get_mut().library.game[row];
        change(game);
        if let Err(e) = Library::save_game(game) {
            tracing::error!("failed to save '{}': {}", game_id, e);
        }
        let updated = game.clone();
        self.as_mut().notify_row(row);
        self.as_mut().rebase_draft();
        Some(updated)
    }

    pub(crate) fn add_game(mut self: Pin<&mut Self>, game: Game) -> i32 {
        let row = self.as_mut().insert_game_sorted(game);
        let behavior = AppSettings::load().behavior;
        if behavior.desktop_shortcut_on_add {
            self.create_desktop_shortcut(row);
        }
        if behavior.menu_shortcut_on_add {
            self.create_menu_shortcut(row);
        }
        if behavior.steam_shortcut_on_add && self.steam_shortcut_available(row) {
            self.create_steam_shortcut(row);
        }
        row
    }

    fn insert_game_sorted(mut self: Pin<&mut Self>, game: Game) -> i32 {
        let order = CardOrder::new(self.sort_mode, &self.library.game);
        let row = self
            .library
            .game
            .partition_point(|g| order.cmp(g, &game) != Ordering::Greater) as i32;
        self.as_mut()
            .begin_insert_rows(&QModelIndex::default(), row, row);
        self.as_mut()
            .rust_mut()
            .get_mut()
            .library
            .game
            .insert(row as usize, game);
        let count = card_count(&self.library.game);
        self.as_mut().set_count(count);
        self.as_mut().end_insert_rows();
        self.as_mut().refresh_version_labels();
        row
    }

    fn resort_reset(mut self: Pin<&mut Self>) {
        let mode = self.sort_mode;
        let order = CardOrder::new(mode, &self.library.game);
        if order.is_sorted(&self.library.game) {
            return;
        }
        let cards_moved = !order.is_sorted(self.cards());
        if cards_moved {
            self.as_mut().begin_reset_model();
        }
        sort_games(mode, &mut self.as_mut().rust_mut().get_mut().library.game);
        if cards_moved {
            self.as_mut().end_reset_model();
        }
    }

    fn apply_sort_mode(mut self: Pin<&mut Self>, value: &QString) {
        let mode = SortMode::parse(&value.to_string());
        if mode == self.sort_mode {
            return;
        }
        if mode == SortMode::Custom {
            self.as_mut().materialize_custom_order();
            self.as_mut().commit_order();
        }
        self.as_mut().rust_mut().get_mut().sort_mode = mode;
        self.resort_reset();
    }

    fn materialize_custom_order(mut self: Pin<&mut Self>) {
        let rust = self.as_mut().rust_mut().get_mut();
        let mut next = rust
            .library
            .game
            .iter()
            .filter_map(|g| g.metadata.custom_pos)
            .max()
            .map_or(0, |m| m + 1);
        for game in rust.library.game.iter_mut() {
            if game.metadata.custom_pos.is_none() {
                game.metadata.custom_pos = Some(next);
                next += 1;
                rust.dirty_order.insert(game.metadata.id.clone());
            }
        }
    }

    fn move_games(mut self: Pin<&mut Self>, ids: &QString, to: i32) {
        if self.sort_mode != SortMode::Custom {
            return;
        }
        let ids = csv_ids(ids);
        let order: Vec<String> = self.cards().iter().map(|g| g.metadata.id.clone()).collect();
        let (block, rest): (Vec<&String>, Vec<&String>) =
            order.iter().partition(|id| ids.contains(id));
        let Some(first) = order.iter().position(|id| ids.contains(id)) else {
            return;
        };
        let at = (to.max(0) as usize).min(rest.len());
        let mut target: Vec<&String> = rest;
        target.splice(at..at, block);
        let slots: Vec<usize> = if first < at {
            (0..order.len()).rev().collect()
        } else {
            (0..order.len()).collect()
        };
        for slot in slots {
            let current = self
                .library
                .game
                .iter()
                .position(|g| g.metadata.id == *target[slot]);
            if let Some(from) = current.filter(|&from| from != slot) {
                self.as_mut().move_row(from, slot);
            }
        }
        self.as_mut().renumber_custom_order();
    }

    fn move_row(mut self: Pin<&mut Self>, from: usize, to: usize) {
        let dest = if to > from { to + 1 } else { to };
        if !self.as_mut().begin_move_rows(
            &QModelIndex::default(),
            from as i32,
            from as i32,
            &QModelIndex::default(),
            dest as i32,
        ) {
            return;
        }
        let games = &mut self.as_mut().rust_mut().get_mut().library.game;
        let game = games.remove(from);
        games.insert(to, game);
        self.as_mut().end_move_rows();
    }

    fn renumber_custom_order(mut self: Pin<&mut Self>) {
        let rust = self.as_mut().rust_mut().get_mut();
        let cards = &mut rust.library.game[..rust.count as usize];
        for (i, g) in cards.iter_mut().enumerate() {
            if g.metadata.custom_pos != Some(i as u32) {
                g.metadata.custom_pos = Some(i as u32);
                rust.dirty_order.insert(g.metadata.id.clone());
            }
        }
    }

    fn commit_order(mut self: Pin<&mut Self>) {
        let rust = self.as_mut().rust_mut().get_mut();
        let dirty = std::mem::take(&mut rust.dirty_order);
        for game in rust.library.game.iter().filter(|g| dirty.contains(g.id())) {
            if let Err(e) = Library::save_game(game) {
                tracing::warn!("save custom order for {}: {}", game.id(), e);
            }
        }
    }

    // on failure, draft is preserved so the user can fix fields and retry (a bit useless most of the times but may it be a connection error)
    fn commit_new_game(mut self: Pin<&mut Self>) -> QString {
        let Some(mut draft) = self.as_mut().rust_mut().get_mut().draft.take() else {
            tracing::warn!("commit_new_game: no draft");
            return QString::default();
        };

        // exe is allowed empty for non-wine runners (steam, flatpak, etc)
        if draft.game.metadata.name.trim().is_empty() {
            tracing::warn!("commit_new_game: name is required");
            self.as_mut().rust_mut().get_mut().draft = Some(draft);
            return QString::default();
        }

        let game = &mut draft.game;
        game.metadata.name = game.metadata.name.trim().to_string();
        game.metadata.added = rfc3339_now();
        game.launch.prune_companion();

        let game_id = game.metadata.id.clone();
        let game_name = game.metadata.name.clone();

        if let Err(e) = Library::save_game(game) {
            tracing::error!("commit_new_game: failed to save: {}", e);
            self.as_mut().rust_mut().get_mut().draft = Some(draft);
            return QString::default();
        }

        self.as_mut().add_game(draft.game);

        let new_id = QString::from(&*game_id);
        let qt_thread = self.as_mut().qt_thread();
        let on_asset = media_changed_notifier(qt_thread, game_id.clone());
        std::thread::spawn(move || {
            let result = media::fetch_media_blocking_with(
                media::MediaSlot::Live,
                &game_id,
                &game_name,
                on_asset,
            );
            let fetched: Vec<&str> = [
                result.banner.as_ref().map(|_| "banner"),
                result.coverart.as_ref().map(|_| "coverart"),
                result.icon.as_ref().map(|_| "icon"),
            ]
            .into_iter()
            .flatten()
            .collect();
            if fetched.is_empty() {
                tracing::warn!("no media found for '{}'", game_name);
            } else {
                tracing::info!("fetched {} for '{}'", fetched.join(", "), game_name);
            }
        });

        new_id
    }

    fn notify_row(mut self: Pin<&mut Self>, row: usize) {
        if row >= self.cards().len() {
            return;
        }
        let idx = self
            .as_ref()
            .model_index(row as i32, 0, &QModelIndex::default());
        let roles = cxx_qt_lib::QList::<i32>::default();
        self.as_mut().data_changed(&idx, &idx, &roles);
    }

    fn notify_media_row(mut self: Pin<&mut Self>, game_id: &str) {
        let Some(row) = self.library.index_of(game_id) else {
            return;
        };
        self.as_mut().notify_row(row);
        self.as_mut().media_changed(&QString::from(game_id));
    }

    fn discard_draft(mut self: Pin<&mut Self>) {
        if let Some(draft) = self.as_mut().rust_mut().get_mut().draft.take() {
            let id = &draft.game.metadata.id;
            media::discard_pending(id);
            self.as_mut().notify_media_row(id);
        }
    }

    fn begin_edit_game(mut self: Pin<&mut Self>, index: i32) -> QMap<QMapPair_QString_QVariant> {
        let idx = index as usize;
        let cloned = self.library.game.get(idx).cloned();
        let m = match &cloned {
            Some(game) => {
                let id = game.metadata.id.clone();
                media::discard_pending(&id);
                self.as_mut().notify_media_row(&id);
                config_map(game)
            }
            None => QMap::<QMapPair_QString_QVariant>::default(),
        };
        self.as_mut().rust_mut().get_mut().draft = cloned.map(Draft::new);
        self.bump_draft_revision();
        m
    }

    fn commit_edit_game(mut self: Pin<&mut Self>, game_id: &QString) -> bool {
        let id = game_id.to_string();
        let Some(mut draft) = self.as_mut().rust_mut().get_mut().draft.take() else {
            tracing::warn!("commit_edit_game: no draft");
            return false;
        };
        let Some(idx) = self.library.index_of(&id) else {
            tracing::warn!("commit_edit_game: game id '{}' not found", id);
            self.as_mut().rust_mut().get_mut().draft = Some(draft);
            return false;
        };
        draft.rebase(&self.library.game[idx]);
        draft.game.launch.prune_companion();
        if let Err(e) = Library::save_game(&draft.game) {
            tracing::error!("commit_edit_game: failed to save: {}", e);
            self.as_mut().rust_mut().get_mut().draft = Some(draft);
            return false;
        }
        self.as_mut().rust_mut().get_mut().library.game[idx] = draft.game;
        media::commit_pending(&id);
        self.as_mut().notify_media_row(&id);
        self.as_mut().resort_reset();
        self.as_mut().refresh_version_labels();
        true
    }

    fn remove_game(mut self: Pin<&mut Self>, index: i32) {
        let Some(game) = self.game_at(index).cloned() else {
            return;
        };
        self.as_mut().hand_card_over(game.id());

        if let Err(e) = desktop::delete_game(&game) {
            tracing::error!("failed to remove game file: {}", e);
            process::notify_error(ErrorNotification {
                game_id: game.metadata.id,
                title: Phrase::RemoveFailed.into(),
                message: Phrase::LibraryFileDeleteFailed.with([e]),
                action: ErrorAction::None,
            });
            return;
        }

        if let Some(row) = self.library.index_of(game.id()) {
            self.as_mut().take_row(row);
        }
        self.refresh_version_labels();
    }

    fn take_row(mut self: Pin<&mut Self>, row: usize) -> Game {
        let visible = row < self.cards().len();
        if visible {
            self.as_mut()
                .begin_remove_rows(&QModelIndex::default(), row as i32, row as i32);
        }
        let game = self.as_mut().rust_mut().get_mut().library.game.remove(row);
        if visible {
            let count = card_count(&self.library.game);
            self.as_mut().set_count(count);
            self.as_mut().end_remove_rows();
        }
        game
    }

    fn remove_game_with_prefix(mut self: Pin<&mut Self>, index: i32) {
        let idx = index as usize;
        let prefix = match self.library.game.get(idx) {
            Some(game) if game.uses_wine_prefix() => Some(prefix_path_for(game)),
            _ => None,
        };
        if let Some(p) = prefix {
            prefixes::delete_prefix(&p);
        }
        self.as_mut().remove_game(index);
    }

    fn remove_games(mut self: Pin<&mut Self>, ids: &QString, with_prefix: bool) {
        for id in csv_ids(ids) {
            let index = self.index_of(&id);
            if with_prefix {
                self.as_mut().remove_game_with_prefix(index);
            } else {
                self.as_mut().remove_game(index);
            }
        }
    }

    fn prefixes_for(&self, ids: &QString) -> QString {
        let ids = csv_ids(ids);
        let mut paths: Vec<PathBuf> = Vec::new();
        for game in self
            .library
            .game
            .iter()
            .filter(|g| ids.contains(&g.metadata.id))
        {
            let path = prefix_path_for(game);
            if game.uses_wine_prefix() && path.is_dir() && !paths.contains(&path) {
                paths.push(path);
            }
        }
        let entries: Vec<serde_json::Value> = paths
            .iter()
            .map(|path| {
                let outside = self
                    .library
                    .game
                    .iter()
                    .filter(|g| !ids.contains(&g.metadata.id))
                    .filter(|g| g.uses_wine_prefix() && prefix_path_for(g) == *path)
                    .count();
                serde_json::json!({ "path": path.to_string_lossy(), "outside": outside })
            })
            .collect();
        QString::from(&serde_json::Value::from(entries).to_string())
    }

    fn index_of(&self, id: &str) -> i32 {
        self.library.index_of(id).map_or(-1, |i| i as i32)
    }

    fn installed_dlcs(&self, game_id: &QString) -> QString {
        let gid = game_id.to_string();
        let Some(game) = self.library.game(&gid) else {
            return QString::from("[]");
        };
        let json = match game.source.kind {
            SourceKind::Epic => {
                serde_json::to_string(&store::epic::installed_dlcs(&game.source.app_id))
            }
            SourceKind::Gog => {
                serde_json::to_string(&store::gog::installed_dlcs(&game.source.app_id))
            }
            _ => return QString::from("[]"),
        };
        QString::from(&json.unwrap_or_else(|_| "[]".to_string()))
    }

    fn uninstall_dlc(mut self: Pin<&mut Self>, game_id: &QString, dlc_id: &QString) -> bool {
        let gid = game_id.to_string();
        let did = dlc_id.to_string();
        let Some(game) = self.library.game(&gid) else {
            return false;
        };
        if game.source.kind != SourceKind::Epic {
            tracing::warn!("uninstall_dlc: only epic can remove a single dlc");
            return false;
        }
        let qt_thread = self.as_mut().qt_thread();
        std::thread::spawn(move || {
            if let Err(e) = store::epic::uninstall_dlc(&did) {
                tracing::error!("dlc {} uninstall failed: {:#}", did, e);
                notifications::error("DLC".to_string(), Phrase::DlcRemoveFailed.with([e]));
                return;
            }
            let _ = qt_thread.queue(move |obj: Pin<&mut qobject::GameModel>| {
                obj.update_game(&gid, |g| g.source.dlcs.retain(|d| d != &did));
            });
        });
        true
    }

    fn uninstall_store_game(&self, game_id: &QString) -> bool {
        let id = game_id.to_string();
        let Some(game) = self.library.game(&id).cloned() else {
            tracing::error!("game '{}' not found", id);
            return false;
        };

        std::thread::spawn(move || {
            let name = &game.metadata.name;
            notifications::info(name.clone(), Phrase::Uninstalling);
            match store::uninstall(&game) {
                Ok(()) => notifications::success(name.clone(), Phrase::Uninstalled),
                Err(e) => process::notify_error(ErrorNotification {
                    game_id: game.metadata.id.clone(),
                    title: Phrase::UninstallFailed.into(),
                    message: format!("{e:#}").into(),
                    action: ErrorAction::for_error(&e, ErrorAction::None),
                }),
            }
        });
        true
    }

    fn missing_component(&self, index: i32) -> QString {
        let name = self
            .library
            .game
            .get(index as usize)
            .and_then(missing_component)
            .unwrap_or_default();
        QString::from(&name)
    }

    fn needs_prefix_prep(&self, index: i32) -> bool {
        self.library
            .game
            .get(index as usize)
            .map(prefixes::prefix_needs_bootstrap)
            .unwrap_or(false)
    }

    fn prepare_prefix(self: Pin<&mut Self>, index: i32) {
        if let Some(game) = self.library.game.get(index as usize).cloned() {
            self.bootstrap_in_background(game);
        }
    }

    fn bootstrap_in_background(mut self: Pin<&mut Self>, game: Game) {
        if self.preparing {
            return;
        }
        self.as_mut().set_preparing(true);
        let qt = self.as_mut().qt_thread();
        std::thread::spawn(move || {
            let line_qt = qt.clone();
            let res = prefixes::bootstrap_prefix(&game, |line| {
                let l = line.to_string();
                let _ = line_qt.queue(move |mut obj: Pin<&mut qobject::GameModel>| {
                    obj.as_mut().prepare_output(&QString::from(&l));
                });
            });
            let (ok, err) = match res {
                Ok(_) => (true, String::new()),
                Err(e) => (false, e.to_string()),
            };
            let _ = qt.queue(move |mut obj: Pin<&mut qobject::GameModel>| {
                obj.as_mut().set_preparing(false);
                obj.as_mut().prepare_finished(ok, &QString::from(&err));
            });
        });
    }

    fn refresh(mut self: Pin<&mut Self>, selected_index: i32) -> QString {
        let selected_id = if selected_index >= 0 {
            self.library
                .game
                .get(selected_index as usize)
                .map(|g| g.metadata.id.clone())
                .unwrap_or_default()
        } else {
            String::new()
        };

        match Library::load() {
            Ok(mut new_lib) => {
                report_load_errors(&new_lib.load_errors, &self.library.load_errors);
                sort_games(self.sort_mode, &mut new_lib.game);
                if new_lib.game == self.library.game {
                    self.as_mut().rust_mut().get_mut().library.load_errors = new_lib.load_errors;
                    return QString::from(&*selected_id);
                }
                let new_count = card_count(&new_lib.game);
                self.as_mut().begin_reset_model();
                self.as_mut().rust_mut().get_mut().library = new_lib;
                self.as_mut().set_count(new_count);
                self.as_mut().end_reset_model();
                self.as_mut().refresh_version_labels();
                self.as_mut().rebase_draft();
                QString::from(&*selected_id)
            }
            Err(e) => {
                tracing::error!("failed to reload library: {}", e);
                QString::from(&*selected_id)
            }
        }
    }

    fn game_summaries_json(&self) -> QString {
        let games: Vec<_> = self
            .library
            .game
            .iter()
            .map(|g| {
                serde_json::json!({
                    "id": g.metadata.id,
                    "name": g.metadata.name,
                    "coverart": media::resolve_image(&g.metadata.id, &g.metadata.coverart, &MediaType::Coverart),
                })
            })
            .collect();
        QString::from(&serde_json::Value::from(games).to_string())
    }

    fn get_game(&self, index: i32) -> QMap<QMapPair_QString_QVariant> {
        let idx = index as usize;
        let Some(game) = self.library.game.get(idx) else {
            return QMap::<QMapPair_QString_QVariant>::default();
        };

        let mut map = QMap::<QMapPair_QString_QVariant>::default();
        map.insert(
            QString::from("name"),
            QVariant::from(&QString::from(&*game.metadata.name)),
        );
        map.insert(
            QString::from("playtime"),
            QVariant::from(&game.metadata.playtime),
        );
        map.insert(
            QString::from("lastPlayed"),
            QVariant::from(&QString::from(&*game.metadata.last_played)),
        );
        map.insert(
            QString::from("runner"),
            QVariant::from(&QString::from(&*runner_display(game))),
        );
        map.insert(
            QString::from("runnerType"),
            QVariant::from(&QString::from(game.runner.runner_type.as_str())),
        );
        map.insert(
            QString::from("exe"),
            QVariant::from(&path_qstring(&game.metadata.exe)),
        );
        map.insert(
            QString::from("color"),
            QVariant::from(&QString::from(&*game.metadata.color)),
        );
        map.insert(
            QString::from("gameId"),
            QVariant::from(&QString::from(&*game.metadata.id)),
        );
        map.insert(
            QString::from("favourite"),
            QVariant::from(&game.metadata.favourite),
        );
        let prefix_path = effective_prefix(game).unwrap_or_default();
        map.insert(
            QString::from("prefixPath"),
            QVariant::from(&path_qstring(&prefix_path)),
        );
        map.insert(
            QString::from("hidden"),
            QVariant::from(&game.metadata.hidden),
        );
        let cats_json =
            serde_json::to_string(&game.metadata.categories).unwrap_or_else(|_| "[]".to_string());
        map.insert(
            QString::from("categories"),
            QVariant::from(&QString::from(&cats_json)),
        );

        let banner_path =
            media::resolve_image(&game.metadata.id, &game.metadata.banner, &MediaType::Banner);
        let coverart_path = media::resolve_image(
            &game.metadata.id,
            &game.metadata.coverart,
            &MediaType::Coverart,
        );
        let icon_path =
            media::resolve_image(&game.metadata.id, &game.metadata.icon, &MediaType::Icon);

        map.insert(
            QString::from("banner"),
            QVariant::from(&QString::from(&*banner_path)),
        );
        map.insert(
            QString::from("coverart"),
            QVariant::from(&QString::from(&*coverart_path)),
        );
        map.insert(
            QString::from("icon"),
            QVariant::from(&QString::from(&*icon_path)),
        );

        // sourceKind and sourceAppId are needed by the context menu to branch behavior
        // (e.g., epic uninstall only shows for epic games)
        map.insert(
            QString::from("sourceKind"),
            QVariant::from(&QString::from(game.source.kind.as_str())),
        );
        map.insert(
            QString::from("sourceAppId"),
            QVariant::from(&QString::from(&*game.source.app_id)),
        );

        map
    }

    fn cache_dir(&self) -> QString {
        path_qstring(&mitsuki_core::cache_dir().join("images"))
    }

    fn library_dir(&self) -> QString {
        path_qstring(&mitsuki_core::library_dir())
    }

    fn is_running(&self, index: i32) -> bool {
        let idx = index as usize;
        let Some(game) = self.library.game.get(idx) else {
            return false;
        };
        process::is_game_running(&game.metadata.id)
    }

    fn is_any_running(&self) -> bool {
        process::is_any_game_running()
    }

    fn is_launching(&self, index: i32) -> bool {
        let idx = index as usize;
        let Some(game) = self.library.game.get(idx) else {
            return false;
        };
        process::is_launching(&game.metadata.id)
    }

    fn logs_dir(&self) -> QString {
        path_qstring(&mitsuki_core::logs_dir())
    }

    fn get_game_config(&self, index: i32) -> QMap<QMapPair_QString_QVariant> {
        let idx = index as usize;
        let Some(game) = self.library.game.get(idx) else {
            return QMap::<QMapPair_QString_QVariant>::default();
        };
        config_map(game)
    }

    fn update_game_field(
        mut self: Pin<&mut Self>,
        index: i32,
        key: &QString,
        value: &QString,
    ) -> bool {
        let idx = index as usize;
        let k = key.to_string();
        let v = value.to_string();
        let Some(game) = self.as_mut().rust_mut().get_mut().library.game.get_mut(idx) else {
            return false;
        };
        if !apply_field_to_game(game, &k, &v) {
            return false;
        }
        self.as_mut().notify_row(idx);
        true
    }

    fn save_game(self: Pin<&mut Self>, game_id: &QString) -> bool {
        let id = game_id.to_string();

        let game = match self.library.game(&id) {
            Some(g) => g.clone(),
            None => {
                tracing::warn!("save_game: game with id '{}' not found", id);
                return false;
            }
        };

        tracing::debug!(
            "saving game '{}' id '{}'",
            game.metadata.name,
            game.metadata.id
        );

        if let Err(e) = Library::save_game(&game) {
            tracing::error!("failed to save game config: {}", e);
            return false;
        }
        true
    }

    fn refetch_media(mut self: Pin<&mut Self>, game_id: &QString) {
        let id = game_id.to_string();
        let Some(game) = self.library.game(&id) else {
            tracing::warn!("refetch_media: game id '{}' not found", id);
            return;
        };
        let name = game.metadata.name.clone();
        let gacha_target = if game.source.kind == SourceKind::Gacha {
            TargetBuf::for_game(game).ok()
        } else {
            None
        };
        let steam_appid =
            (game.source.kind == SourceKind::Steam).then(|| game.source.app_id.clone());

        let qt_thread = self.as_mut().qt_thread();
        let on_asset = media_changed_notifier(qt_thread, id.clone());
        let slot = media::MediaSlot::Pending;
        std::thread::spawn(move || match (gacha_target, steam_appid) {
            (Some(owned), _) => art::fetch_into_library_cache(slot, owned.target(), &id, on_asset),
            (_, Some(appid)) => {
                let _ = media::fetch_steam_media_blocking_with(slot, &appid, on_asset);
            }
            _ => {
                let _ = media::fetch_media_blocking_with(slot, &id, &name, on_asset);
            }
        });
    }

    fn search_media_candidates(
        mut self: Pin<&mut Self>,
        game_id: &QString,
        kind: &QString,
        sgdb_game_id: i64,
    ) {
        let id = game_id.to_string();
        let kind = kind.to_string();
        let Some(media_type) = MediaType::from_suffix(&kind) else {
            tracing::warn!("search_media_candidates: unknown kind '{}'", kind);
            return;
        };
        let Some(game) = self.library.game(&id) else {
            tracing::warn!("search_media_candidates: game id '{}' not found", id);
            return;
        };
        let name = game.metadata.name.clone();

        let qt_thread = self.as_mut().qt_thread();
        std::thread::spawn(move || {
            let payload = media_candidates(&name, &media_type, sgdb_game_id);
            let _ = qt_thread.queue(move |mut obj: Pin<&mut qobject::GameModel>| {
                obj.as_mut().media_candidates_ready(
                    &QString::from(&id),
                    &QString::from(&kind),
                    &QString::from(&payload),
                );
            });
        });
    }

    fn pick_media_candidate(
        mut self: Pin<&mut Self>,
        game_id: &QString,
        kind: &QString,
        url: &QString,
    ) {
        let id = game_id.to_string();
        let kind = kind.to_string();
        let Some(media_type) = MediaType::from_suffix(&kind) else {
            tracing::warn!("pick_media_candidate: unknown kind '{}'", kind);
            return;
        };
        if self.library.game(&id).is_none() {
            tracing::warn!("pick_media_candidate: game id '{}' not found", id);
            return;
        }
        let url = url.to_string();

        let qt_thread = self.as_mut().qt_thread();
        let mut on_asset = media_changed_notifier(qt_thread.clone(), id.clone());
        std::thread::spawn(move || {
            match media::download_into(media::MediaSlot::Pending, &id, &media_type, &url) {
                Ok(_) => on_asset(&media_type),
                Err(e) => {
                    tracing::error!("pick_media_candidate: {e:#}");
                    let _ = qt_thread.queue(move |obj: Pin<&mut qobject::GameModel>| {
                        obj.media_pick_failed(&QString::from(&id), &QString::from(&e.to_string()));
                    });
                }
            }
        });
    }

    fn remove_media(self: Pin<&mut Self>, game_id: &QString, kind: &QString) {
        let kind = kind.to_string();
        let Some(media_type) = MediaType::from_suffix(&kind) else {
            tracing::warn!("remove_media: unknown kind '{}'", kind);
            return;
        };
        let id = game_id.to_string();
        if ok_bool("remove_media", media::queue_removal(&id, &media_type)) {
            self.notify_media_row(&id);
        }
    }

    fn resolve_media(
        &self,
        game_id: &QString,
        manual_override: &QString,
        kind: &QString,
    ) -> QString {
        let Some(media_type) = MediaType::from_suffix(&kind.to_string()) else {
            return QString::default();
        };
        QString::from(&*media::resolve_image(
            &game_id.to_string(),
            &manual_override.to_string(),
            &media_type,
        ))
    }

    fn apply_defaults_to_existing_games(
        mut self: Pin<&mut Self>,
        keys_csv: &QString,
        game_ids_csv: &QString,
        replace_maps: bool,
    ) -> i32 {
        use mitsuki_core::defaults::CopyMode;

        fn split_csv(csv: &str) -> Vec<&str> {
            csv.split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect()
        }

        let keys_csv = keys_csv.to_string();
        let game_ids_csv = game_ids_csv.to_string();
        let keys = split_csv(&keys_csv);
        let game_ids = split_csv(&game_ids_csv);
        if keys.is_empty() || game_ids.is_empty() {
            return 0;
        }

        let defaults = Defaults::load();
        let mode = if replace_maps {
            CopyMode::Replace
        } else {
            CopyMode::Merge
        };
        let mut written = 0i32;

        self.as_mut().begin_reset_model();
        let library = &mut self.as_mut().rust_mut().get_mut().library;
        for game in library
            .game
            .iter_mut()
            .filter(|g| game_ids.contains(&g.metadata.id.as_str()))
        {
            defaults.apply_to(game, keys.iter().copied(), mode);
            match Library::save_game(game) {
                Ok(_) => written += 1,
                Err(e) => {
                    tracing::error!("apply_defaults save failed for {}: {}", game.metadata.id, e)
                }
            }
        }
        self.as_mut().end_reset_model();
        written
    }

    fn list_runners(&self) -> QString {
        let runners = runners::list_runner_options();
        match serde_json::to_string(&runners) {
            Ok(json) => QString::from(&json),
            Err(_) => QString::from("[]"),
        }
    }

    fn runner_is_proton(&self, version: &QString) -> bool {
        matches!(
            WineVariant::from_version(&version.to_string()),
            WineVariant::Proton
        )
    }

    fn proton_patch_state(&self, version: &QString) -> QString {
        use mitsuki_core::runners::proton_monkey_patch::{PatchState, status};
        let state = runners::runner_dir(&version.to_string())
            .map(|dir| status(&dir))
            .unwrap_or(PatchState::NotProton);
        unit_variant_name(&state)
    }

    fn dll_versions_for_kind(&self, kind: &QString) -> QString {
        let versions = dll_packs::installed_versions_for_kind(&kind.to_string());
        match serde_json::to_string(&versions) {
            Ok(json) => QString::from(&json),
            Err(_) => QString::from("[]"),
        }
    }

    fn prefix_layer(&self, prefix: &QString, kind: &QString) -> QString {
        use mitsuki_core::dll_packs::{DllKind, PrefixLayer, prefix_layer};
        let state = DllKind::from_pack_kind(&kind.to_string())
            .map_or(PrefixLayer::Present, |kind| {
                prefix_layer(std::path::Path::new(&prefix.to_string()), kind)
            });
        unit_variant_name(&state)
    }

    fn list_gpus(&self) -> QString {
        let gpus = runners::list_gpus();
        match serde_json::to_string(&gpus) {
            Ok(json) => QString::from(&json),
            Err(_) => QString::from("[[\"Default\",\"\"]]"),
        }
    }

    fn system_info(&self) -> QString {
        QString::from(&app_log::system_report())
    }

    fn app_version(&self) -> QString {
        QString::from(env!("CARGO_PKG_VERSION"))
    }

    fn session_log_path(&self) -> QString {
        app_log::session_path()
            .map(path_qstring)
            .unwrap_or_default()
    }

    fn logs_size(&self) -> u64 {
        fs_util::dir_size(&mitsuki_core::logs_dir())
    }

    fn clear_closed_logs(&self) -> u64 {
        log_files::clear_closed()
    }

    fn cpu_core_count(&self) -> i32 {
        std::thread::available_parallelism()
            .map(|n| n.get() as i32)
            .unwrap_or(0)
    }

    fn index_of_id(&self, game_id: &QString) -> i32 {
        self.index_of(&game_id.to_string())
    }

    fn duplicate_game(mut self: Pin<&mut Self>, index: i32) -> bool {
        let idx = index as usize;
        if idx >= self.library.game.len() {
            tracing::warn!("duplicate_game: invalid index {}", index);
            return false;
        }

        let game = self.library.game[idx].clone();

        match desktop::duplicate_game(&game) {
            Ok(new_game) => {
                let new_name = new_game.metadata.name.clone();
                let new_id = new_game.metadata.id.clone();
                self.as_mut().add_game(new_game);

                tracing::info!(
                    "duplicated game '{}' -> '{}' (id: {})",
                    game.metadata.name,
                    new_name,
                    new_id
                );
                true
            }
            Err(e) => {
                tracing::error!("duplicate_game failed: {}", e);
                false
            }
        }
    }

    fn is_flatpak(&self) -> bool {
        packaging::in_flatpak()
    }

    // glibc malloc_trim: paired with the store-panel Loader unload after hide,
    // makes idle rss drop visibly. gate on target_env=gnu, not available on musl/bsd/macos.
    fn trim_heap(&self) {
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        unsafe {
            libc::malloc_trim(0);
        }
    }

    fn disk_free_space(&self, path: &QString) -> QString {
        let bytes = fs_util::disk_free_space(Path::new(&expand_path(path)));
        QString::from(&bytes.to_string())
    }

    fn disk_total_space(&self, path: &QString) -> QString {
        let bytes = fs_util::disk_total_space(Path::new(&expand_path(path)));
        QString::from(&bytes.to_string())
    }

    fn is_tmpfs(&self, path: &QString) -> bool {
        fs_util::is_tmpfs(Path::new(&expand_path(path)))
    }
}
