// SPDX-License-Identifier: Apache-2.0
//! SEP-41 token behaviour census (SPEC section 11).
//!
//! Two stages, deliberately separated so the analysis is testable offline:
//!
//! 1. **capture** (network, read-only): enumerate tokens (Stellar Expert public
//!    API, Hubble seed file, a SAC baseline), read contract code/spec and
//!    metadata (stellar-rpc `getLedgerEntries` and `simulateTransaction`, never
//!    `sendTransaction`), sample events (`getEvents`) and pull the matching
//!    ledgers from the public Galexie data lake. Writes one observation file per
//!    token (`obs.rs`), raw XDR inside.
//! 2. **analyze** (offline, pure): decode the observation XDR, classify event
//!    shapes, reconcile event replay against storage diffs per transaction
//!    (the drift detector, INV-024), check the contract spec against SEP-41 and
//!    SEP-57, and render `census.json` + `census.md`.
//!
//! Nothing here signs or submits a transaction.

pub mod analyze;
pub mod capture;
pub mod datalake;
pub mod drift;
pub mod events;
pub mod interface;
pub mod net;
pub mod obs;
pub mod report;
pub mod scval;
pub mod wasm;

/// Format identifiers.
pub const CENSUS_FORMAT: &str = "sik.token-census";
pub const CENSUS_FORMAT_VERSION: &str = "0.1.0";
pub const OBS_FORMAT: &str = "sik.census-observation";
pub const OBS_FORMAT_VERSION: &str = "0.1.0";
pub const POPULATION_FORMAT: &str = "sik.census-population";

/// Load `population.json` (optional) and every `obs/*.json` from a fixtures directory, sorted by file name.
pub fn load(fixtures: &std::path::Path) -> Result<(Option<obs::Population>, Vec<obs::TokenObs>), String> {
    let pop = std::fs::read_to_string(fixtures.join("population.json")).ok().and_then(|s| serde_json::from_str(&s).ok());
    let dir = fixtures.join("obs");
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    let mut out = vec![];
    for f in files {
        let s = std::fs::read_to_string(&f).map_err(|e| e.to_string())?;
        out.push(serde_json::from_str(&s).map_err(|e| format!("{}: {e}", f.display()))?);
    }
    Ok((pop, out))
}
