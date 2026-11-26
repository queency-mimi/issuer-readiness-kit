// SPDX-License-Identifier: Apache-2.0
//! Minimal read-only Stellar RPC client (`getLedgerEntries`, `getLatestLedger`).
//! Used as the upstream for keys the index never saw change, and by the tip
//! comparison (HAL-042). Paced to <= 2 requests/second (session rule 7).

use hal_core::error::{ErrorCode, HalError, Result};
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const DEFAULT_MAINNET_RPC: &str = "https://mainnet.sorobanrpc.com";
/// `getLedgerEntries` accepts at most 200 keys per request.
pub const MAX_KEYS_PER_CALL: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcEntry {
    pub key: String,
    /// base64 `LedgerEntryData`.
    pub xdr: String,
    pub last_modified_ledger_seq: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_until_ledger_seq: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ext_xdr: Option<String>,
}

pub struct RpcClient {
    pub url: String,
    agent: ureq::Agent,
    last_call: Mutex<Option<Instant>>,
    pub min_interval: Duration,
}

fn unavailable(msg: impl Into<String>) -> HalError {
    HalError::new(ErrorCode::ResolverUnavailable, msg)
}

impl RpcClient {
    pub fn new(url: impl Into<String>) -> RpcClient {
        RpcClient {
            url: url.into(),
            agent: hal_sources::http::agent(),
            last_call: Mutex::new(None),
            min_interval: Duration::from_millis(500),
        }
    }

    fn pace(&self) {
        let mut g = self.last_call.lock().unwrap();
        if let Some(t) = *g {
            let el = t.elapsed();
            if el < self.min_interval {
                std::thread::sleep(self.min_interval - el);
            }
        }
        *g = Some(Instant::now());
    }

    pub fn call(&self, method: &str, params: Value) -> Result<Value> {
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let mut last = String::new();
        for attempt in 0..3u64 {
            self.pace();
            match self.agent.post(&self.url).set("User-Agent", hal_sources::http::USER_AGENT).send_json(body.clone()) {
                Ok(resp) => {
                    let v: Value = resp.into_json().map_err(|e| unavailable(format!("{method}: {e}")))?;
                    if let Some(err) = v.get("error") {
                        return Err(unavailable(format!("{method}: RPC error {err}")));
                    }
                    return v.get("result").cloned().ok_or_else(|| unavailable(format!("{method}: no result")));
                }
                Err(e) => {
                    last = e.to_string();
                    std::thread::sleep(Duration::from_secs(attempt + 1));
                }
            }
        }
        Err(unavailable(format!("{method}: {last}")))
    }

    pub fn latest_ledger(&self) -> Result<(u32, u32)> {
        let r = self.call("getLatestLedger", json!({}))?;
        let seq = r["sequence"].as_u64().ok_or_else(|| unavailable("getLatestLedger: sequence"))? as u32;
        let pv = r["protocolVersion"].as_u64().unwrap_or(0) as u32;
        Ok((seq, pv))
    }

    /// `(latestLedger, entries)` for up to 200 base64 keys.
    pub fn get_ledger_entries(&self, keys: &[String]) -> Result<(u32, Vec<RpcEntry>)> {
        let mut entries = Vec::new();
        let mut latest = 0;
        for chunk in keys.chunks(MAX_KEYS_PER_CALL) {
            let r = self.call("getLedgerEntries", json!({"keys": chunk, "xdrFormat": "base64"}))?;
            latest = r["latestLedger"].as_u64().ok_or_else(|| unavailable("getLedgerEntries: latestLedger"))? as u32;
            if let Some(arr) = r["entries"].as_array() {
                for e in arr {
                    entries.push(serde_json::from_value(e.clone()).map_err(|e| unavailable(format!("getLedgerEntries entry: {e}")))?);
                }
            }
        }
        Ok((latest, entries))
    }
}
