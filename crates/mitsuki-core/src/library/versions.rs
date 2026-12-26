use std::cell::LazyCell;
use std::collections::{HashMap, HashSet};

use super::{Game, Library, SourceKind};
use crate::gacha::manifest::{self, GachaManifest};
use crate::gacha::strategies::split_app_id;
use crate::media::slugify;

impl Game {
    pub fn is_merged(&self) -> bool {
        self.metadata.merged_into.is_some()
    }

    pub fn card_id(&self) -> &str {
        self.metadata.merged_into.as_deref().unwrap_or(self.id())
    }

    fn gacha_app_id(&self) -> Option<(&str, &str)> {
        (self.source.kind == SourceKind::Gacha)
            .then(|| split_app_id(&self.source.app_id))
            .flatten()
    }
}

impl Library {
    pub fn versions_of(&self, id: &str) -> Vec<&Game> {
        let Some(card) = self.game(id).map(Game::card_id) else {
            return Vec::new();
        };
        let mut versions: Vec<&Game> = self.game.iter().filter(|g| g.card_id() == card).collect();
        versions.sort_by_key(|g| g.added_key());
        versions
    }

    pub fn other_edition(&self, app_id: &str) -> Option<&Game> {
        let (prefix, edition) = split_app_id(app_id)?;
        self.game.iter().find(|g| {
            g.gacha_app_id()
                .is_some_and(|(p, e)| p == prefix && e != edition)
        })
    }
}

pub(super) fn drop_broken_merges(games: &mut [Game]) {
    let cards: HashSet<String> = games
        .iter()
        .filter(|g| !g.is_merged())
        .map(|g| g.id().to_string())
        .collect();
    for game in games {
        game.metadata.merged_into.take_if(|id| !cards.contains(id));
    }
}

pub fn version_labels(games: &[Game]) -> HashMap<String, String> {
    let manifests: LazyCell<Vec<GachaManifest>> = LazyCell::new(manifest::load_all);
    let mut cards: HashMap<&str, Vec<&Game>> = HashMap::new();
    let mut names: HashMap<String, Vec<&Game>> = HashMap::new();
    for game in games {
        cards.entry(game.card_id()).or_default().push(game);
        names.entry(name_key(game)).or_default().push(game);
    }

    let mut labels = HashMap::new();
    for versions in cards.values().chain(names.values()) {
        if versions.len() < 2 {
            continue;
        }
        let sources = source_labels(versions, &manifests);
        for (game, source) in versions.iter().zip(&sources) {
            let label = source
                .clone()
                .filter(|_| is_unique(&sources, source))
                .unwrap_or_else(|| game.metadata.name.clone());
            labels.entry(game.id().to_string()).or_insert(label);
        }
    }
    labels
}

fn is_unique<T: PartialEq>(items: &[T], item: &T) -> bool {
    items.iter().filter(|other| *other == item).count() == 1
}

fn name_key(game: &Game) -> String {
    let slug = slugify(&game.metadata.name);
    if slug.is_empty() {
        game.metadata.name.clone()
    } else {
        slug
    }
}

fn source_labels(
    versions: &[&Game],
    manifests: &LazyCell<Vec<GachaManifest>>,
) -> Vec<Option<String>> {
    let prefix = |game: &Game| game.gacha_app_id().map(|(prefix, _)| prefix.to_string());
    let same_gacha = prefix(versions[0])
        .is_some_and(|p| versions.iter().all(|g| prefix(g).as_ref() == Some(&p)));
    let names: Vec<String> = versions.iter().map(|g| name_key(g)).collect();
    versions
        .iter()
        .zip(&names)
        .map(|(game, name)| {
            if !same_gacha && is_unique(&names, name) {
                return None;
            }
            match game.gacha_app_id() {
                Some((prefix, edition)) => manifests
                    .iter()
                    .find(|m| m.app_id_prefix == prefix)
                    .and_then(|m| m.edition(edition))
                    .map(|e| e.label.to_string()),
                None => game.source.kind.store_name().map(String::from),
            }
        })
        .collect()
}
