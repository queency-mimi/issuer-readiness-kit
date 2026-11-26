// SPDX-License-Identifier: Apache-2.0
//! CSV baseline reader (SPEC 7.1, HAL-007). No float parsing anywhere: balances
//! go through `Amount::parse`, which accepts only canonical non-negative integers.

use crate::{BaselineClass, BaselineMeta, BaselineRow, BaselineSource};
use hal_core::amount::Amount;
use hal_core::error::{ErrorCode, HalError, Result};
use std::path::{Path, PathBuf};

pub const HEADER: &str = "class,address,asset,balance,flags,last_modified_ledger";

#[derive(Debug, Clone)]
pub struct CsvBaseline {
    pub path: PathBuf,
    pub meta: BaselineMeta,
    rows: Vec<BaselineRow>,
}

fn bad(path: &Path, line: usize, why: impl std::fmt::Display) -> HalError {
    HalError::new(ErrorCode::BaselineSchema, format!("{}:{line}: {why}", path.display()))
}

impl CsvBaseline {
    /// Open `baseline.csv` and its sidecar `baseline.meta.json` (same directory,
    /// or `<file>.meta.json`).
    pub fn open(path: &Path) -> Result<CsvBaseline> {
        let text =
            std::fs::read_to_string(path).map_err(|e| HalError::new(ErrorCode::BaselineUnavailable, format!("{}: {e}", path.display())))?;
        let meta = read_meta(path)?;
        let mut lines = text.split('\n').enumerate();
        match lines.next() {
            Some((_, h)) if h.trim_end_matches('\r') == HEADER => {}
            _ => return Err(bad(path, 1, format!("header must be exactly {HEADER:?}"))),
        }
        let mut rows = Vec::new();
        for (i, raw) in lines {
            let line = raw.trim_end_matches('\r');
            if line.is_empty() {
                continue;
            }
            if line.contains('"') {
                return Err(bad(path, i + 1, "quoted fields are not allowed"));
            }
            let f: Vec<&str> = line.split(',').collect();
            if f.len() != 6 {
                return Err(bad(path, i + 1, format!("expected 6 fields, got {}", f.len())));
            }
            let class = BaselineClass::parse(f[0]).map_err(|e| bad(path, i + 1, e.message))?;
            let balance = Amount::parse(f[3]).map_err(|_| bad(path, i + 1, format!("balance {:?} is not a non-negative integer", f[3])))?;
            let flags = if f[4].is_empty() { None } else { Some(f[4].parse::<u32>().map_err(|_| bad(path, i + 1, "flags"))?) };
            let last_modified_ledger = f[5].parse::<u32>().map_err(|_| bad(path, i + 1, "last_modified_ledger"))?;
            if last_modified_ledger > meta.as_of_ledger {
                return Err(bad(
                    path,
                    i + 1,
                    format!("last_modified_ledger {last_modified_ledger} is after asOfLedger {}", meta.as_of_ledger),
                ));
            }
            hal_core::strkey::classify(f[1]).map_err(|e| bad(path, i + 1, e.message))?;
            rows.push(BaselineRow { class, address: f[1].to_string(), asset: f[2].to_string(), balance, flags, last_modified_ledger });
        }
        Ok(CsvBaseline { path: path.to_path_buf(), meta, rows })
    }
}

fn read_meta(path: &Path) -> Result<BaselineMeta> {
    let candidates = [path.with_file_name("baseline.meta.json"), PathBuf::from(format!("{}.meta.json", path.display()))];
    let p = candidates
        .iter()
        .find(|p| p.exists())
        .ok_or_else(|| HalError::new(ErrorCode::BaselineSchema, format!("no sidecar baseline.meta.json next to {}", path.display())))?;
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(p).map_err(|e| bad(p, 0, e))?).map_err(|e| bad(p, 0, e))?;
    let as_of_ledger =
        v.get("asOfLedger").and_then(|x| x.as_u64()).and_then(|x| u32::try_from(x).ok()).ok_or_else(|| bad(p, 0, "asOfLedger"))?;
    let source = v.get("source").and_then(|x| x.as_str()).ok_or_else(|| bad(p, 0, "source"))?;
    if !["hubble-csv", "hubble-parquet", "hubble-bigquery", "hal-index"].contains(&source) {
        return Err(bad(p, 0, format!("unknown source {source:?}")));
    }
    v.get("asOfClosedAtUnix").and_then(|x| x.as_u64()).ok_or_else(|| bad(p, 0, "asOfClosedAtUnix"))?;
    Ok(BaselineMeta { as_of_ledger, source: source.to_string() })
}

impl BaselineSource for CsvBaseline {
    fn meta(&self) -> &BaselineMeta {
        &self.meta
    }
    fn rows(&self, asset: &str) -> Result<Vec<BaselineRow>> {
        Ok(self.rows.iter().filter(|r| r.asset == asset).cloned().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/holders-at-ledger/baseline").join(name).join("baseline.csv")
    }

    #[test]
    fn reads_the_mixed_baseline() {
        let b = CsvBaseline::open(&fixture("mixed")).unwrap();
        assert_eq!(b.meta().as_of_ledger, 65_289_000);
        let all: usize =
            ["native", "USDC:GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN"].iter().map(|a| b.rows(a).unwrap().len()).sum();
        assert!(all >= 4);
        assert_eq!(b.rows.len(), 20);
    }

    #[test]
    fn rejects_malformed_files() {
        for name in ["bad-float", "bad-exponent", "bad-negative", "bad-header", "bad-fields", "bad-after-asof"] {
            let e = CsvBaseline::open(&fixture(name)).unwrap_err();
            assert_eq!(e.code, ErrorCode::BaselineSchema, "{name}: {e}");
        }
    }

    #[test]
    fn no_float_parsing_in_this_module() {
        let src = include_str!("csv_baseline.rs");
        let needle = ["f6", "4"].concat();
        assert!(!src.contains(&format!("::<{needle}>")) && !src.contains(&format!(": {needle}")));
    }
}
