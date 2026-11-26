// SPDX-License-Identifier: Apache-2.0
//! Offline tests over the captured 20-ledger pubnet slice
//! `fixtures/lake/slice-001` (ledgers 65290000-65290019, see its provenance).

use hal_core::error::ErrorCode;
use hal_sources::decode;
use hal_sources::HttpLake;
use hal_state::index::{Resolved, StateIndex};
use hal_state::{fork, query, server};
use serde_json::json;
use std::path::PathBuf;
use stellar_xdr::LedgerKey;

const FIRST: u32 = 65_290_000;
const LAST: u32 = 65_290_019;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn lake() -> HttpLake {
    HttpLake::new(format!("file://{}", root().join("fixtures/holders-at-ledger/lake/slice-001").display()), None)
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("hal-state-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_file(&d);
    d
}

fn build_to(name: &str, last: u32, workers: usize, batch: usize) -> StateIndex {
    let _ = name;
    let idx = StateIndex::open_in_memory().unwrap();
    hal_state::ingest::ingest(&idx, &lake(), FIRST, last, workers, batch, false).unwrap();
    idx
}

/// One 20-ledger index shared by the read-only tests (debug builds decode slowly).
fn shared() -> &'static StateIndex {
    static IDX: std::sync::OnceLock<StateIndex> = std::sync::OnceLock::new();
    IDX.get_or_init(|| build_to("shared", LAST, 4, 32))
}

/// The account key (among the first 400 in key order) with the most versions.
fn busy_key(idx: &StateIndex) -> LedgerKey {
    let mut best: Option<(usize, LedgerKey)> = None;
    let mut seen = 0;
    idx.for_each_key(|k| {
        if k[..4] != [0, 0, 0, 0] {
            return false;
        }
        let key = query::parse_key(&base64_of(k)).unwrap();
        let n = idx.history(&key).unwrap().len();
        if best.as_ref().is_none_or(|(b, _)| n > *b) {
            best = Some((n, key));
        }
        seen += 1;
        seen < 400
    })
    .unwrap();
    best.unwrap().1
}

fn base64_of(k: &[u8]) -> String {
    use stellar_xdr::{Limits, ReadXdr, WriteXdr};
    LedgerKey::from_xdr(k, Limits::none()).unwrap().to_xdr_base64(Limits::none()).unwrap()
}

#[test]
fn slice_decodes_and_preimages_agree_with_reconstructed_state() {
    let idx = shared();
    let s = idx.stats().unwrap();
    assert_eq!((s.first, s.last, s.ledgers), (FIRST, LAST, 20));
    assert!(s.changes_seen > 10_000, "{s:?}");
    assert!(s.preimage_checks > 1_000, "{s:?}");
    assert_eq!(s.preimage_mismatches, 0, "apply order or decode bug: {s:?}");
    assert_eq!(s.unknown_baselines, 0, "{s:?}");
}

#[test]
fn worker_count_and_batch_size_do_not_change_answers() {
    let a = build_to("w1", FIRST + 5, 1, 1);
    let b = build_to("w4", FIRST + 5, 4, 32);
    let (sa, sb) = (a.stats().unwrap(), b.stats().unwrap());
    assert_eq!((sa.versions, sa.changes_seen, sa.preimage_checks), (sb.versions, sb.changes_seen, sb.preimage_checks));
    let keys = hal_state::compare::sample(&a, 5, "determinism").unwrap();
    for at in [FIRST - 1, FIRST + 3, FIRST + 5] {
        assert_eq!(query::resolve(&a, &keys, at, None).unwrap(), query::resolve(&b, &keys, at, None).unwrap());
    }
}

#[test]
fn lookup_follows_history_and_baseline_is_the_preimage() {
    let idx = shared();
    let k = busy_key(idx);
    let h = idx.history(&k).unwrap();
    assert!(h.len() >= 3, "busy key has {} versions", h.len());
    assert_eq!(h[0].0, FIRST - 1, "first record is the baseline at first-1");
    for w in h.windows(2) {
        for at in w[0].0..w[1].0 {
            assert_eq!(idx.lookup(&k, at).unwrap(), w[0].1, "at {at}");
        }
    }
    assert_eq!(idx.lookup(&k, LAST).unwrap(), h.last().unwrap().1);
    assert_eq!(idx.lookup(&k, LAST + 1).unwrap_err().code, ErrorCode::InvalidArgument);
    assert_eq!(idx.lookup(&k, FIRST - 2).unwrap_err().code, ErrorCode::InvalidArgument);
    // The baseline record equals the STATE pre-image of the key's first change.
    let bytes = std::fs::read(root().join("fixtures/holders-at-ledger/lake/slice-001").join(hal_core::lake::object_key(h[1].0))).unwrap();
    let led = decode::decode_ledgers(&bytes).unwrap().remove(0);
    let first_change = led.changes.iter().find(|c| c.key == k).unwrap();
    match (&h[0].1, first_change.kind) {
        (Resolved::Live(e), decode::RawKind::State) => assert_eq!(Some(e), first_change.entry.as_ref()),
        (Resolved::Absent, decode::RawKind::Created) => {}
        other => panic!("unexpected baseline {other:?}"),
    }
}

#[test]
fn untouched_keys_are_unresolved_without_upstream_never_absent() {
    let idx = shared();
    // An account that does not exist on pubnet is not in a 20-ledger change log.
    let k = fork::account_key("GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF").unwrap();
    assert_eq!(idx.lookup(&k, LAST).unwrap(), Resolved::Untouched);
    let r = query::get_ledger_entries(idx, &[query::key_b64(&k)], Some(FIRST), None).unwrap();
    assert!(r.entries.is_empty() && r.absent.is_empty());
    assert_eq!(r.unresolved.len(), 1);
}

