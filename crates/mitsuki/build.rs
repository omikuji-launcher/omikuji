use cxx_qt_build::{CxxQtBuilder, QmlFile, QmlModule};
use fs_err as fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

#[path = "src/qml_tree.rs"]
mod qml_tree;

const QML_ROOT: &str = "qml";
const SOURCE_CATALOG: &str = "mitsuki_en.ts";
const MIN_TRANSLATED_PERCENT: usize = 70;

fn walk_files(dir: &str, exts: &[&str]) -> Vec<PathBuf> {
    qml_tree::walk_files(Path::new(dir), exts).unwrap_or_else(|e| panic!("walk {dir}: {e}"))
}

fn path_string(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn collect_icons() -> (Vec<String>, Vec<String>) {
    let files = walk_files("qml/icons", &["svg", "png"]);
    let names = files
        .iter()
        .filter(|p| p.extension().is_some_and(|ext| ext == "svg"))
        .filter_map(|p| p.file_stem()?.to_str())
        .filter(|stem| *stem != "app" && !stem.ends_with("_fill"))
        .map(str::to_owned)
        .collect();
    (files.iter().map(|p| path_string(p)).collect(), names)
}

fn compile_translations() -> Vec<String> {
    let dir = Path::new("i18n");
    let _ = fs::create_dir_all(dir);
    let Ok(entries) = fs::read_dir(dir) else {
        return vec![];
    };

    let sources: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("ts"))
        .filter(|p| p.ends_with(SOURCE_CATALOG) || is_mostly_translated(p))
        .collect();

    let lrelease = find_qt_tool(&["lrelease6", "lrelease-qt6", "lrelease"]);
    if lrelease.is_none() && !sources.is_empty() {
        println!(
            "cargo:warning=lrelease not found, building without translations (install qt6-tools)"
        );
    }

    let mut paths: Vec<String> = vec![];
    for ts in sources {
        let qm = ts.with_extension("qm");
        if let Some(lrelease) = &lrelease
            && needs_recompile(&qm, [ts.as_path()])
        {
            let status = Command::new(lrelease)
                .arg("-silent")
                .arg(&ts)
                .arg("-qm")
                .arg(&qm)
                .status()
                .expect("invoke lrelease");
            if !status.success() {
                panic!("lrelease failed for {}", ts.display());
            }
        }
        if qm.exists() {
            let filename = qm.file_name().unwrap().to_string_lossy().into_owned();
            paths.push(format!("i18n/{filename}"));
        }
    }
    paths.sort();
    paths
}

