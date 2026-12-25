use std::collections::HashMap;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use reqwest::blocking::RequestBuilder;
use serde::Deserialize;
use serde_json::json;

use super::{legendary_command, legendary_output, user_json};
use crate::fs_util;
use crate::http::{self, ResponseExt};
use crate::store::playtime::{PlaySession, PlaytimeCloud, state_dir};

const LIBRARY_SERVICE: &str = "https://library-service.live.use1a.on.epicgames.com";
const TIMEOUT: Duration = Duration::from_secs(10);
const RANDOM_UUID: &str = "/proc/sys/kernel/random/uuid";

#[derive(Deserialize)]
struct Login {
    account_id: String,
    access_token: String,
    expires_at: DateTime<Utc>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ArtifactTotal {
    artifact_id: String,
    total_time: u64,
}

impl Login {
    fn read() -> Result<Self> {
        Ok(serde_json::from_slice(&fs_err::read(user_json())?)?)
    }

    fn fresh() -> Result<Self> {
        let login = Self::read()?;
        if login.expires_at - Utc::now() > TimeDelta::minutes(1) {
            return Ok(login);
        }
        legendary_output(legendary_command()?.args(["get-token", "--bearer", "--json"]))?;
        Self::read()
    }
}

pub fn account() -> Option<String> {
    Login::read().ok().map(|login| login.account_id)
}

pub struct EpicPlaytime {
    login: Login,
}

impl EpicPlaytime {
    pub fn connect() -> Result<Self> {
        let login = Login::fresh().context("reading the Epic login")?;
        Ok(Self { login })
    }

    fn url(&self) -> String {
        format!(
            "{LIBRARY_SERVICE}/library/api/public/playtime/account/{}",
            self.login.account_id
        )
    }

    fn authorized(&self, request: RequestBuilder) -> RequestBuilder {
        request
            .bearer_auth(&self.login.access_token)
            .timeout(TIMEOUT)
    }
}

impl PlaytimeCloud for EpicPlaytime {
    fn account(&self) -> &str {
        &self.login.account_id
    }

    fn totals(&self, _app_ids: &[&str]) -> Result<HashMap<String, u64>> {
        let request = http::blocking_client().get(format!("{}/all", self.url()));
        let totals: Vec<ArtifactTotal> = self.authorized(request).send()?.check()?.json()?;
        Ok(totals
            .into_iter()
            .map(|total| (total.artifact_id, total.total_time))
            .collect())
    }

    fn post(&self, session: &PlaySession) -> Result<u64> {
        let date = |at: DateTime<Utc>| at.to_rfc3339_opts(SecondsFormat::Millis, true);
        let request = http::blocking_client().put(self.url()).json(&json!({
            "machineId": machine_id()?,
            "artifactId": session.app_id,
            "startTime": date(session.started),
            "endTime": date(session.ended),
            "startSegment": true,
            "endSegment": true,
        }));
        self.authorized(request).send()?.check()?;
        Ok(session.secs())
    }
}

fn machine_id() -> Result<String> {
    let path = state_dir().join("epic-machine-id");
    if let Ok(id) = fs_err::read_to_string(&path) {
        return Ok(id);
    }
    let id = fs_err::read_to_string(RANDOM_UUID)?.trim().to_string();
    fs_util::write_atomic(&path, &id)?;
    Ok(id)
}
