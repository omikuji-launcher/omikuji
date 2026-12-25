use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use futures_util::{StreamExt, stream};
use indexmap::IndexMap;
use reqwest::Url;
use serde_json::Value;

use super::manifest::{self, ManifestEdition};
use super::module::Target;
use crate::string_enum::string_enum;

const PARALLEL_CHECKS: usize = 8;
const LANGUAGE: &str = "en_US";
const BIZ_KEYS: [&str; 8] = [
    "/biz_id",
    "/game_appcode",
    "/game_tag",
    "/game_id",
    "/repo_id",
    "/app_id",
    "/launcher/id",
    "/channel",
];

#[derive(Debug, Clone)]
pub struct Reply {
    pub url: String,
    pub status: Option<u16>,
    pub took: Duration,
}

#[derive(Clone, Default)]
pub struct ReplyLog(Arc<Mutex<Vec<Reply>>>);

impl ReplyLog {
    pub fn push(&self, reply: Reply) {
        self.0.lock().unwrap().push(reply);
    }

    fn take(&self) -> Vec<Reply> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Install,
    Background,
    News,
}

string_enum!(Purpose {
    Install => "install",
    Background => "background",
    News => "news",
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Up,
    Down,
    Refused(u16),
    BadAnswer,
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Up => f.write_str("up"),
            Self::Down => f.write_str("down"),
            Self::Refused(status) => write!(f, "http {status}"),
            Self::BadAnswer => f.write_str("bad answer"),
        }
    }
}

pub struct Endpoint {
    pub game: String,
    pub edition: String,
    pub biz: String,
    pub host: String,
    pub ping: Option<Duration>,
    pub state: State,
}

#[derive(Default)]
pub struct Report {
    pub endpoints: Vec<Endpoint>,
    pub errors: Vec<String>,
}

struct Check<'a> {
    target: Target<'a>,
    purpose: Purpose,
    replies: Vec<Reply>,
    outcome: Result<()>,
}

pub async fn check_all() -> Report {
    let manifests = manifest::load_all();
    let checks = manifests
        .iter()
        .flat_map(|manifest| {
            let editions = manifest.editions.iter();
            editions.map(move |edition| Target { manifest, edition })
        })
        .flat_map(|target| purposes_of(target.edition).map(move |purpose| check(target, purpose)));
    let checks: Vec<Check> = stream::iter(checks)
        .buffered(PARALLEL_CHECKS)
        .collect()
        .await;
    report(checks)
}

fn purposes_of(edition: &ManifestEdition) -> impl Iterator<Item = Purpose> {
    [
        (Purpose::Install, true),
        (Purpose::Background, edition.background_edition.is_empty()),
        (Purpose::News, edition.news_edition.is_empty()),
    ]
    .into_iter()
    .filter_map(|(purpose, own)| own.then_some(purpose))
}

async fn check(target: Target<'_>, purpose: Purpose) -> Check<'_> {
    let log = ReplyLog::default();
    let module = target.module().logging_to(log.clone());
    let language = LANGUAGE.to_string();
    let outcome = match purpose {
        Purpose::Install => module.install_size(&[]).await.map(drop),
        Purpose::Background => module.background(language).await.map(drop),
        Purpose::News => module.news(language).await.map(drop),
    };
    Check {
        target,
        purpose,
        replies: log.take(),
        outcome,
    }
}

fn report(checks: Vec<Check>) -> Report {
    let mut endpoints: IndexMap<(String, String), Endpoint> = IndexMap::new();
    let mut errors = Vec::new();
    for check in checks {
        let Target { manifest, edition } = check.target;
        let last = check.replies.len().saturating_sub(1);
        for (i, reply) in check.replies.iter().enumerate() {
            let host = host_of(&reply.url);
            let endpoint = endpoints
                .entry((check.target.app_id(), host.clone()))
                .or_insert_with(|| Endpoint {
                    game: manifest.display_name.clone(),
                    edition: edition.label.source().to_string(),
                    biz: biz_of(edition),
                    host,
                    ping: None,
                    state: State::Up,
                });
            endpoint.add(reply, check.outcome.is_err() && i == last);
        }
        if let Err(e) = check.outcome {
            let name = manifest.display_name_for(edition);
            errors.push(format!("{name} {}: {e:#}", check.purpose.as_str()));
        }
    }
    Report {
        endpoints: endpoints.into_values().collect(),
        errors,
    }
}

impl Endpoint {
    fn add(&mut self, reply: &Reply, broke_the_check: bool) {
        let state = match reply.status {
            None => State::Down,
            Some(_) if !broke_the_check => State::Up,
            Some(status) if (200..300).contains(&status) => State::BadAnswer,
            Some(status) => State::Refused(status),
        };
        if self.state == State::Up {
            self.state = state;
        }
        if reply.status.is_some() {
            self.ping = Some(self.ping.map_or(reply.took, |best| best.min(reply.took)));
        }
    }
}

fn host_of(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_string))
        .unwrap_or_else(|| url.to_string())
}

fn biz_of(edition: &ManifestEdition) -> String {
    let config = serde_json::to_value(&edition.config).unwrap_or_default();
    BIZ_KEYS
        .iter()
        .find_map(|key| match config.pointer(key)? {
            Value::String(id) => id.rsplit('/').next().map(str::to_string),
            id => Some(id.to_string()),
        })
        .unwrap_or_default()
}
