// SPDX-License-Identifier: Apache-2.0
//! HAL-048: batch snapshots over the captured 20-ledger pubnet slice
//! `fixtures/lake/slice-001` (ledgers 65290000-65290019). A batch must give
//! exactly the documents (hashes and provenance included) that one-by-one
//! `snapshot` calls give, while scanning the lake for RC-03 events only once.

use hal_core::asset::AssetId;
use hal_core::error::ErrorCode;
use hal_sources::HttpLake;
use hal_state::holders::{self, EventDeltas, SnapshotRequest};
use hal_state::index::StateIndex;
use std::collections::BTreeMap;
use std::path::PathBuf;

const FIRST: u32 = 65_290_000;
const LAST: u32 = 65_290_019;

fn lake() -> HttpLake {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    HttpLake::new(format!("file://{}", root.join("fixtures/holders-at-ledger/lake/slice-001").display()), None)
}

fn shared() -> &'static StateIndex {
    static IDX: std::sync::OnceLock<StateIndex> = std::sync::OnceLock::new();
    IDX.get_or_init(|| {
        let idx = StateIndex::open_in_memory().unwrap();
        hal_state::ingest::ingest(&idx, &lake(), FIRST, LAST, 4, 32, false).unwrap();
        idx
    })
}

fn shared_deltas() -> &'static EventDeltas {
    static D: std::sync::OnceLock<EventDeltas> = std::sync::OnceLock::new();
    D.get_or_init(|| EventDeltas::scan(&lake(), None, FIRST, LAST, 3).unwrap())
}

/// The `n` classic assets with the most trustline keys in the slice.
fn busiest_assets(idx: &StateIndex, n: usize) -> Vec<AssetId> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for k in idx.keys_with_prefix(&1u32.to_be_bytes(), usize::MAX).unwrap() {
        if let Some(hal_sources::Entry::Trustline { asset, .. }) = hal_sources::decode::removed_entry(&k) {
            if !asset.starts_with("pool:") {
                *counts.entry(asset).or_default() += 1;
            }
        }
    }
    let mut v: Vec<(String, usize)> = counts.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.into_iter().take(n).map(|(a, _)| AssetId::parse(&a).unwrap()).collect()
}

#[test]
fn event_deltas_prefix_sums_equal_direct_scans() {
    let d = shared_deltas();
    let lake = lake();
    let busy: Vec<String> = d.contracts().take(3).cloned().collect();
    assert!(!busy.is_empty(), "the slice has SAC/SEP-41 mint, burn or clawback events");
    for c in &busy {
        for at in [FIRST, FIRST + 7, LAST] {
            assert_eq!(d.net(c, FIRST, at), Some(holders::sac_event_delta(&lake, c, FIRST, at).unwrap()), "{c} at {at}");
        }
    }
    // Outside the scanned range there is no answer, never a guess.
    assert_eq!(d.net(&busy[0], FIRST, LAST + 1), None);
    assert_eq!(d.net(&busy[0], FIRST - 1, LAST), None);
    // A contract that emitted nothing nets to zero inside the range.
    assert_eq!(d.net("CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAD2KM", FIRST, LAST), Some(0));
}

#[test]
fn restricted_scan_keeps_only_the_requested_contracts() {
    let all = shared_deltas();
    let one: String = all.contracts().next().cloned().expect("at least one contract");
    let only = EventDeltas::scan(&lake(), Some(&[one.clone()].into_iter().collect()), FIRST, LAST, 2).unwrap();
    assert_eq!(only.contracts().cloned().collect::<Vec<_>>(), vec![one.clone()]);
    assert_eq!(only.net(&one, FIRST, LAST), all.net(&one, FIRST, LAST));
}

#[test]
fn batch_snapshots_equal_single_snapshots() {
    let idx = shared();
    let lake = lake();
    let assets = busiest_assets(idx, 3);
    assert_eq!(assets.len(), 3);
    let mut reqs = Vec::new();
    for a in &assets {
        for at in [FIRST - 1, FIRST + 7, LAST] {
            for asserted_new in [false, true] {
                reqs.push(SnapshotRequest { asset: a.clone(), at, baseline: None, lake: Some(&lake), asserted_new });
            }
        }
    }
    let batch = holders::snapshot_batch(idx, &reqs, 3).unwrap();
    assert_eq!(batch.len(), reqs.len());
    let mut compared = 0;
    let mut unreconciled_or_mismatch = 0;
    for (r, b) in reqs.iter().zip(batch) {
        match (holders::snapshot(idx, r), b) {
            (Ok(s), Ok(b)) => {
                assert_eq!(s.to_value().unwrap(), b.to_value().unwrap(), "{} at {}", r.asset.canonical(), r.at);
                // The whole document, provenance included, must be writable in canonical form.
                hal_core::canonical::canonical_bytes(&b.to_value().unwrap()).unwrap();
                if b.reconciliation.status != hal_core::snapshot::ReconStatus::Exact {
                    unreconciled_or_mismatch += 1;
                }
                compared += 1;
            }
            (Err(e1), Err(e2)) => assert_eq!(e1.code, e2.code),
            (s, b) => panic!("single {:?} vs batch {:?} for {} at {}", s.map(|_| ()), b.map(|_| ()), r.asset.canonical(), r.at),
        }
    }
    assert!(compared >= 9, "most requests produce a document ({compared})");
    assert!(unreconciled_or_mismatch > 0, "the non-exact path is exercised");
}

#[test]
fn batch_reports_errors_per_item() {
    let idx = shared();
    let lake = lake();
    let a = busiest_assets(idx, 1).remove(0);
    let reqs = vec![
        SnapshotRequest { asset: a.clone(), at: LAST + 1, baseline: None, lake: Some(&lake), asserted_new: false },
        SnapshotRequest { asset: a, at: LAST, baseline: None, lake: Some(&lake), asserted_new: false },
    ];
    let out = holders::snapshot_batch(idx, &reqs, 1).unwrap();
    assert_eq!(out[0].as_ref().unwrap_err().code, ErrorCode::InvalidArgument);
    assert!(out[1].is_ok());
}