fn is_mostly_translated(ts: &Path) -> bool {
    let catalog = fs::read_to_string(ts).expect("read translation catalog");
    let count = |needle: &str| catalog.matches(needle).count();
    let total = count("<translation") - count(r#"type="vanished""#) - count(r#"type="obsolete""#);
    let translated = total - count(r#"type="unfinished""#);
    let percent = translated * 100 / total.max(1);
    if percent < MIN_TRANSLATED_PERCENT {
        println!(
            "cargo:warning=skipping {}, only {percent}% translated",
            ts.display()
        );
    }
    percent >= MIN_TRANSLATED_PERCENT
}

fn find_qt_tool(names: &[&str]) -> Option<PathBuf> {
    for name in names {
        if let Ok(out) = Command::new("which").arg(name).output()
            && out.status.success()
        {
            let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !path.is_empty() {
                return Some(PathBuf::from(path));
            }
        }
        for dir in [
            "/usr/lib/qt6/bin",
            "/usr/lib64/qt6/bin",
            "/usr/lib/x86_64-linux-gnu/qt6/bin",
            "/usr/libexec/qt6",
        ] {
            let p = Path::new(dir).join(name);
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

fn find_qsb() -> PathBuf {
    find_qt_tool(&["qsb"]).expect("qsb not found; install qt6-shadertools")
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

fn compile_shaders() -> Vec<String> {
    let mut qsb: Option<PathBuf> = None;
    let includes = walk_files(QML_ROOT, &["glsl"]);
    walk_files(QML_ROOT, &["frag", "vert"])
        .into_iter()
        .map(|src| {
            let dest = PathBuf::from(format!("{}.qsb", src.display()));
            if needs_recompile(
                &dest,
                [src.as_path()]
                    .into_iter()
                    .chain(includes.iter().map(PathBuf::as_path)),
            ) {
                let qsb = qsb.get_or_insert_with(find_qsb);
                let status = Command::new(&*qsb)
                    .arg("--qt6")
                    .arg("-o")
                    .arg(&dest)
                    .arg(&src)
                    .status()
                    .expect("invoke qsb");
                if !status.success() {
                    panic!("qsb failed for {}", src.display());
                }
            }
            path_string(&dest)
        })
        .collect()
}

fn needs_recompile<'a>(artifact: &Path, inputs: impl IntoIterator<Item = &'a Path>) -> bool {
    let Some(built) = modified(artifact) else {
        return true;
    };
    inputs
        .into_iter()
        .any(|input| modified(input).is_none_or(|edited| edited > built))
}

fn write_icon_names(names: &[String]) {
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR");
    let out_path = Path::new(&out_dir).join("icon_names.rs");
    let mut content = String::from("pub const ICON_NAMES: &[&str] = &[\n");
    for n in names {
        content.push_str(&format!("    \"{n}\",\n"));
    }
    content.push_str("];\n");
    fs::write(&out_path, content).expect("write icon_names.rs");
}

fn qmake_query(var: &str) -> Option<String> {
    ["qmake6", "qmake"].into_iter().find_map(|tool| {
        let out = Command::new(tool).arg("-query").arg(var).output().ok()?;
        let v = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (out.status.success() && !v.is_empty()).then_some(v)
    })
}

fn qt_version() -> String {
    qmake_query("QT_VERSION").unwrap_or_else(|| "unknown".to_string())
}

fn qt_private_include_dirs() -> Vec<String> {
    match (qmake_query("QT_INSTALL_HEADERS"), qmake_query("QT_VERSION")) {
        (Some(headers), Some(version)) => vec![
            format!("{headers}/QtGui/{version}"),
            format!("{headers}/QtGui/{version}/QtGui"),
        ],
        _ => Vec::new(),
    }
}

fn write_clangd_flags(private_includes: &[String]) {
    let Some(headers) = qmake_query("QT_INSTALL_HEADERS") else {
        return;
    };
    let modules = ["Core", "Gui", "Qml", "Quick", "Widgets", "DBus"];
    let mut flags = vec!["-xc++".into(), "-std=c++17".into(), format!("-I{headers}")];
    flags.extend(modules.map(|module| format!("-I{headers}/Qt{module}")));
    flags.extend(private_includes.iter().map(|dir| format!("-I{dir}")));

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let target_dir = out_dir
        .ancestors()
        .find(|dir| dir.ends_with("build"))
        .and_then(|build| build.ancestors().nth(2))
        .expect("target dir");
    fs::write(target_dir.join("compile_flags.txt"), flags.join("\n"))
        .expect("write compile_flags.txt");
}

fn main() {
    let (icon_paths, icon_names) = collect_icons();
    write_icon_names(&icon_names);
    println!("cargo:rerun-if-changed={QML_ROOT}");

    println!("cargo:rustc-env=MITSUKI_QT_VERSION={}", qt_version());

    let shader_paths = compile_shaders();

    let translation_paths = compile_translations();
    println!("cargo:rerun-if-changed=i18n");

    let mut qrc_paths = icon_paths;
    qrc_paths.extend(shader_paths);
    qrc_paths.extend(translation_paths);
    qrc_paths.extend(walk_files(QML_ROOT, &["js"]).iter().map(|p| path_string(p)));

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let app_settings_bridge = kushi::ObjectBridge::new("AppSettingsBridge")
        .external_data("AppSettings", "AppSettings::load()")
        .threading()
        .prop_at("card_zoom", kushi::Kind::F64, "library.card_zoom")
        .prop_at("card_spacing", kushi::Kind::I32, "library.card_spacing")
        .prop_at("card_elevation", kushi::Kind::Bool, "library.card_elevation")
        .prop_at("unload_store_pages", kushi::Kind::Bool, "library.unload_store_pages")
        .prop_at("show_gachas", kushi::Kind::Bool, "tabs.show_gachas")
        .prop_at("show_epic", kushi::Kind::Bool, "tabs.show_epic")
        .prop_at("show_gog", kushi::Kind::Bool, "tabs.show_gog")
        .prop_at("show_nile", kushi::Kind::Bool, "tabs.show_nile")
        .prop_at("show_steam", kushi::Kind::Bool, "tabs.show_steam")
        .prop_at("nav_width", kushi::Kind::I32, "nav.width")
        .prop_at("nav_collapsed", kushi::Kind::Bool, "nav.collapsed")
        .prop_at("minimize_on_launch", kushi::Kind::Bool, "behavior.minimize_on_launch")
        .prop_at("save_game_logs", kushi::Kind::Bool, "behavior.save_game_logs")
        .prop_at("logs_kept", kushi::Kind::I32, "behavior.logs_kept")
        .prop_at("snapshots_kept", kushi::Kind::I32, "behavior.snapshots_kept")
        .prop_at("sync_playtime", kushi::Kind::Bool, "behavior.sync_playtime")
        .prop_at("double_click_launches", kushi::Kind::Bool, "behavior.double_click_launches")
        .prop_at("auto_check_epic_updates_on_launch", kushi::Kind::Bool, "behavior.auto_check_epic_updates_on_launch")
        .prop_at("auto_check_gog_updates_on_launch", kushi::Kind::Bool, "behavior.auto_check_gog_updates_on_launch")
        .prop_at("auto_check_updates_on_boot", kushi::Kind::Bool, "behavior.auto_check_updates_on_boot")
        .prop_at("auto_queue_predownloads_on_boot", kushi::Kind::Bool, "behavior.auto_queue_predownloads_on_boot")
        .prop_at("show_tray_icon", kushi::Kind::Bool, "behavior.show_tray_icon")
        .prop_at("remember_category", kushi::Kind::Bool, "behavior.remember_category")
        .prop_at("discord_show_launcher", kushi::Kind::Bool, "behavior.discord_show_launcher")
        .prop_at("notify_on_download_complete", kushi::Kind::Bool, "behavior.notify_on_download_complete")
        .prop_at("ignore_steam_runners", kushi::Kind::Bool, "behavior.ignore_steam_runners")
        .prop_at("desktop_shortcut_on_add", kushi::Kind::Bool, "behavior.desktop_shortcut_on_add")
        .prop_at("menu_shortcut_on_add", kushi::Kind::Bool, "behavior.menu_shortcut_on_add")
        .prop_at("steam_shortcut_on_add", kushi::Kind::Bool, "behavior.steam_shortcut_on_add")
        .prop_at("bandwidth_mb_per_sec", kushi::Kind::F64, "download.bandwidth_mb_per_sec")
        .prop_at("epic_workers", kushi::Kind::I32, "download.epic.workers")
        .prop_at("epic_shared_memory_mb", kushi::Kind::I32, "download.epic.shared_memory_mb")
        .prop_at("gog_workers", kushi::Kind::I32, "download.gog.workers")
        .prop_at("gacha_connections", kushi::Kind::I32, "download.gacha.max_connections")
        .prop_at("gacha_patch_threads", kushi::Kind::I32, "download.gacha.patch_threads")
        .prop_at("shell", kushi::Kind::QString, "display.shell")
        .prop_custom_apply("ui_scale", kushi::Kind::F64, "display.scale")
        .prop_at("muted_icons", kushi::Kind::Bool, "display.muted_icons")
        .prop_at("dimmed_text_opacity", kushi::Kind::F64, "display.dimmed_text_opacity")
        .prop_at("filled_icons", kushi::Kind::Bool, "display.filled_icons")
        .prop_at("reduced_motion", kushi::Kind::Bool, "display.reduced_motion")
        .prop_at("progress_style", kushi::Kind::QString, "display.progress_style")
        .prop_at("show_hidden", kushi::Kind::Bool, "display.show_hidden")
        .prop_at("dim_hidden", kushi::Kind::Bool, "display.dim_hidden")
        .prop_at("show_steam_prefixes", kushi::Kind::Bool, "display.show_steam_prefixes")
        .prop_at("highlight_logs", kushi::Kind::Bool, "display.highlight_logs")
        .prop_at("muted_logs", kushi::Kind::Bool, "display.muted_logs")
        .prop_at("inline_literals", kushi::Kind::Bool, "display.inline_literals")
        .prop_custom_apply("card_flow", kushi::Kind::QString, "display.card_flow")
        .prop_custom_apply("card_sort", kushi::Kind::QString, "display.card_sort")
        .prop_at("card_style", kushi::Kind::QString, "display.card_style")
        .prop_at("card_play_button", kushi::Kind::Bool, "display.card_play_button")
        .prop_at("floating_bar_style", kushi::Kind::QString, "display.floating_bar_style")
        .prop_at("floating_bar_height", kushi::Kind::I32, "display.floating_bar_height")
        .prop_at("floating_bar_opaque", kushi::Kind::Bool, "display.floating_bar_opaque")
        .prop_custom_apply("showcase_zoom", kushi::Kind::F64, "showcase.zoom")
        .prop_at("showcase_layout", kushi::Kind::QString, "showcase.layout")
        .prop_at("showcase_alignment", kushi::Kind::QString, "showcase.alignment")
        .prop_at("showcase_news", kushi::Kind::Bool, "showcase.news")
        .prop_at("showcase_news_zoom", kushi::Kind::F64, "showcase.news_zoom")
        .prop_at("showcase_frosted_panels", kushi::Kind::Bool, "showcase.frosted_panels")
        .prop_at("showcase_frost_strength", kushi::Kind::F64, "showcase.frost_strength")
        .prop_at("showcase_frost_quality", kushi::Kind::QString, "showcase.frost_quality")
        .prop_at("showcase_add_on_top", kushi::Kind::Bool, "showcase.add_on_top")
        .prop_at("showcase_window_buttons", kushi::Kind::Bool, "showcase.window_buttons")
        .prop_at("console_background", kushi::Kind::QString, "console_mode.background")
        .prop_at("console_shader_backgrounds", kushi::Kind::Bool, "console_mode.shader_backgrounds")
        .prop_custom_apply("console_zoom", kushi::Kind::F64, "console_mode.zoom")
        .prop_custom_apply("follow_system_colors", kushi::Kind::Bool, "theme.follow_system_colors")
        .prop_custom_apply("follow_system_font", kushi::Kind::Bool, "theme.follow_system_font")
        .prop_custom_apply("font_family", kushi::Kind::QString, "theme.font_family")
        .prop_at(
            "font_family_mono",
            kushi::Kind::QString,
            "theme.font_family_mono",
        )
        .prop_at(
            "font_family_logs",
            kushi::Kind::QString,
            "theme.font_family_logs",
        )
        .prop_at("language", kushi::Kind::QString, "language")
        .prop_at("welcome_seen", kushi::Kind::Bool, "state.welcome_seen")
        .prop_at("last_category", kushi::Kind::QString, "state.last_category")
        .qsignal("theme_changed")
        .json_accessor("categories", "Vec<CategoryEntry>", "categories", "categories_changed")
        .json_accessor("env_sets", "Vec<KvSet>", "env_sets", "env_sets_changed")
        .json_accessor("dll_sets", "Vec<KvSet>", "dll_sets", "dll_sets_changed")
        .json_accessor("log_rules", "Vec<LogRule>", "display.log_rules", "log_rules_changed")
        .json_accessor("dialog_sizes", "BTreeMap<String, [f64; 2]>", "dialog_sizes", "dialog_sizes_changed")
        .json_accessor("font_sizes", "BTreeMap<String, u32>", "theme.fonts", "font_sizes_changed")
        .json_accessor("radius_overrides", "BTreeMap<String, u32>", "theme.radii", "radius_overrides_changed")
        .json_accessor("template_vars", "BTreeMap<String, String>", "template_vars", "template_vars_changed")
        .json_accessor("tours_done", "Vec<String>", "state.tours_done", "tours_done_changed")
        .raw_field_persisted("color_overrides", "BTreeMap<String, String>", "s.theme.colors.clone()", "s.theme.colors = self.color_overrides.clone();")
        .raw_field("watchers", "Vec<FileWatcher>", "Vec::new()")
        .raw_field("suppress_reload_until", "Option<Instant>", "None")
        .custom_invokable("initWatcher", "fn init_watcher(self: Pin<&mut AppSettingsBridge>);")
        .custom_invokable("consoleLocked", "fn console_locked(self: &AppSettingsBridge) -> bool;")
        .custom_invokable("availableIconsJson", "fn available_icons_json(self: &AppSettingsBridge) -> QString;")
        .custom_invokable("colorOverride", "fn color_override(self: &AppSettingsBridge, token: &QString) -> QString;")
        .custom_invokable("setColorOverride", "fn set_color_override(self: Pin<&mut AppSettingsBridge>, token: &QString, hex: &QString);")
        .custom_invokable("overridesJson", "fn overrides_json(self: &AppSettingsBridge) -> QString;")
        .custom_invokable("shareColors", "fn share_colors(self: &AppSettingsBridge, colors: &QString);")
        .custom_invokable("availableFontsJson", "fn available_fonts_json(self: &AppSettingsBridge) -> QString;")
        .custom_invokable("availableLanguagesJson", "fn available_languages_json(self: &AppSettingsBridge) -> QString;")
        .custom_invokable("apiKey", "fn api_key(self: &AppSettingsBridge, kind: &QString) -> QString;")
        .custom_invokable("setApiKey", "fn set_api_key(self: &AppSettingsBridge, kind: &QString, value: &QString);")
        .reload_hook("reload_extras")
        .write_into(&out_dir);

    let download_model_bridge = kushi::ListModelBridge::new("DownloadModel")
        .file_stem("download_model_bridge")
        .item_type("DownloadEntry")
        .items_name("entries")
        .custom_default()
        .qproperty("count", kushi::Kind::I32)
        .qproperty("active_count", kushi::Kind::I32)
        .qproperty("completed_count", kushi::Kind::I32)
        .qproperty("running_count", kushi::Kind::I32)
        .qproperty("queued_count", kushi::Kind::I32)
        .qproperty("failed_count", kushi::Kind::I32)
        .qproperty("hero_id", kushi::Kind::QString)
        .role("id", kushi::Kind::QString, "id")
        .role("source", kushi::Kind::QString, "source")
        .role("app_id", kushi::Kind::QString, "app_id")
        .role("game_id", kushi::Kind::QString, "game_id")
        .role("display_name", kushi::Kind::QString, "display_name")
        .role_fn("banner", "role_banner")
        .role_fn("status", "role_status")
        .role("progress", kushi::Kind::F64, "progress")
        .role_fn("speed", "role_speed")
        .role_fn("bytes_downloaded", "role_bytes_downloaded")
        .role_fn("bytes_total", "role_bytes_total")
        .role_fn("error", "role_error")
        .role_fn("kind", "role_kind")
        .qsignal_raw("fn download_completed(self: Pin<&mut DownloadModel>, id: &QString, source: &QString, app_id: &QString, display_name: &QString, install_path: &QString, prefix_path: &QString, runner_version: &QString, dlcs: &QString, options_csv: &QString, packs_csv: &QString);")
        .qsignal_raw("fn install_created(self: Pin<&mut DownloadModel>, id: &QString, source: &QString, app_id: &QString, display_name: &QString, install_path: &QString, prefix_path: &QString, runner_version: &QString, dlcs: &QString, options_csv: &QString, packs_csv: &QString, merge_with: &QString);")
        .qsignal_raw("fn download_failed(self: Pin<&mut DownloadModel>, id: &QString, error: &QString);")
        .qsignal_raw("fn state_changed(self: Pin<&mut DownloadModel>);")
        .custom_invokable_raw("fn enqueue_gacha(self: Pin<&mut DownloadModel>, manifest_id: &QString, edition_id: &QString, packs_csv: &QString, install_path: &QString, runner_version: &QString, prefix_path: &QString, temp_path: &QString, import_existing: bool, options_csv: &QString, merge_with: &QString) -> QString;")
        .custom_invokable_raw("fn gacha_supports_import(self: &DownloadModel, manifest_id: &QString, edition_id: &QString) -> bool;")
        .custom_invokable_raw("fn pause(self: Pin<&mut DownloadModel>, id: &QString);")
        .custom_invokable_raw("fn resume(self: Pin<&mut DownloadModel>, id: &QString);")
        .custom_invokable_raw("fn cancel(self: Pin<&mut DownloadModel>, id: &QString);")
        .custom_invokable_raw("fn reorder(self: Pin<&mut DownloadModel>, id: &QString, target: &QString);")
        .custom_invokable_raw("fn retry(self: Pin<&mut DownloadModel>, id: &QString);")
        .custom_invokable_raw("fn dismiss(self: Pin<&mut DownloadModel>, id: &QString);")
        .custom_invokable_raw("fn clear_completed(self: Pin<&mut DownloadModel>);")
        .custom_invokable_raw("fn drain_events(self: Pin<&mut DownloadModel>);")
        .custom_invokable_raw(
            "fn source_state_json(self: &DownloadModel, source: &QString) -> QString;",
        )
        .custom_invokable_raw("fn active_for_game_id(self: &DownloadModel, game_id: &QString) -> QString;")
        .custom_invokable("speedHistoryJson", "fn speed_history_json(self: &DownloadModel) -> QString;")
        .custom_invokable("partialBytes", "fn partial_bytes(self: &DownloadModel, id: &QString) -> QString;")
        .row_ops()
        .write_into(&out_dir);

    let staged_bridges = kushi::stage_files(
        [
            "src/bridge/game_model.rs",
            "src/bridge/library_watcher.rs",
            "src/bridge/log_highlighter.rs",
            "src/bridge/epic_model.rs",
            "src/bridge/gog_model.rs",
            "src/bridge/nile_model.rs",
            "src/bridge/gacha_model.rs",
            "src/bridge/steam_model.rs",
            "src/bridge/components.rs",
            "src/bridge/ofuda.rs",
            "src/bridge/paths.rs",
            "src/bridge/rename_migration.rs",
            "src/bridge/saves.rs",
            "src/bridge/scripts.rs",
            "src/bridge/archive_manager.rs",
            "src/bridge/defaults.rs",
            "src/bridge/gamepad.rs",
            "src/bridge/input_mode.rs",
            "src/bridge/text_edits.rs",
            "src/bridge/tray.rs",
        ],
        &out_dir,
    );

    let hot_reload = std::env::var("MITSUKI_QML_HOTRELOAD").is_ok_and(|v| !v.is_empty());
    println!("cargo:rerun-if-env-changed=MITSUKI_QML_HOTRELOAD");
    println!("cargo::rustc-check-cfg=cfg(qml_hot_reload)");
    if hot_reload {
        println!("cargo::rustc-cfg=qml_hot_reload");
    }

    let (singletons, qml_files): (Vec<_>, Vec<_>) = walk_files(QML_ROOT, &["qml"])
        .into_iter()
        .partition(|p| qml_tree::is_singleton(p));

    let mut qml_module = QmlModule::new("mitsuki").qml_files(
        singletons
            .into_iter()
            .map(|p| QmlFile::from(p).singleton(true)),
    );
    if !hot_reload {
        qml_module = qml_module.qml_files(qml_files);
    }

    let builder = CxxQtBuilder::new_qml_module(qml_module)
        .qrc_resources(&qrc_paths)
        .files(staged_bridges)
        .file(app_settings_bridge)
        .file(download_model_bridge)
        .cpp_file("src/threaded_animated_image.h");

    // link QtSvg, QIcon uses the image plugin system to load SVGs.
    // cxx-qt-build's qt_module("Svg") sets include paths but doesn't always add the shared lib to the runtime link
    // force it withan explicit rustc directive so libQt6Svg.so ends up in the dependency graph.
    // without this, QIcon(path) silently returns an empty icon for .svg files and renders blank
    let builder = builder.qt_module("Svg");
    println!("cargo:rustc-link-lib=Qt6Svg");

    let builder = builder.qt_module("Widgets");
    println!("cargo:rustc-link-lib=Qt6Widgets");

    // QQuickTextDocument in text_edits needs Qt6Quick linked explicitly, ci shenanigans smh
    let builder = builder.qt_module("Quick");
    println!("cargo:rustc-link-lib=Qt6Quick");

    let builder = builder.qt_module("Qml");
    println!("cargo:rustc-link-lib=Qt6Qml");

    let builder = builder.qt_module("DBus");
    println!("cargo:rustc-link-lib=Qt6DBus");

    const CPP_SOURCES: [&str; 11] = [
        "src/app_icon.cpp",
        "src/app_font.cpp",
        "src/tray_native.cpp",
        "src/i18n.cpp",
        "src/hot_reload.cpp",
        "src/notify.cpp",
        "src/inhibit.cpp",
        "src/input.cpp",
        "src/qt_log.cpp",
        "src/quick_item.cpp",
        "src/threaded_animated_image.cpp",
    ];
    let qt_private_includes = qt_private_include_dirs();
    write_clangd_flags(&qt_private_includes);
    let builder = unsafe {
        builder.cc_builder(move |cc| {
            cc.flag_if_supported("-Wno-sfinae-incomplete");
            for dir in &qt_private_includes {
                cc.include(dir);
            }
            for src in CPP_SOURCES {
                cc.file(src);
            }
        })
    };
    for src in CPP_SOURCES {
        println!("cargo:rerun-if-changed={src}");
    }

    builder.build();
}
