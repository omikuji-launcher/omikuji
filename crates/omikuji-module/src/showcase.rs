//! What a publisher's own launcher shows around a game.
//!
//! A module only answers with `https` links.
//! Omikuji downloads the images and keeps them on disk.

use serde::{Deserialize, Serialize};

/// The art behind the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Background {
    pub image: String,
    /// A looping video of the same art.
    pub video: Option<String>,
}

/// The answer to [`GameModule::news`](crate::GameModule::news).
/// Omikuji shows no news when both lists are empty.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct News {
    pub banners: Vec<Banner>,
    pub tabs: Vec<NewsTab>,
}

/// A wide image that rotates with the other banners.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Banner {
    pub image: String,
    /// The page a click opens.
    pub link: Option<String>,
}

/// A group of posts under one title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewsTab {
    pub title: String,
    pub posts: Vec<Post>,
}

/// A headline that opens a page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Post {
    pub title: String,
    pub link: String,
    /// Shown as it is, like `12/16`.
    pub date: String,
}
