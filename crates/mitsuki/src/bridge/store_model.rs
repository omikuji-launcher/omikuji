use cxx_qt_lib::{
    QByteArray, QHash, QHashPair_i32_QByteArray, QMap, QMapPair_QString_QVariant, QString, QVariant,
};
use mitsuki_core::downloads::{self, DownloadKind, DownloadRequest};
use mitsuki_core::store::{self, StoreGame};
use std::collections::HashMap;
use std::path::PathBuf;

pub enum Role {
    AppName = 0,
    Title = 1,
    Banner = 2,
    Coverart = 3,
    Icon = 4,
    IsInstalled = 5,
    HasLibraryEntry = 6,
    InstallPath = 7,
    CardState = 8,
    DownloadKey = 9,
}

pub const FIRST_EXTRA_ROLE: i32 = 64;

fn card_state(game: &StoreGame, library_ids: &HashMap<String, String>) -> QString {
    QString::from(
        game.card_state(library_ids.contains_key(&game.app_name))
            .as_str(),
    )
}

fn install_path_string(game: &StoreGame) -> String {
    game.install_path
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default()
}

pub fn role_names() -> QHash<QHashPair_i32_QByteArray> {
    let mut roles = QHash::<QHashPair_i32_QByteArray>::default();
    for (role, name) in [
        (Role::AppName, "appName"),
        (Role::Title, "title"),
        (Role::Banner, "banner"),
        (Role::Coverart, "coverart"),
        (Role::Icon, "icon"),
        (Role::IsInstalled, "isInstalled"),
        (Role::HasLibraryEntry, "hasLibraryEntry"),
        (Role::InstallPath, "installPath"),
        (Role::CardState, "cardState"),
        (Role::DownloadKey, "downloadKey"),
    ] {
        roles.insert_clone(&(role as i32), &QByteArray::from(name));
    }
    roles
}

pub fn role_data(
    games: &[StoreGame],
    library_ids: &HashMap<String, String>,
    row: i32,
    role: i32,
) -> QVariant {
    let Some(game) = usize::try_from(row).ok().and_then(|i| games.get(i)) else {
        return QVariant::default();
    };

    match role {
        r if r == Role::AppName as i32 || r == Role::DownloadKey as i32 => {
            QVariant::from(&QString::from(&game.app_name))
        }
        r if r == Role::Title as i32 => QVariant::from(&QString::from(&game.title)),
        r if r == Role::Banner as i32 => {
            QVariant::from(&QString::from(game.banner.as_deref().unwrap_or("")))
        }
        r if r == Role::Coverart as i32 => {
            QVariant::from(&QString::from(game.coverart.as_deref().unwrap_or("")))
        }
        r if r == Role::Icon as i32 => {
            QVariant::from(&QString::from(game.icon.as_deref().unwrap_or("")))
        }
        r if r == Role::IsInstalled as i32 => QVariant::from(&game.is_installed),
        r if r == Role::HasLibraryEntry as i32 => {
            QVariant::from(&library_ids.contains_key(&game.app_name))
        }
        r if r == Role::InstallPath as i32 => {
            QVariant::from(&QString::from(&install_path_string(game)))
        }
        r if r == Role::CardState as i32 => QVariant::from(&card_state(game, library_ids)),
        _ => QVariant::default(),
    }
}

pub fn game_map(
    games: &[StoreGame],
    library_ids: &HashMap<String, String>,
    index: i32,
) -> QMap<QMapPair_QString_QVariant> {
    let mut m = QMap::<QMapPair_QString_QVariant>::default();
    let Some(g) = usize::try_from(index).ok().and_then(|i| games.get(i)) else {
        return m;
    };

    for (key, value) in [
        ("appName", QVariant::from(&QString::from(&g.app_name))),
        ("title", QVariant::from(&QString::from(&g.title))),
        (
            "banner",
            QVariant::from(&QString::from(g.banner.as_deref().unwrap_or(""))),
        ),
        (
            "coverart",
            QVariant::from(&QString::from(g.coverart.as_deref().unwrap_or(""))),
        ),
        (
            "icon",
            QVariant::from(&QString::from(g.icon.as_deref().unwrap_or(""))),
        ),
        ("isInstalled", QVariant::from(&g.is_installed)),
        (
            "hasLibraryEntry",
            QVariant::from(&library_ids.contains_key(&g.app_name)),
        ),
        (
            "libraryId",
            QVariant::from(&QString::from(
                library_ids.get(&g.app_name).map_or("", String::as_str),
            )),
        ),
        (
            "installPath",
            QVariant::from(&QString::from(&install_path_string(g))),
        ),
        ("cardState", QVariant::from(&card_state(g, library_ids))),
    ] {
        m.insert(QString::from(key), value);
    }
    m
}

pub struct InstallOptions<'a> {
    pub install_path: &'a QString,
    pub prefix_path: &'a QString,
    pub runner_version: &'a QString,
    pub is_import: bool,
    pub import_existing: bool,
    pub dlcs: &'a QString,
    pub game_id: &'a str,
}

pub fn enqueue_install(source: &str, game: &StoreGame, opts: &InstallOptions) -> QString {
    let prefix = opts.prefix_path.to_string();

    let req = DownloadRequest {
        source: source.to_string(),
        app_id: game.app_name.clone(),
        game_id: opts.game_id.to_string(),
        display_name: game.title.clone(),
        banner_url: store::full_banner(source, &game.app_name)
            .or_else(|| game.banner.clone())
            .or_else(|| game.coverart.clone()),
        install_path: PathBuf::from(opts.install_path.to_string()),
        prefix_path: if prefix.is_empty() {
            None
        } else {
            Some(PathBuf::from(prefix))
        },
        runner_version: opts.runner_version.to_string(),
        temp_dir: None,
        kind: if opts.import_existing {
            DownloadKind::ImportExisting
        } else {
            DownloadKind::Install
        },
        destructive_cleanup: !opts.is_import && !opts.import_existing,
        start_paused: false,
        dlcs: serde_json::from_str(&opts.dlcs.to_string()).unwrap_or_default(),
        options: Vec::new(),
        packs: Vec::new(),
        merge_with: String::new(),
    };

    QString::from(&downloads::manager().enqueue(req))
}
