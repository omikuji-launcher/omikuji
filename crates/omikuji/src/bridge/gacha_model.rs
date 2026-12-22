use super::store_model::{self, Role};
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QByteArray, QList, QModelIndex, QString, QVariant};
use omikuji_core::gacha::manifest::{self, GachaManifest};
use omikuji_core::gacha::{art, remote};
use omikuji_core::i18n::Phrase;
use omikuji_core::store::{CardState, StoreGame};
use omikuji_core::{background, notifications};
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
        include!("cxx-qt-lib/qlist.h");
        type QList_i32 = cxx_qt_lib::QList<i32>;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[base = QAbstractListModel]
        #[qproperty(bool, is_refreshing, cxx_name = "isRefreshing")]
        #[qproperty(bool, is_fetching, cxx_name = "isFetching")]
        type GachaModel = super::GachaModelRust;
    }

    unsafe extern "RustQt" {
        #[cxx_name = "rowCount"]
        #[cxx_override]
        fn row_count(self: &GachaModel, parent: &QModelIndex) -> i32;

        #[cxx_override]
        fn data(self: &GachaModel, index: &QModelIndex, role: i32) -> QVariant;

        #[cxx_name = "roleNames"]
        #[cxx_override]
        fn role_names(self: &GachaModel) -> QHash_i32_QByteArray;

        #[qinvokable]
        fn refresh(self: Pin<&mut GachaModel>);

        #[qinvokable]
        fn ensure(self: Pin<&mut GachaModel>);
    }

    unsafe extern "RustQt" {
        #[cxx_name = "beginResetModel"]
        #[inherit]
        fn begin_reset_model(self: Pin<&mut GachaModel>);

        #[cxx_name = "endResetModel"]
        #[inherit]
        fn end_reset_model(self: Pin<&mut GachaModel>);

        #[cxx_name = "index"]
        #[inherit]
        fn model_index(
            self: &GachaModel,
            row: i32,
            column: i32,
            parent: &QModelIndex,
        ) -> QModelIndex;

        #[cxx_name = "dataChanged"]
        #[inherit]
        fn data_changed(
            self: Pin<&mut GachaModel>,
            top_left: &QModelIndex,
            bottom_right: &QModelIndex,
            roles: &QList_i32,
        );
    }

    impl cxx_qt::Threading for GachaModel {}
}

enum ExtraRole {
    AppIdPrefix = store_model::FIRST_EXTRA_ROLE as isize,
    Letter,
}

#[derive(Default)]
pub struct GachaModelRust {
    manifests: Vec<GachaManifest>,
    games: Vec<StoreGame>,
    fetched: bool,
    is_refreshing: bool,
    is_fetching: bool,
}

impl qobject::GachaModel {
    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.rust().games.len() as i32
    }

    pub fn role_names(&self) -> qobject::QHash_i32_QByteArray {
        let mut roles = store_model::role_names();
        for (role, name) in [
            (ExtraRole::AppIdPrefix, "appIdPrefix"),
            (ExtraRole::Letter, "letter"),
        ] {
            roles.insert_clone(&(role as i32), &QByteArray::from(name));
        }
        roles
    }

    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let rust = self.rust();
        let is_own = role >= store_model::FIRST_EXTRA_ROLE
            || role == Role::DownloadKey as i32
            || role == Role::CardState as i32;
        if !is_own {
            return store_model::role_data(&rust.games, &HashMap::new(), index.row(), role);
        }
        let Some(m) = usize::try_from(index.row())
            .ok()
            .and_then(|i| rust.manifests.get(i))
        else {
            return QVariant::default();
        };
        let text = match role {
            r if r == Role::CardState as i32 => CardState::Available.as_str().to_string(),
            r if r == Role::DownloadKey as i32 => m.primary_app_id(),
            r if r == ExtraRole::AppIdPrefix as i32 => m.app_id_prefix.clone(),
            r if r == ExtraRole::Letter as i32 => m.letter_fallback.clone(),
            _ => return QVariant::default(),
        };
        QVariant::from(&QString::from(&text))
    }

    pub fn refresh(mut self: Pin<&mut Self>) {
        if self.rust().is_refreshing {
            return;
        }
        self.as_mut().set_is_refreshing(true);
        let qt_thread = self.as_mut().qt_thread();

        tokio::spawn(async move {
            let (manifests, games) = tokio::task::spawn_blocking(|| {
                let manifests = manifest::load_all();
                let games = manifests.iter().map(GachaManifest::store_game).collect();
                (manifests, games)
            })
            .await
            .unwrap_or_default();

            let _ = qt_thread.queue(move |mut obj: Pin<&mut qobject::GachaModel>| {
                if obj.rust().games != games {
                    obj.as_mut().begin_reset_model();
                    let rust = obj.as_mut().rust_mut().get_mut();
                    rust.manifests = manifests;
                    rust.games = games;
                    obj.as_mut().end_reset_model();
                }
                obj.as_mut().set_is_refreshing(false);
            });
        });
    }

    pub fn ensure(mut self: Pin<&mut Self>) {
        if self.rust().fetched || self.rust().is_fetching {
            return;
        }
        self.as_mut().set_is_fetching(true);
        let qt_thread = self.as_mut().qt_thread();

        background::spawn(
            || async {
                remote::ensure_all_fetched()
                    .await
                    .map_err(|e| format!("{e:#}"))
            },
            move |result| {
                let fetched = result.unwrap_or_else(|e| {
                    tracing::error!("gacha manifest fetch failed: {e}");
                    notifications::warning(Phrase::Gachas, Phrase::ManifestFetchFailed);
                    0
                });
                let _ = qt_thread.queue(move |mut obj: Pin<&mut qobject::GachaModel>| {
                    obj.as_mut().rust_mut().get_mut().fetched = fetched > 0;
                    obj.as_mut().set_is_fetching(false);
                    obj.as_mut().refresh();
                });
                if fetched > 0 {
                    background::detach(async move {
                        art::refresh_posters(|manifest| {
                            let id = manifest.id.clone();
                            let _ = qt_thread.queue(move |obj: Pin<&mut qobject::GachaModel>| {
                                obj.update_poster(&id);
                            });
                        })
                        .await;
                        let _ = qt_thread.queue(|obj: Pin<&mut qobject::GachaModel>| obj.refresh());
                    });
                }
            },
        );
    }

    fn update_poster(mut self: Pin<&mut Self>, manifest_id: &str) {
        let rust = self.as_mut().rust_mut().get_mut();
        let Some(row) = rust.manifests.iter().position(|m| m.id == manifest_id) else {
            return;
        };
        rust.games[row].coverart = art::cached_poster(&rust.manifests[row]);
        let index = self
            .as_ref()
            .model_index(row as i32, 0, &QModelIndex::default());
        self.data_changed(&index, &index, &QList::default());
    }
}
