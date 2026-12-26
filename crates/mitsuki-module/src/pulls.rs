//! The pulls an account made on a game's banners.
//!
//! A module only answers with what the publisher still remembers.
//! Mitsuki adds the new pulls to the ones it saved before and counts the pity.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The answer to [`GameModule::pulls_history`](crate::GameModule::pulls_history).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullsHistory {
    /// The user id. It names the saved file so only ascii letters, digits, `-` and `_` are allowed.
    pub account: String,
    pub banners: Vec<BannerPulls>,
}

/// Every pull that shares one pity counter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BannerPulls {
    #[serde(flatten)]
    pub banner: Banner,
    /// Newest first.
    pub pulls: Vec<Pull>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Banner {
    /// Stays the same between answers.
    pub id: String,
    pub name: String,
    /// This rarity and any higher one reset the pity.
    pub top_rarity: u8,
    /// The pity that always gives the top rarity.
    pub hard_pity: u32,
    /// How many pulls raise the pity by one, for banners that only sell pulls in bundles.
    #[serde(default = "one")]
    pub pulls_per_pity: u32,
}

fn one() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pull {
    /// The publisher's id for the character or item. It must not depend on the game's language.
    pub item: String,
    pub name: String,
    /// What the item is, like `Weapon`.
    pub kind: String,
    pub rarity: u8,
    /// Shown as it is, like `2026-12-22 21:28:27`.
    /// A UTC time like `2026-12-22T21:28:27Z` is shown in the user's time zone.
    /// Every pull of a game uses the same form.
    pub time: String,
    /// On for pulls that neither count toward the pity nor reset it.
    #[serde(default)]
    pub skips_pity: bool,
}

/// The time of the newest pull Mitsuki saved for every account and banner.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SavedPulls {
    pub newest: BTreeMap<String, BTreeMap<String, String>>,
}

impl SavedPulls {
    /// Whether this pull is older than the newest saved one.
    /// A module that loads page by page can stop once the last pull of a page is.
    pub fn covers(&self, account: &str, banner: &str, pull: &Pull) -> bool {
        self.newest
            .get(account)
            .and_then(|banners| banners.get(banner))
            .is_some_and(|newest| pull.time < *newest)
    }
}
