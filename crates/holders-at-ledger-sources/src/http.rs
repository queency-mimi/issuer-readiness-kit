// SPDX-License-Identifier: Apache-2.0
//! Read-only access to the public Galexie ledger lake (SPEC 5.1, HAL-008).
//!
//! * `https://...` base: anonymous GETs against the AWS Open Data bucket.
//! * `file:///dir` base: a local mirror laid out exactly like the bucket
//!   (`<dir>/v1.1/stellar/ledgers/pubnet/<PART>/<FILE>.xdr.zst`), used by the
//!   offline tests and by `scripts/capture-lake-slice.sh`.
//!
//! Objects are cached under `cache_dir` keyed by sequence. Nothing here writes
//! to the network.

use hal_core::error::{ErrorCode, HalError, Result};
use hal_core::lake;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// User-Agent sent on every request (SPEC 6.2 asks for a descriptive one).
pub const USER_AGENT: &str = concat!("sik-holders-at-ledger/", env!("CARGO_PKG_VERSION"), " (read-only research tool)");

/// Refuse objects larger than this unless `allow_large` (HAL-008 guard).
pub const MAX_OBJECT_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct HttpLake {
    /// `https://aws-public-blockchain.s3.amazonaws.com` or `file:///abs/dir`.
    pub bucket_url: String,
    pub cache_dir: Option<PathBuf>,
    pub allow_large: bool,
    /// Which network's ledgers to read (default pubnet).
    pub network: lake::LakeNetwork,
    agent: ureq::Agent,
}

fn lake_err(msg: impl Into<String>) -> HalError {
    HalError::new(ErrorCode::LakeUnavailable, msg)
}

/// Blocking GET with bounded retries (3 tries, 1 s / 2 s back-off; honours `Retry-After`).
pub fn http_get(agent: &ureq::Agent, url: &str) -> Result<Option<Vec<u8>>> {
    let mut last = String::new();
    for attempt in 0..3u64 {
        match agent.get(url).set("User-Agent", USER_AGENT).call() {
            Ok(resp) => {
                let mut buf = Vec::new();
                resp.into_reader()
                    .take((MAX_OBJECT_BYTES * 4) as u64)
                    .read_to_end(&mut buf)
                    .map_err(|e| lake_err(format!("{url}: read body: {e}")))?;
                return Ok(Some(buf));
            }
            Err(ureq::Error::Status(404, _)) => return Ok(None),
            Err(ureq::Error::Status(code, resp)) => {
                let wait = resp.header("Retry-After").and_then(|v| v.parse::<u64>().ok()).unwrap_or(attempt + 1);
                last = format!("HTTP {code}");
                if code == 429 || code >= 500 {
                    std::thread::sleep(Duration::from_secs(wait.min(30)));
                    continue;
                }
                return Err(lake_err(format!("{url}: {last}")));
            }
            Err(e) => {
                last = e.to_string();
                std::thread::sleep(Duration::from_secs(attempt + 1));
            }
        }
    }
    Err(lake_err(format!("{url}: {last} (after 3 tries)")))
}

pub fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(15)).timeout(Duration::from_secs(60)).build()
}

impl HttpLake {
    pub fn new(bucket_url: impl Into<String>, cache_dir: Option<PathBuf>) -> HttpLake {
        HttpLake {
            bucket_url: bucket_url.into().trim_end_matches('/').to_string(),
            cache_dir,
            allow_large: false,
            network: lake::PUBNET,
            agent: agent(),
        }
    }

    /// Read another network's ledgers.
    pub fn on(mut self, network: lake::LakeNetwork) -> HttpLake {
        self.network = network;
        self
    }

    /// The public pubnet lake with a cache directory.
    pub fn public(cache_dir: Option<PathBuf>) -> HttpLake {
        HttpLake::new(lake::BUCKET_URL, cache_dir)
    }

    fn key(&self, seq: u32) -> String {
        lake::object_key_in(self.network.prefix, seq)
    }

    fn local_root(&self) -> Option<PathBuf> {
        self.bucket_url.strip_prefix("file://").map(PathBuf::from)
    }

    fn cache_path(&self, seq: u32) -> Option<PathBuf> {
        self.cache_dir.as_ref().map(|d| d.join(self.key(seq)))
    }