#[test]
fn appends_must_be_contiguous_and_hash_chained() {
    let p = tmp("chainerr");
    let idx = StateIndex::open(&p).unwrap(); // on disk: exercises the file backend too
    let load = |s: u32| decode::decode_ledgers(&lake().fetch(s).unwrap()).unwrap();
    idx.append(&load(FIRST)).unwrap();
    assert_eq!(idx.append(&load(FIRST + 2)).unwrap_err().code, ErrorCode::LakeGap);
    let mut bad = load(FIRST + 1);
    bad[0].info.previous_hash[0] ^= 1;
    assert_eq!(idx.append(&bad).unwrap_err().code, ErrorCode::HashMismatch);
    idx.append(&load(FIRST + 1)).unwrap();
    assert_eq!(idx.range().unwrap(), Some((FIRST, FIRST + 1)));
}

#[test]
fn json_rpc_mirrors_get_ledger_entries_with_a_ledger_param() {
    let idx = build_to("rpc", FIRST + 5, 2, 20);
    let k = busy_key(&idx);
    let kb = query::key_b64(&k);
    let ctx = server::Ctx { index: idx, upstream: None };
    const LAST: u32 = FIRST + 5;
    let call = |body: serde_json::Value| server::handle(&ctx, body.to_string().as_bytes());
    let h = call(json!({"jsonrpc":"2.0","id":1,"method":"getHealth"}));
    assert_eq!(h["result"]["oldestLedger"], json!(FIRST - 1));
    assert_eq!(h["result"]["latestLedger"], json!(LAST));
    let l = call(json!({"jsonrpc":"2.0","id":2,"method":"getLatestLedger"}));
    assert_eq!(l["result"]["sequence"], json!(LAST));
    let early = call(json!({"jsonrpc":"2.0","id":3,"method":"getLedgerEntries","params":{"keys":[kb],"ledger":FIRST - 1}}));
    let late = call(json!({"jsonrpc":"2.0","id":4,"method":"getLedgerEntries","params":{"keys":[kb]}}));
    assert_eq!(late["result"]["ledger"], json!(LAST));
    let e0 = &early["result"]["entries"][0];
    let e1 = &late["result"]["entries"][0];
    assert!(e0["lastModifiedLedgerSeq"].as_u64().unwrap() < FIRST as u64);
    assert!(e1["lastModifiedLedgerSeq"].as_u64().unwrap() >= FIRST as u64);
    assert_ne!(e0["xdr"], e1["xdr"]);
    for m in ["key", "xdr", "lastModifiedLedgerSeq", "extXdr"] {
        assert!(e1.get(m).is_some(), "{m}");
    }
    let out_of_window = call(json!({"jsonrpc":"2.0","id":5,"method":"getLedgerEntries","params":{"keys":[kb],"ledger":LAST + 5}}));
    assert_eq!(out_of_window["error"]["code"], json!(-32602));
    assert_eq!(call(json!({"jsonrpc":"2.0","id":6,"method":"nope"}))["error"]["code"], json!(-32601));
    assert_eq!(call(json!({"jsonrpc":"2.0","id":7,"method":"getLedgerEntries","params":{}}))["error"]["code"], json!(-32602));
}

#[test]
fn fork_export_writes_soroban_ledger_snapshot_shape() {
    let idx = shared();
    // Pick an account the slice changed (fee payers always change).
    let mut acct = None;
    idx.for_each_key(|k| {
        if k[..4] == [0, 0, 0, 0] {
            if let LedgerKey::Account(a) = query::parse_key(&base64_of(k)).unwrap() {
                acct = Some(a.account_id.to_string());
                return false;
            }
        }
        true
    })
    .unwrap();
    let req = fork::ForkRequest {
        at: LAST,
        accounts: vec![acct.clone().unwrap()],
        passphrase: hal_core::PUBNET_PASSPHRASE.into(),
        ..Default::default()
    };
    // StateArchival config is untouched in 20 ledgers and there is no upstream: export must say so, not guess.
    let err = fork::export(idx, &req, None).err().expect("settings unresolvable offline");
    assert_eq!(err.code, ErrorCode::LakeUnavailable);
    let req = fork::ForkRequest { archival_override: Some((2_073_600, 17_280, 3_110_400)), ..req };
    let o = fork::export(idx, &req, None).unwrap();
    let snap = &o.snapshot;
    for m in [
        "protocol_version",
        "sequence_number",
        "timestamp",
        "network_id",
        "base_reserve",
        "min_persistent_entry_ttl",
        "min_temp_entry_ttl",
        "max_entry_ttl",
        "ledger_entries",
    ] {
        assert!(snap.get(m).is_some(), "{m}");
    }
    assert_eq!(snap["sequence_number"], json!(LAST));
    assert_eq!(snap["network_id"], json!("7ac33997544e3175d266bd022439b22cdb16508c01163f26e5cb2a3e1045a979"));
    let entries = snap["ledger_entries"].as_array().unwrap();
    assert!(!entries.is_empty());
    assert!(entries[0]["entry"]["data"]["account"].is_object(), "{}", entries[0]);
    assert!(entries[0]["live_until"].is_null());
    assert_eq!(o.provenance["stateArchivalSettingsSource"], json!("override"));
}
