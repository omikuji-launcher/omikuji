use std::collections::HashSet;
use std::mem;
use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;

use omikuji_core::library::{Game, version_labels};

use super::csv_ids;

fn ids_of(games: &[&Game]) -> Vec<String> {
    games.iter().map(|g| g.id().to_string()).collect()
}

impl super::qobject::GameModel {
    pub(super) fn card_version(&self, game: &Game) -> &str {
        let name = &game.metadata.name;
        self.version_labels
            .get(game.id())
            .filter(|label| *label != name && !name.ends_with(&format!("({label})")))
            .map_or("", String::as_str)
    }

    pub(super) fn refresh_version_labels(mut self: Pin<&mut Self>) {
        let labels = version_labels(&self.library.game);
        let old = mem::replace(
            &mut self.as_mut().rust_mut().get_mut().version_labels,
            labels,
        );
        let changed: Vec<usize> = self
            .cards()
            .iter()
            .enumerate()
            .filter(|(_, g)| old.get(g.id()) != self.version_labels.get(g.id()))
            .map(|(row, _)| row)
            .collect();
        for row in changed {
            self.as_mut().notify_row(row);
        }
    }

    pub fn merge_games(mut self: Pin<&mut Self>, ids: &QString, shown: &QString) {
        let Some(shown) = self
            .library
            .game(&shown.to_string())
            .map(|g| g.card_id().to_string())
        else {
            return;
        };
        let versions: HashSet<String> = csv_ids(ids)
            .iter()
            .flat_map(|id| ids_of(&self.library.versions_of(id)))
            .filter(|id| *id != shown)
            .collect();
        for id in versions {
            if let Some(row) = self.library.index_of(&id) {
                let mut game = self.as_mut().take_row(row);
                game.metadata.merged_into = Some(shown.clone());
                self.as_mut().rust_mut().get_mut().library.game.push(game);
            }
            self.as_mut().update_game(&id, |_| ());
        }
        self.as_mut().resort_reset();
        self.refresh_version_labels();
    }

    pub fn unmerge_games(mut self: Pin<&mut Self>, id: &QString) {
        let versions = ids_of(&self.library.versions_of(&id.to_string()));
        let Some(position) = self
            .library
            .game(&id.to_string())
            .and_then(|g| self.library.game(g.card_id()))
            .map(|card| card.metadata.custom_pos)
        else {
            return;
        };
        for id in versions {
            let Some(row) = self
                .library
                .index_of(&id)
                .filter(|&row| self.library.game[row].is_merged())
            else {
                continue;
            };
            let mut game = self.as_mut().take_row(row);
            game.metadata.merged_into = None;
            game.metadata.custom_pos = position;
            self.as_mut().insert_game_sorted(game);
            self.as_mut().update_game(&id, |_| ());
        }
        self.as_mut().resort_reset();
        self.refresh_version_labels();
    }

    pub fn show_version(mut self: Pin<&mut Self>, id: &QString) {
        let id = id.to_string();
        let Some(card) = self
            .library
            .game(&id)
            .filter(|g| g.is_merged())
            .map(|g| g.card_id().to_string())
        else {
            return;
        };
        let (Some(row), Some(from)) = (self.library.index_of(&card), self.library.index_of(&id))
        else {
            return;
        };
        let versions = ids_of(&self.library.versions_of(&id));
        let games = &mut self.as_mut().rust_mut().get_mut().library.game;
        let position = games[row].metadata.custom_pos;
        games.swap(row, from);
        for game in games
            .iter_mut()
            .filter(|g| versions.contains(&g.metadata.id))
        {
            let shown = game.metadata.id == id;
            game.metadata.merged_into = (!shown).then(|| id.clone());
            if shown {
                game.metadata.custom_pos = position;
            }
        }
        for version in &versions {
            self.as_mut().update_game(version, |_| ());
        }
        self.resort_reset();
    }

    pub(super) fn hand_card_over(self: Pin<&mut Self>, id: &str) {
        let next = self
            .library
            .versions_of(id)
            .into_iter()
            .find(|g| g.metadata.merged_into.as_deref() == Some(id))
            .map(|g| QString::from(g.id()));
        if let Some(next) = next {
            self.show_version(&next);
        }
    }

    pub fn versions_json(&self, index: i32) -> QString {
        let versions = self
            .game_at(index)
            .map(|g| self.library.versions_of(g.id()))
            .filter(|versions| versions.len() > 1)
            .unwrap_or_default();
        let entries: Vec<serde_json::Value> = versions
            .iter()
            .map(|g| {
                serde_json::json!({
                    "id": g.id(),
                    "label": self.version_labels.get(g.id()).unwrap_or(&g.metadata.name),
                    "shown": !g.is_merged(),
                })
            })
            .collect();
        QString::from(&serde_json::Value::from(entries).to_string())
    }

    pub fn version_named(&self, index: i32, text: &QString) -> bool {
        let text = text.to_string().trim().to_lowercase();
        self.game_at(index).is_some_and(|game| {
            self.library
                .versions_of(game.id())
                .iter()
                .any(|g| g.metadata.name.to_lowercase().contains(&text))
        })
    }

    pub(super) fn shortcut_game(&self, index: i32) -> Option<Game> {
        let game = self.game_at(index)?;
        let mut named = game.clone();
        let version = self.card_version(game);
        if !version.is_empty() {
            named.metadata.slug = game.slug();
            named.metadata.name = format!("{} ({version})", game.metadata.name);
        }
        Some(named)
    }
}