    /// Compressed object bytes for one ledger (one `LedgerCloseMetaBatch`).
    /// `E_LAKE_GAP` if the object does not exist.
    pub fn fetch(&self, seq: u32) -> Result<Vec<u8>> {
        if let Some(p) = self.cache_path(seq) {
            if let Ok(b) = std::fs::read(&p) {
                return Ok(b);
            }
        }
        let bytes = if let Some(root) = self.local_root() {
            match std::fs::read(root.join(self.key(seq))) {
                Ok(b) => b,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    return Err(HalError::new(ErrorCode::LakeGap, format!("ledger {seq} not in local mirror {}", root.display())))
                }
                Err(e) => return Err(lake_err(format!("{}: {e}", root.display()))),
            }
        } else {
            let url = format!("{}/{}", self.bucket_url, self.key(seq));
            http_get(&self.agent, &url)?.ok_or_else(|| HalError::new(ErrorCode::LakeGap, format!("ledger {seq}: 404 at {url}")))?
        };
        if bytes.len() > MAX_OBJECT_BYTES && !self.allow_large {
            return Err(lake_err(format!("ledger {seq}: object is {} bytes (> {MAX_OBJECT_BYTES}); pass allow_large", bytes.len())));
        }
        if bytes.len() < 4 || bytes[..4] != [0x28, 0xB5, 0x2F, 0xFD] {
            return Err(HalError::new(ErrorCode::XdrDecode, format!("ledger {seq}: not a zstd frame")));
        }
        if let Some(p) = self.cache_path(seq) {
            write_atomic(&p, &bytes)?;
        }
        Ok(bytes)
    }

    /// Newest ledger in the lake: first common prefix of a delimiter listing
    /// (newest partition, reversed numbering), then its first key.
    pub fn head(&self) -> Result<u32> {
        if let Some(root) = self.local_root() {
            return local_head(&root, self.network.prefix);
        }
        let list = |prefix: &str, delimiter: bool| -> Result<String> {
            let mut url = format!("{}/?list-type=2&max-keys=2&prefix={}", self.bucket_url, prefix);
            if delimiter {
                url.push_str("&delimiter=%2F");
            }
            let body = http_get(&self.agent, &url)?.ok_or_else(|| lake_err(format!("{url}: 404")))?;
            String::from_utf8(body).map_err(|_| lake_err("listing is not UTF-8"))
        };
        let top = list(&format!("{}/", self.network.prefix), true)?;
        let part =
            xml_values(&top, "Prefix").into_iter().find(|p| p.contains("--")).ok_or_else(|| lake_err("no partition prefix in listing"))?;
        let inner = list(&part, false)?;
        let key = xml_values(&inner, "Key").into_iter().next().ok_or_else(|| lake_err("empty newest partition"))?;
        parse_key_sequence(&key).ok_or_else(|| lake_err(format!("cannot parse key {key}")))
    }
}

fn write_atomic(p: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| lake_err(format!("{}: {e}", d.display())))?;
    }
    let tmp = p.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, bytes).map_err(|e| lake_err(format!("{}: {e}", tmp.display())))?;
    std::fs::rename(&tmp, p).map_err(|e| lake_err(format!("{}: {e}", p.display())))
}

fn local_head(root: &Path, prefix: &str) -> Result<u32> {
    let dir = root.join(prefix);
    let mut best: Option<u32> = None;
    let parts = std::fs::read_dir(&dir).map_err(|e| lake_err(format!("{}: {e}", dir.display())))?;
    for part in parts.flatten() {
        for f in std::fs::read_dir(part.path()).into_iter().flatten().flatten() {
            if let Some(s) = parse_key_sequence(&f.file_name().to_string_lossy()) {
                best = Some(best.map_or(s, |b| b.max(s)));
            }
        }
    }
    best.ok_or_else(|| lake_err(format!("no ledger objects under {}", dir.display())))
}

/// `.../FC1C983E--65234881.xdr.zst` -> 65234881.
pub fn parse_key_sequence(key: &str) -> Option<u32> {
    let file = key.rsplit('/').next()?;
    let rest = file.strip_suffix(".xdr.zst")?;
    rest.split_once("--")?.1.parse().ok()
}

fn xml_values(xml: &str, tag: &str) -> Vec<String> {
    let (open, close) = (format!("<{tag}>"), format!("</{tag}>"));
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        let Some(j) = after.find(&close) else { break };
        out.push(after[..j].to_string());
        rest = &after[j + close.len()..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_object_keys() {
        assert_eq!(parse_key_sequence(&lake::object_key(65_234_881)), Some(65_234_881));
        assert_eq!(parse_key_sequence("v1.1/stellar/ledgers/pubnet/.config.json"), None);
    }

    #[test]
    fn xml_listing_values() {
        let xml = "<ListBucketResult><CommonPrefixes><Prefix>a/FC1CE1FF--65216000-65279999/</Prefix></CommonPrefixes><Contents><Key>k1</Key></Contents><Contents><Key>k2</Key></Contents></ListBucketResult>";
        assert_eq!(xml_values(xml, "Key"), vec!["k1", "k2"]);
        assert_eq!(xml_values(xml, "Prefix"), vec!["a/FC1CE1FF--65216000-65279999/"]);
    }

    #[test]
    fn missing_local_object_is_a_gap() {
        let dir = std::env::temp_dir().join(format!("hal-empty-mirror-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let lake = HttpLake::new(format!("file://{}", dir.display()), None);
        assert_eq!(lake.fetch(5).unwrap_err().code, ErrorCode::LakeGap);
    }
}
