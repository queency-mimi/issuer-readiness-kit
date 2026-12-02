// SPDX-License-Identifier: Apache-2.0
//! Read-only HTTP with per-host pacing, retries and an on-disk cache.
//!
//! Pacing follows the session rules (docs/SESSION_BUILD_2026-11-03.md rule 7):
//! RPC <= 2 req/s, Stellar Expert 1 per 2 s, GitHub raw 1 per 2 s, data lake 4 req/s.
//! Only GET and JSON-RPC POSTs of read methods are issued; the RPC wrapper
//! refuses `sendTransaction` by construction (no method for it exists).

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const USER_AGENT: &str = "sik-token-invariants-census/0.1 (read-only research; no writes)";

pub struct Http {
    agent: ureq::Agent,
    last: HashMap<String, Instant>,
    cache_dir: PathBuf,
    pub requests: u64,
}

fn host_of(url: &str) -> String {
    url.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or("").to_string()
}

fn min_interval(host: &str) -> Duration {
    if host.contains("stellar.expert") || host.contains("githubusercontent") || host.contains("github.com") {
        Duration::from_millis(2000)
    } else if host.contains("amazonaws.com") {
        Duration::from_millis(250)
    } else {
        Duration::from_millis(500)
    }
}

impl Http {
    pub fn new(cache_dir: &Path) -> Http {
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(60)).user_agent(USER_AGENT).build();
        std::fs::create_dir_all(cache_dir).ok();
        Http { agent, last: HashMap::new(), cache_dir: cache_dir.to_path_buf(), requests: 0 }
    }

    fn pace(&mut self, url: &str) {
        let h = host_of(url);
        let gap = min_interval(&h);
        if let Some(t) = self.last.get(&h) {
            let el = t.elapsed();
            if el < gap {
                std::thread::sleep(gap - el);
            }
        }
        self.last.insert(h, Instant::now());
    }

    fn cache_path(&self, key: &str, ext: &str) -> PathBuf {
        let h = hex::encode(Sha256::digest(key.as_bytes()));
        self.cache_dir.join(format!("{}.{ext}", &h[..32]))
    }

    /// GET bytes; `cache` keeps the body on disk (immutable resources only). `Ok(None)` on 404.
    pub fn get_bytes(&mut self, url: &str, cache: bool) -> Result<Option<Vec<u8>>, String> {
        let p = self.cache_path(url, "bin");
        if cache {
            if let Ok(b) = std::fs::read(&p) {
                return Ok(Some(b));
            }
        }
        for attempt in 0..4 {
            self.pace(url);
            self.requests += 1;
            match self.agent.get(url).call() {
                Ok(resp) => {
                    let mut buf = vec![];
                    std::io::Read::read_to_end(&mut resp.into_reader(), &mut buf).map_err(|e| e.to_string())?;
                    if cache {
                        std::fs::write(&p, &buf).ok();
                    }
                    return Ok(Some(buf));
                }
                Err(ureq::Error::Status(404, _)) | Err(ureq::Error::Status(403, _)) => return Ok(None),
                Err(ureq::Error::Status(code, _)) if code == 429 || code >= 500 => {
                    std::thread::sleep(Duration::from_secs(2u64 << attempt));
                }
                Err(e) if attempt < 3 => {
                    eprintln!("warn: GET {url}: {e}; retrying");
                    std::thread::sleep(Duration::from_secs(2u64 << attempt));
                }
                Err(e) => return Err(format!("GET {url}: {e}")),
            }
        }
        Err(format!("GET {url}: gave up after retries"))
    }

    pub fn get_json(&mut self, url: &str, cache: bool) -> Result<Value, String> {
        let b = self.get_bytes(url, cache)?.ok_or_else(|| format!("GET {url}: not found"))?;
        serde_json::from_slice(&b).map_err(|e| format!("GET {url}: bad JSON: {e}"))
    }

    fn rpc_post(&mut self, url: &str, body: &Value) -> Result<Value, String> {
        for attempt in 0..4 {
            self.pace(url);
            self.requests += 1;
            match self.agent.post(url).set("content-type", "application/json").send_json(body.clone()) {
                Ok(resp) => return resp.into_json::<Value>().map_err(|e| e.to_string()),
                Err(ureq::Error::Status(code, _)) if code == 429 || code >= 500 => {
                    std::thread::sleep(Duration::from_secs(2u64 << attempt));
                }
                Err(e) if attempt < 3 => {
                    eprintln!("warn: RPC {url}: {e}; retrying");
                    std::thread::sleep(Duration::from_secs(2u64 << attempt));
                }
                Err(e) => return Err(format!("RPC {url}: {e}")),
            }
        }
        Err(format!("RPC {url}: gave up after retries"))
    }
}

/// stellar-rpc client restricted to read methods.
pub struct Rpc<'a> {
    pub http: &'a mut Http,
    pub url: String,
}

#[derive(Debug, Clone, Copy)]
pub enum ReadMethod {
    GetHealth,
    GetLatestLedger,
    GetLedgerEntries,
    GetEvents,
    SimulateTransaction,
}

impl ReadMethod {
    fn name(self) -> &'static str {
        match self {
            ReadMethod::GetHealth => "getHealth",
            ReadMethod::GetLatestLedger => "getLatestLedger",
            ReadMethod::GetLedgerEntries => "getLedgerEntries",
            ReadMethod::GetEvents => "getEvents",
            ReadMethod::SimulateTransaction => "simulateTransaction",
        }
    }
}

impl Rpc<'_> {
    /// Returns `result`, or `Err(message)` for a JSON-RPC error.
    pub fn call(&mut self, m: ReadMethod, params: Value) -> Result<Value, String> {
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": m.name(), "params": params});
        let url = self.url.clone();
        let v = self.http.rpc_post(&url, &body)?;
        if let Some(e) = v.get("error") {
            return Err(format!("{} error: {}", m.name(), e));
        }
        v.get("result").cloned().ok_or_else(|| format!("{}: no result", m.name()))
    }
}

/// UTC timestamp `YYYY-MM-DDTHH:MM:SSZ` without a date library (civil-from-days, H. Hinnant).
pub fn utc_now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    utc_from_unix(secs)
}

pub fn utc_from_unix(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, (rem % 3600) / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_formatting() {
        assert_eq!(utc_from_unix(0), "1970-01-01T00:00:00Z");
        // 1793736584 is the closeTime of mainnet ledger 65290109 (RPC getLatestLedger, 2026-11-03).
        assert_eq!(utc_from_unix(1_793_736_584), "2026-11-03T20:09:44Z");
        assert_eq!(host_of("https://api.stellar.expert/explorer/public/asset"), "api.stellar.expert");
    }
}
