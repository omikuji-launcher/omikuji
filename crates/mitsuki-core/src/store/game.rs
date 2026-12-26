use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::string_enum::string_enum;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StoreGame {
    pub app_name: String,
    pub title: String,
    pub banner: Option<String>,
    pub coverart: Option<String>,
    pub icon: Option<String>,
    pub is_installed: bool,
    pub install_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CardState {
    #[default]
    Uninstalled,
    NeedsImport,
    Imported,
    Available,
}

string_enum!(CardState {
    Uninstalled => "uninstalled",
    NeedsImport => "needs-import",
    Imported => "imported",
    Available => "available",
});

impl StoreGame {
    pub fn card_state(&self, in_library: bool) -> CardState {
        match (self.is_installed, in_library) {
            (false, _) => CardState::Uninstalled,
            (true, false) => CardState::NeedsImport,
            (true, true) => CardState::Imported,
        }
    }
}
