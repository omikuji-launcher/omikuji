use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Result;
use omikuji_module::showcase::{Background, News};
use reqwest::Url;
use serde::{Deserialize, Serialize};

use super::module::Target;
use crate::fs_util::write_atomic;
use crate::store::cache;

const STORE: &str = "gacha";
const VIDEO: &str = "video";
const FRESH_FOR: Duration = Duration::from_secs(30 * 60);

#[derive(Default, PartialEq, Serialize, Deserialize)]
pub struct Showcase {
    pub background: Option<Background>,
    pub news: News,
}

impl Showcase {
    pub fn saved(target: Target<'_>, language: &str) -> Self {
        fs_err::read_to_string(saved_path(target, language))
            .ok()
            .and_then(|body| serde_json::from_str(&body).ok())
            .unwrap_or_default()
    }

    pub async fn refresh(target: Target<'_>, language: &str) -> Result<bool> {
        let path = saved_path(target, language);
        if is_fresh(&path) {
            return Ok(false);
        }
        let background = target.background_source().module();
        let news = target.news_source().module();
        let (background, news) = tokio::try_join!(
            background.background(language.to_string()),
            news.news(language.to_string())
        )?;
        let fetched = Self { background, news }.https_only();
        let changed = fetched != Self::saved(target, language);
        write_atomic(&path, serde_json::to_vec(&fetched)?)?;
        Ok(changed)
    }

    pub async fn fetch_video(target: Target<'_>, language: &str) -> Result<bool> {
        let background = Self::saved(target, language).background;
        let Some(url) = background.and_then(|b| b.video) else {
            return Ok(false);
        };
        cache::fetch_file(STORE, &file_stem(target), VIDEO, &url).await
    }

    pub fn with_cached_files(mut self, target: Target<'_>) -> Self {
        let owner = file_stem(target);
        let cached = |kind: &str, url: &mut String| {
            if let Some(local) =
                cache::resolve_image(STORE, &owner, kind, Some(url.as_str()), str::to_string)
            {
                *url = local;
            }
        };
        if let Some(background) = &mut self.background {
            cached("background", &mut background.image);
            background.video = background
                .video
                .take()
                .and_then(|url| cache::cached_file(STORE, &owner, VIDEO, &url));
        }
        for (i, banner) in self.news.banners.iter_mut().enumerate() {
            cached(&format!("banner{i}"), &mut banner.image);
        }
        self
    }

    fn https_only(mut self) -> Self {
        self.background = self.background.filter(|b| is_https(&b.image));
        if let Some(background) = &mut self.background {
            background.video.take_if(|url| !is_https(url));
        }
        self.news.banners.retain(|b| is_https(&b.image));
        for banner in &mut self.news.banners {
            banner.link.take_if(|url| !is_https(url));
        }
        for tab in &mut self.news.tabs {
            tab.posts.retain(|p| is_https(&p.link));
        }
        self.news.tabs.retain(|t| !t.posts.is_empty());
        self
    }
}

fn file_stem(target: Target<'_>) -> String {
    format!("{}_{}", target.manifest.game_slug, target.edition.id)
}

fn saved_path(target: Target<'_>, language: &str) -> PathBuf {
    cache::cache_dir(STORE).join(format!("{}_{language}.json", file_stem(target)))
}

fn is_fresh(path: &Path) -> bool {
    path.metadata()
        .and_then(|meta| meta.modified())
        .is_ok_and(|at| at.elapsed().is_ok_and(|age| age < FRESH_FOR))
}

fn is_https(url: &str) -> bool {
    Url::parse(url).is_ok_and(|url| url.scheme() == "https")
}
