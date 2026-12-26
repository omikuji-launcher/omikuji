//! Network access for modules.
//!
//! Requests go through Mitsuki and only `https` urls are allowed.
//! A request times out after 60 seconds and a response body over 64 MiB fails.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

#[cfg(target_arch = "wasm32")]
use crate::guest;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Method {
    Get,
    Post,
}

/// An http request built with [`Request::get`] or [`Request::post`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    pub method: Method,
    pub url: String,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    /// How long Mitsuki waits before it sends the request.
    #[serde(default)]
    pub wait_ms: u64,
    #[serde(skip)]
    pub body: Vec<u8>,
}

/// What the server answered.
/// A response is returned for every status code and [`Response::check`] turns the non-2xx ones into errors.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Response {
    pub status: u16,
    /// The url that was requested.
    #[serde(default)]
    pub url: String,
    #[serde(skip)]
    pub body: Vec<u8>,
}

impl Request {
    pub fn new(method: Method, url: impl Into<String>) -> Self {
        Self {
            method,
            url: url.into(),
            headers: BTreeMap::new(),
            wait_ms: 0,
            body: Vec::new(),
        }
    }

    pub fn get(url: impl Into<String>) -> Self {
        Self::new(Method::Get, url)
    }

    pub fn post(url: impl Into<String>) -> Self {
        Self::new(Method::Post, url)
    }

    /// Appends a query parameter with both parts encoded by [`form_encode`].
    pub fn query(mut self, name: &str, value: &str) -> Self {
        let joint = if self.url.contains('?') { '&' } else { '?' };
        self.url = format!(
            "{}{joint}{}={}",
            self.url,
            form_encode(name),
            form_encode(value)
        );
        self
    }

    pub fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.insert(name.to_string(), value.into());
        self
    }

    /// Waits before the request goes out, for servers that limit how fast they can be asked.
    /// Mitsuki waits 10 seconds at most.
    pub fn wait_ms(mut self, wait_ms: u64) -> Self {
        self.wait_ms = wait_ms;
        self
    }

    pub fn body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    /// Sends the request and waits for the whole response.
    /// It fails when the url isn't https, the request can't be made or the body is too big.
    #[cfg(target_arch = "wasm32")]
    pub fn send(self) -> Result<Response> {
        guest::fetch(&self)
    }
}

/// The url without its query, which can hold keys that don't belong in an error message.
pub fn without_query(url: &str) -> &str {
    url.split('?').next().unwrap_or(url)
}

/// Encodes text the way html forms do.
/// Spaces become `+` and every byte outside `A-Z a-z 0-9 * - . _` becomes `%XX`.
pub fn form_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                (b as char).to_string()
            }
            b' ' => "+".to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

impl Response {
    /// Fails unless the status is 2xx.
    pub fn check(self) -> Result<Self> {
        if !(200..300).contains(&self.status) {
            bail!("{} answered {}", without_query(&self.url), self.status);
        }
        Ok(self)
    }

    /// Parses the body as json.
    pub fn json<T: DeserializeOwned>(&self) -> Result<T> {
        serde_json::from_slice(&self.body)
            .with_context(|| format!("bad json from {}", without_query(&self.url)))
    }
}
