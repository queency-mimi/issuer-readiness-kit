// SPDX-License-Identifier: Apache-2.0
//! Smoke tests: the shipped example validates against the shipped schema, the
//! CLI verifies it, tampering is detected, and unimplemented commands fail with
//! the documented exit code.

use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load(rel: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(root().join(rel)).unwrap()).unwrap()
}

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_holders-at-ledger"))
}

#[test]
fn example_is_valid_against_schema() {
    let schema = load("schemas/holders-at-ledger/holders-snapshot.schema.json");
    let v = jsonschema::validator_for(&schema).expect("schema compiles as draft 2020-12");
    let doc = load("fixtures/holders-at-ledger/examples/holders-snapshot.example.json");
    assert!(v.is_valid(&doc), "{:?}", v.iter_errors(&doc).map(|e| e.to_string()).collect::<Vec<_>>());
}

#[test]
fn schema_rejects_exact_with_an_excluded_class() {
    let schema = load("schemas/holders-at-ledger/holders-snapshot.schema.json");
    let v = jsonschema::validator_for(&schema).unwrap();
    let mut doc = load("fixtures/holders-at-ledger/examples/holders-snapshot.example.json");
    doc["coverage"]["claimableBalance"] = json!({"included": false, "count": 0, "sum": "0", "reason": "not resolved"});
    assert!(!v.is_valid(&doc));
    doc["reconciliation"]["status"] = json!("unreconciled");
    assert!(v.is_valid(&doc));
}

#[test]
fn schema_rejects_json_number_amounts_and_unknown_members() {
    let schema = load("schemas/holders-at-ledger/holders-snapshot.schema.json");
    let v = jsonschema::validator_for(&schema).unwrap();
    let mut doc = load("fixtures/holders-at-ledger/examples/holders-snapshot.example.json");
    doc["holders"][0]["balance"] = json!(500000);
    assert!(!v.is_valid(&doc));
    let mut doc = load("fixtures/holders-at-ledger/examples/holders-snapshot.example.json");
    doc["surprise"] = json!(true);
    assert!(!v.is_valid(&doc));
}

#[test]
fn cli_verifies_the_example() {
    let out = cli()
        .args(["verify", root().join("fixtures/holders-at-ledger/examples/holders-snapshot.example.json").to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("ok sha256:"));
}

#[test]
fn cli_detects_tampering() {
    let mut doc = load("fixtures/holders-at-ledger/examples/holders-snapshot.example.json");
    doc["holders"][2]["balance"] = json!("5000001");
    let dir = std::env::temp_dir().join(format!("hal-smoke-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("tampered.json");
    std::fs::write(&p, serde_json::to_vec(&doc).unwrap()).unwrap();
    let out = cli().args(["verify", p.to_str().unwrap()]).output().unwrap();
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("E_SCHEMA_VIOLATION") || err.contains("E_HASH_MISMATCH"), "{err}");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn unimplemented_commands_exit_70_with_ticket_ids() {
    let out = cli().args(["resolve-time", "--at", "2026-01-01T00:00:00Z"]).output().unwrap();
    assert_eq!(out.status.code(), Some(70));
    assert!(String::from_utf8_lossy(&out.stderr).contains("HAL-004"));
    let out = cli().args(["resolve-time", "--at", "2026-01-01"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2), "date-only input must be rejected");
}

#[test]
fn lake_url_matches_verified_layout() {
    let out = cli().args(["lake-url", "60559443"]).output().unwrap();
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "https://aws-public-blockchain.s3.amazonaws.com/v1.1/stellar/ledgers/pubnet/FC642BFF--60544000-60607999/FC63EFAC--60559443.xdr.zst"
    );
}

#[test]
fn snapshot_batch_validates_the_plan_before_opening_the_index() {
    let dir = std::env::temp_dir().join(format!("hal-smoke-batch-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let run = |plan: &str| {
        let p = dir.join("plan.json");
        std::fs::write(&p, plan).unwrap();
        let missing_index = dir.join("no-such-index.redb");
        cli()
            .args(["snapshot-batch", "--plan", p.to_str().unwrap(), "--index", missing_index.to_str().unwrap(), "--out-dir"])
            .arg(dir.join("out"))
            .output()
            .unwrap()
    };
    let out = run(r#"{"items":[{"asset":"nope","ledgers":[1]}]}"#);
    assert_eq!(out.status.code(), Some(2), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stderr).contains("E_INVALID_ASSET"));
    let out = run(r#"{"items":[{"asset":"native","ledgers":[]}]}"#);
    assert_eq!(out.status.code(), Some(2), "an item without ledgers is rejected");
    let out = run("not json");
    assert_eq!(out.status.code(), Some(2));
    assert!(!dir.join("no-such-index.redb").exists(), "the index is not created by a rejected plan");
    std::fs::remove_dir_all(dir).ok();
}
