use super::store_model;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QModelIndex, QVariant};
use omikuji_core::library::{Library, SourceKind};
use omikuji_core::store::{StoreGame, steam};
use std::collections::HashMap;
use std::pin::Pin;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!(<QtCore/QAbstractListModel>);
        type QAbstractListModel;

        include!("cxx-qt-lib/qmodelindex.h");
        type QModelIndex = cxx_qt_lib::QModelIndex;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("cxx-qt-lib/qbytearray.h");
        type QByteArray = cxx_qt_lib::QByteArray;
        include!("cxx-qt-lib/qhash.h");
        type QHash_i32_QByteArray = cxx_qt_lib::QHash<cxx_qt_lib::QHashPair_i32_QByteArray>;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[base = QAbstractListModel]
        #[qproperty(bool, is_refreshing, cxx_name = "isRefreshing")]
        type SteamModel = super::SteamModelRust;
    }

    unsafe extern "RustQt" {
        #[cxx_name = "rowCount"]
        #[cxx_override]
        fn row_count(self: &SteamModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &SteamModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_name = "roleNames"]
        #[cxx_override]
        fn role_names(self: &SteamModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        fn refresh(self: Pin<&mut SteamModel>);
    }

    unsafe extern "RustQt" {
        #[cxx_name = "beginResetModel"]
        #[inherit]
        fn begin_reset_model(self: Pin<&mut SteamModel>);

        #[cxx_name = "endResetModel"]
        #[inherit]
        fn end_reset_model(self: Pin<&mut SteamModel>);
    }

    impl cxx_qt::Threading for SteamModel {}
}

#[derive(Default)]
pub struct SteamModelRust {
    games: Vec<StoreGame>,
    library_ids: HashMap<String, String>,
    is_refreshing: bool,
}

impl qobject::SteamModel {
    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rust().games.len() as i32
    }

    pub fn role_names(&self) -> qobject::QHash_i32_QByteArray {
        store_model::role_names()
    }

    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        store_model::role_data(
            &self.rust().games,
            &self.rust().library_ids,
            index.row(),
            role,
        )
    }

    pub fn refresh(mut self: Pin<&mut Self>) {
        if self.rust().is_refreshing {
            return;
        }
        self.as_mut().set_is_refreshing(true);
        let qt_thread = self.as_mut().qt_thread();

        tokio::spawn(async move {
            let (games, ids) = tokio::task::spawn_blocking(|| {
                (
                    steam::store_games(),
                    Library::game_ids_by_app_id(SourceKind::Steam),
                )
            })
            .await
            .unwrap_or_default();

            let _ = qt_thread.queue(move |mut obj: Pin<&mut qobject::SteamModel>| {
                if obj.rust().games != games || obj.rust().library_ids != ids {
                    obj.as_mut().begin_reset_model();
                    let rust = obj.as_mut().rust_mut().get_mut();
                    rust.games = games;
                    rust.library_ids = ids;
                    obj.as_mut().end_reset_model();
                }
                obj.as_mut().set_is_refreshing(false);
            });
        });
    }
}
