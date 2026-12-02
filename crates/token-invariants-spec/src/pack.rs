// SPDX-License-Identifier: Apache-2.0
//! Export of an invariant pack as JSON (`schemas/invariant-pack.schema.json`).
//!
//! This is OUR export format. dtc-kit/conformance owns the `ScenarioPack`
//! contract (docs/ARCHITECTURE.md "Cross-project contracts"); until that
//! schema exists the export carries `mapping.scenarioPack = "unmapped"` and a
//! dtc-kit adapter translates (SPEC section 6). We do not define a runner.

use crate::catalogue::{self, Invariant};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

pub const FORMAT: &str = "sik.invariant-pack";
pub const FORMAT_VERSION: &str = "0.1.0";
/// Version of every pack's content. 0.2.0 (2026-11-08): SEP-57, allowlist and blocklist
/// invariants implemented; IV-S41-02/06 fixed to the observed behaviour (INV-009).
pub const PACK_VERSION: &str = "0.2.0";

const SEP41_SCENARIOS: &str = include_str!("../scenarios/sep41-core.json");

#[derive(Debug, thiserror::Error)]
pub enum PackError {
    #[error("unknown pack {0:?}; known: sep41-core, sep57-trex, oz-allowlist, oz-blocklist")]
    UnknownPack(String),
    #[error("scenario file is not valid JSON: {0}")]
    BadScenarios(String),
}

/// Scenarios shipped for a pack (empty for packs without curated scenarios yet).
pub fn scenarios(pack: &str) -> Result<Vec<Value>, PackError> {
    match pack {
        "sep41-core" => serde_json::from_str(SEP41_SCENARIOS).map_err(|e| PackError::BadScenarios(e.to_string())),
        "sep57-trex" | "oz-allowlist" | "oz-blocklist" => Ok(vec![]),
        other => Err(PackError::UnknownPack(other.to_string())),
    }
}

fn spec_refs(pack: &str) -> Vec<Value> {
    let sep41 = json!({"standard": "SEP-41", "version": "0.5.2", "repo": "stellar/stellar-protocol", "path": "ecosystem/sep-0041.md", "commit": "4db3e802b2929c865a27bd43f2544c979150137d"});
    let sep57 = json!({"standard": "SEP-57", "version": "0.4.0", "repo": "stellar/stellar-protocol", "path": "ecosystem/sep-0057.md", "commit": "2b45c64ef4efee873a405fb261113b13bc381758"});
    let oz = json!({"standard": "OpenZeppelin stellar-contracts", "version": "0.8.0", "repo": "OpenZeppelin/stellar-contracts", "path": "packages/tokens", "commit": "ddc327eb92d63709436da3a8455f641c2d5476c5"});
    match pack {
        "sep41-core" => vec![sep41],
        "sep57-trex" => vec![sep57, sep41, oz],
        _ => vec![oz, sep41],
    }
}

fn invariant_json(i: &Invariant, scenario_ids: &[String]) -> Value {
    json!({
        "id": i.id,
        "title": i.title,
        "statement": i.statement,
        "basis": i.basis.as_str(),
        "level": i.level.as_str(),
        "status": i.status.as_str(),
        "source": i.source,
        "kind": "property",
        "scenarios": scenario_ids,
    })
}

/// Canonical bytes: compact JSON with object keys sorted (serde_json's default
/// map is a BTreeMap), integers only. Keys in this format are ASCII, so this
/// equals RFC 8785 for our documents. A test guards the no-float rule.
fn canonical(v: &Value) -> Vec<u8> {
    serde_json::to_vec(v).expect("serialising a Value cannot fail")
}

/// Build the export document for `pack`, with `contentHash` filled.
pub fn export(pack: &str) -> Result<Value, PackError> {
    let title =
        catalogue::PACKS.iter().find(|(p, _)| *p == pack).map(|(_, t)| *t).ok_or_else(|| PackError::UnknownPack(pack.to_string()))?;
    let scs = scenarios(pack)?;
    let invariants: Vec<Value> = catalogue::in_pack(pack)
        .map(|i| {
            let ids: Vec<String> =
                scs.iter().filter(|s| s["invariant"] == i.id).filter_map(|s| s["id"].as_str().map(str::to_string)).collect();
            invariant_json(i, &ids)
        })
        .collect();
    let mut doc = Map::new();
    doc.insert("format".into(), json!(FORMAT));
    doc.insert("formatVersion".into(), json!(FORMAT_VERSION));
    doc.insert("pack".into(), json!({"id": pack, "title": title, "version": PACK_VERSION}));
    doc.insert("specRefs".into(), Value::Array(spec_refs(pack)));
    doc.insert("actors".into(), json!(["alice", "bob", "carol", "spender", "admin"]));
    doc.insert(
        "tags".into(),
        json!(match pack {
            "sep41-core" => vec!["@sep41"],
            "sep57-trex" => vec!["@stellar-sep57", "@sep41"],
            "oz-allowlist" => vec!["@oz-allowlist", "@sep41"],
            _ => vec!["@oz-blocklist", "@sep41"],
        }),
    );
    doc.insert("invariants".into(), Value::Array(invariants));
    doc.insert("scenarios".into(), Value::Array(scs));
    doc.insert(
        "mapping".into(),
        json!({"scenarioPack": "unmapped", "note": "dtc-kit/conformance has not published the ScenarioPack schema; see SPEC section 6"}),
    );
    let mut v = Value::Object(doc);
    let hash = format!("sha256:{}", hex::encode(Sha256::digest(canonical(&v))));
    v.as_object_mut().expect("object").insert("contentHash".into(), json!(hash));
    Ok(v)
}

/// Recompute `contentHash` of an exported document.
pub fn verify_hash(doc: &Value) -> bool {
    let Some(want) = doc.get("contentHash").and_then(Value::as_str) else { return false };
    let mut d = doc.clone();
    d.as_object_mut().map(|o| o.remove("contentHash"));
    format!("sha256:{}", hex::encode(Sha256::digest(canonical(&d)))) == want
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pack_exports_and_hash_verifies() {
        for (p, _) in catalogue::PACKS {
            let d = export(p).unwrap();
            assert!(verify_hash(&d), "{p}");
            assert!(!d["invariants"].as_array().unwrap().is_empty());
        }
    }

    #[test]
    fn export_is_deterministic() {
        assert_eq!(export("sep41-core").unwrap(), export("sep41-core").unwrap());
    }

    #[test]
    fn tampering_breaks_the_hash() {
        let mut d = export("sep41-core").unwrap();
        d["pack"]["version"] = json!("9.9.9");
        assert!(!verify_hash(&d));
    }

    #[test]
    fn scenarios_reference_known_invariants_and_have_no_floats() {
        for s in scenarios("sep41-core").unwrap() {
            let inv = s["invariant"].as_str().unwrap();
            assert!(catalogue::find(inv).is_some(), "{inv}");
            assert!(!s.to_string().contains('.'), "floats or dots in scenario {}", s["id"]);
        }
    }

    #[test]
    fn unknown_pack_is_an_error() {
        assert!(matches!(export("nope"), Err(PackError::UnknownPack(_))));
    }
}
