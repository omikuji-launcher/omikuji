mod app_log;
mod bridge;
mod cli;
mod hot_reload;
mod i18n;
mod inhibit;
mod log_fmt;
mod notify;
mod qml_tree;
mod relaunch;
mod single_instance;

use bridge::path_qstring;
use cxx_qt_lib::{QQmlApplicationEngine, QUrl};
use mitsuki_core::app_settings::AppSettings;
use mitsuki_core::gacha::pulls_history;
use mitsuki_core::packaging::Packaging;
use std::ffi::{CString, c_void};

unsafe extern "C" {
    fn mitsuki_app_init();
    fn mitsuki_app_exec() -> std::os::raw::c_int;
    fn mitsuki_stop_glides_on_press();
    fn mitsuki_set_window_icon(path: *const std::os::raw::c_char);
    fn mitsuki_set_desktop_file_name(name: *const std::os::raw::c_char);
    fn mitsuki_capture_default_font();
    fn mitsuki_set_app_font(family: *const std::os::raw::c_char);
    fn mitsuki_install_translator(lang: *const std::os::raw::c_char);
    fn mitsuki_start_qml_watcher(
        engine: *mut c_void,
        qml_dir: *const std::os::raw::c_char,
        root_url: *const std::os::raw::c_char,
    );
}

// env keys for QT_QPA_PLATFORMTHEME for the AppImage
const BUNDLED_PLATFORM_THEMES: &[&str] = &["gtk3", "lxqt", "qt5ct", "qt6ct", "xdgdesktopportal"];

fn bundled_platform_theme_requested() -> bool {
    std::env::var("QT_QPA_PLATFORMTHEME").is_ok_and(|theme| {
        BUNDLED_PLATFORM_THEMES
            .iter()
            .any(|bundled| bundled.eq_ignore_ascii_case(&theme))
    })
}

#[tokio::main]
async fn main() {
    unsafe { std::env::set_var("QT_QUICK_CONTROLS_STYLE", "Basic") };
    if matches!(Packaging::detect(), Packaging::AppImage { .. })
        && !bundled_platform_theme_requested()
    {
        unsafe { std::env::set_var("QT_QPA_PLATFORMTHEME", "xdgdesktopportal") };
    }

    app_log::init();

    let action = if relaunch::migration_window_needed() {
        cli::CliAction::RenameMigration
    } else {
        cli::dispatch()
    };

    let qml_rel = match &action {
        cli::CliAction::Exit(code) => std::process::exit(*code),
        cli::CliAction::Gui { silent, console } => {
            bridge::tray::set_start_hidden(*silent);
            bridge::app_settings::set_console_locked(*console);
            "qml/Main.qml"
        }
        cli::CliAction::RunExe(exe) => {
            unsafe { std::env::set_var("MITSUKI_RUN_EXE", exe) };
            "qml/RunExe.qml"
        }
        cli::CliAction::RenameMigration => "qml/RenameMigration.qml",
    };

    let hot_source = hot_reload::source_dir();
    let disk_module = hot_source.as_deref().map(|dir| {
        hot_reload::DiskModule::mount(dir).unwrap_or_else(|e| {
            tracing::error!("couldn't mount hot reload qml from {}: {e}", dir.display());
            std::process::exit(1)
        })
    });
    let qml_root = match &disk_module {
        Some(module) => {
            let url = module.file_url(qml_rel);
            eprintln!("mitsuki: qml hot-reload active, loading from {url}");
            url
        }
        None => format!("qrc:/qt/qml/mitsuki/{qml_rel}"),
    };

    if let cli::CliAction::Gui { silent, console } = action {
        if !single_instance::check(silent).await {
            if console {
                AppSettings::set_shell("console");
            }
            return;
        }
        app_log::start_session();
        pulls_history::add_edition_to_old_files();
    }

    unsafe {
        mitsuki_app_init();
        mitsuki_stop_glides_on_press();
    }

    let ui = AppSettings::load();

    if let Ok(lang) = CString::new(ui.language) {
        unsafe { mitsuki_install_translator(lang.as_ptr()) };
        i18n::use_languages_of(&lang);
    }

    if let Ok(name) = CString::new("io.github.reakjra.mitsuki") {
        unsafe { mitsuki_set_desktop_file_name(name.as_ptr()) };
    }

    if let Ok(path) = CString::new(":/qt/qml/mitsuki/qml/icons/app.png") {
        unsafe { mitsuki_set_window_icon(path.as_ptr()) };
    }

    unsafe {
        mitsuki_capture_default_font();
    }
    if !ui.theme.follow_system_font
        && !ui.theme.font_family.is_empty()
        && let Ok(family) = CString::new(ui.theme.font_family)
    {
        unsafe { mitsuki_set_app_font(family.as_ptr()) };
    }

    let mut engine = QQmlApplicationEngine::new();

    if let Some(mut engine) = engine.as_mut() {
        if let Some(module) = &disk_module {
            engine
                .as_mut()
                .add_import_path(&path_qstring(module.import_path()));
        }

        engine.as_mut().load(&QUrl::from(qml_root.as_str()));

        if let Some(dir) = &hot_source
            && let (Ok(qml_dir), Ok(root)) = (
                CString::new(dir.join("qml").to_string_lossy().as_bytes()),
                CString::new(qml_root.as_bytes()),
            )
        {
            let engine_ptr = unsafe {
                engine.as_mut().get_unchecked_mut() as *mut QQmlApplicationEngine as *mut c_void
            };
            unsafe { mitsuki_start_qml_watcher(engine_ptr, qml_dir.as_ptr(), root.as_ptr()) };
        }
    }

    unsafe {
        mitsuki_app_exec();
    }

    drop(engine);
    app_log::detach_qt_log();
}
