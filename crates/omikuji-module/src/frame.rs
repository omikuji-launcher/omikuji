//! The wire format between Omikuji and a module.
//!
//! A frame starts with a little-endian `u32` length.
//! That many bytes of json follow and the raw body comes after them.
//! Modules don't need it unless they talk to the host by hand.

use anyhow::{Context, Result};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Builds a frame from a json head and a raw body.
pub fn encode(head: &impl Serialize, body: &[u8]) -> Result<Vec<u8>> {
    let head = serde_json::to_vec(head)?;
    let mut out = Vec::with_capacity(4 + head.len() + body.len());
    out.extend(u32::try_from(head.len())?.to_le_bytes());
    out.extend(head);
    out.extend_from_slice(body);
    Ok(out)
}

/// Splits a frame into its parsed head and its raw body.
pub fn decode<T: DeserializeOwned>(frame: &[u8]) -> Result<(T, &[u8])> {
    let (len, rest) = frame.split_first_chunk::<4>().context("frame too short")?;
    let (head, body) = rest
        .split_at_checked(u32::from_le_bytes(*len) as usize)
        .context("frame shorter than its header says")?;
    Ok((serde_json::from_slice(head)?, body))
}
