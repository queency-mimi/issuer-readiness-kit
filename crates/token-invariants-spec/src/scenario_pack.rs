// SPDX-License-Identifier: Apache-2.0
//! The whole catalogue as one `ScenarioPack` in the kit's shared format
//! (`packages/scenario-pack`), so the dtc-kit runner can load it (INV-015).
//!
//! One scenario per invariant, ids `TI-001..` in catalogue order. The scenarios rest on SEP and
//! OpenZeppelin behaviour, not on DTC requirements, so they carry no profile rows and no trust
//! tag. The dtc-kit runner cannot execute them: the Rust harness does, and `testFile` says where.

use crate::catalogue::{self, Invariant, Status};
use serde_json::{json, Value};

pub const PACK_ID: &str = "token-invariants";
pub const ID_PREFIX: &str = "TI";
pub const SCHEMA_REF: &str = "packages/scenario-pack/schema/scenario-pack.schema.json";
/// Date of the content; bump when scenarios change.
pub const VERSION: &str = "2026-12-03";

fn ticket(i: &Invariant) -> &'static str {
    match i.pack {
        "sep41-core" => "INV-005",
        "oz-allowlist" => "INV-016",
        "oz-blocklist" => "INV-017",
        _ => match &i.id[i.id.len() - 2..] {
            "01" | "02" | "03" | "04" => "INV-019",
            "05" | "06" | "07" | "08" | "09" => "INV-020",
            _ => "INV-021",
        },
    }
}

fn test_file(pack: &str) -> &'static str {
    if pack == "sep41-core" {
        "crates/token-invariants-subject-min/tests/invariants.rs"
    } else {
        "crates/token-invariants-subject-oz/tests/oz.rs"
    }
}

fn scenario(n: usize, i: &Invariant) -> Value {
    let mut s = json!({
        "id": format!("{ID_PREFIX}-{n:03}"),
        "title": format!("{}: {}", i.id, i.title),
        "area": if i.pack == "sep41-core" { "transfer" } else { "control" },
        "tags": if i.pack == "sep57-trex" { vec!["@stellar-sep57"] } else { vec![] },
        "requiresRows": [],
        "onUnknown": "skip",
        "given": [format!("a token under test for the {} pack (basis: {}, level: {})", i.pack, i.basis.as_str(), i.level.as_str())],
        "when": "the token-invariants harness runs the pack's actions against the token",
        "then": [i.statement],
        "status": if i.status == Status::Implemented { "implemented" } else { "catalogue" },
        "ticket": ticket(i),
    });
    if i.status == Status::Implemented {
        s["testFile"] = json!(test_file(i.pack));
    }
    s
}

/// The pack document. Deterministic.
pub fn scenario_pack() -> Value {
    let scenarios: Vec<Value> = catalogue::CATALOGUE.iter().enumerate().map(|(n, i)| scenario(n + 1, i)).collect();
    json!({
        "packFormat": "2",
        "packId": PACK_ID,
        "idPrefix": ID_PREFIX,
        "version": VERSION,
        "title": "Token invariants for SEP-41, SEP-57 and OpenZeppelin allowlist/blocklist tokens",
        "profile": "dtc-stellar",
        "disclaimer": "Property tests, not an audit or certification. These scenarios state SEP and OpenZeppelin behaviour; they assert no DTC requirement.",
        "scenarios": scenarios,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_scenario_per_invariant_with_stable_ids() {
        let doc = scenario_pack();
        let scenarios = doc["scenarios"].as_array().unwrap();
        assert_eq!(scenarios.len(), catalogue::CATALOGUE.len());
        assert_eq!(scenarios.len(), 61);
        for (n, (s, i)) in scenarios.iter().zip(catalogue::CATALOGUE).enumerate() {
            assert_eq!(s["id"], format!("TI-{:03}", n + 1));
            assert!(s["title"].as_str().unwrap().starts_with(i.id));
        }
    }

    #[test]
    fn the_committed_pack_is_current() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/token-invariants/packs/token-invariants.pack.json");
        let committed: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("committed pack")).expect("JSON");
        assert_eq!(committed, scenario_pack(), "run: cargo run -p sik-token-invariants-cli -- export-scenarios > {path}");
    }
}
