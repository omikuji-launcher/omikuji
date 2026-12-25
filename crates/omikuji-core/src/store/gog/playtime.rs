use std::collections::HashMap;
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use reqwest::blocking::RequestBuilder;
use serde::Deserialize;
use serde_json::json;

use super::{gog_auth_path, read_credentials, read_user_data};
use crate::background;
use crate::http::{self, ResponseExt};
use crate::store::playtime::{PlaySession, PlaytimeCloud};

const GAMEPLAY: &str = "https://gameplay.gog.com";
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Deserialize)]
struct Sessions {
    #[serde(rename = "time_sum")]
    minutes: u64,
}

pub fn account() -> Option<String> {
    if !gog_auth_path().exists() {
        return None;
    }
    read_user_data()
        .map(|user| user.user_id)
        .filter(|id| !id.is_empty())
}

pub struct GogPlaytime {
    user_id: String,
    token: String,
}

impl GogPlaytime {
    pub fn connect() -> Result<Self> {
        let credentials = background::block_on(read_credentials).map_err(|e| anyhow!(e))??;
        Ok(Self {
            user_id: credentials.user_id.context("the GOG user id is missing")?,
            token: credentials.access_token,
        })
    }

    fn url(&self, app_id: &str) -> String {
        format!("{GAMEPLAY}/games/{app_id}/users/{}/sessions", self.user_id)
    }

    fn authorized(&self, request: RequestBuilder) -> RequestBuilder {
        request.bearer_auth(&self.token).timeout(TIMEOUT)
    }
}

impl PlaytimeCloud for GogPlaytime {
    fn account(&self) -> &str {
        &self.user_id
    }

    fn totals(&self, app_ids: &[&str]) -> Result<HashMap<String, u64>> {
        app_ids
            .iter()
            .map(|app_id| {
                let request = http::blocking_client().get(self.url(app_id));
                let sessions: Sessions = self.authorized(request).send()?.check()?.json()?;
                Ok((app_id.to_string(), sessions.minutes * 60))
            })
            .collect()
    }

    fn post(&self, session: &PlaySession) -> Result<u64> {
        let minutes = session.secs() / 60;
        let request = http::blocking_client()
            .post(self.url(&session.app_id))
            .json(&json!({
                "session_date": session.started.timestamp(),
                "time": minutes,
            }));
        self.authorized(request).send()?.check()?;
        Ok(minutes * 60)
    }
}
