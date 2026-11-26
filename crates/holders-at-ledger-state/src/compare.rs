// SPDX-License-Identifier: Apache-2.0
//! Tip comparison (HAL-042): the index's answer at its newest ledger versus a
//! live RPC `getLedgerEntries` for a deterministic sample of keys.
//!
//! A key is compared only when the RPC entry's `lastModifiedLedgerSeq <= last`
//! (otherwise it changed after the index head and is counted as `skipped`).
//! Compared members: `xdr` (LedgerEntryData), `lastModifiedLedgerSeq`,
//! `liveUntilLedgerSeq`, `extXdr` when RPC returns it.

use crate::index::StateIndex;
use crate::query::{self, At};
use crate::rpc_client::RpcClient;
use hal_core::error::Result;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use stellar_xdr::{LedgerKey, Limits, ReadXdr, WriteXdr};

fn type_name(k: &LedgerKey) -> &'static str {
    match k {
        LedgerKey::Account(_) => "account",
        LedgerKey::Trustline(_) => "trustline",
        LedgerKey::Offer(_) => "offer",
        LedgerKey::Data(_) => "data",
        LedgerKey::ClaimableBalance(_) => "claimable_balance",
        LedgerKey::LiquidityPool(_) => "liquidity_pool",
        LedgerKey::ContractData(_) => "contract_data",
        LedgerKey::ContractCode(_) => "contract_code",
        LedgerKey::ConfigSetting(_) => "config_setting",
        LedgerKey::Ttl(_) => "ttl",
    }
}

fn h(s: &str) -> String {
    hex::encode(&Sha256::digest(s.as_bytes())[..8])
}

/// Deterministic sample: keys whose sha256 starts below a threshold, at most
/// `per_type` per entry type.
pub fn sample(index: &StateIndex, per_type: usize, seed: &str) -> Result<Vec<LedgerKey>> {
    let mut by_type: BTreeMap<&'static str, Vec<(Vec<u8>, LedgerKey)>> = BTreeMap::new();
    index.for_each_key(|k| {
        let mut hasher = Sha256::new();
        hasher.update(seed.as_bytes());
        hasher.update(k);
        let d = hasher.finalize();
        if let Ok(key) = LedgerKey::from_xdr(k, Limits::none()) {
            if matches!(key, LedgerKey::Ttl(_)) {
                return true; // RPC refuses TTL keys; TTLs are compared via liveUntilLedgerSeq
            }
            let v = by_type.entry(type_name(&key)).or_default();
            v.push((d.to_vec(), key));
            if v.len() > per_type * 4 {
                v.sort();
                v.truncate(per_type);
            }
        }
        true
    })?;
    let mut out = Vec::new();
    for (_, mut v) in by_type {
        v.sort();
        out.extend(v.into_iter().take(per_type).map(|(_, k)| k));
    }
    Ok(out)
}

pub fn compare_tip(index: &StateIndex, rpc: &RpcClient, per_type: usize, seed: &str) -> Result<Value> {
    let (first, last) = index.range()?.expect("non-empty index");
    let keys = sample(index, per_type, seed)?;
    // Upstream only fills TTLs of entries whose TTL did not change in the window
    // (data always comes from the index: sampled keys all changed in the window).
    let local = query::resolve(index, &keys, last, Some(rpc))?;
    let kb: Vec<String> = keys.iter().map(query::key_b64).collect();
    let (rpc_latest, rpc_entries) = rpc.get_ledger_entries(&kb)?;
    let remote: BTreeMap<String, crate::rpc_client::RpcEntry> = rpc_entries.into_iter().map(|e| (e.key.clone(), e)).collect();
    let mut rows = Vec::new();
    let mut counts: BTreeMap<String, BTreeMap<&'static str, u64>> = BTreeMap::new();
    for ((k, b64), l) in keys.iter().zip(&kb).zip(local) {
        let t = type_name(k);
        let r = remote.get(b64);
        let (verdict, detail): (&'static str, Value) = match (&l, r) {
            (_, Some(re)) if re.last_modified_ledger_seq > last => {
                ("skipped_changed_after_head", json!({"rpcLastModified": re.last_modified_ledger_seq}))
            }
            (At::Entry { entry, live_until, archived: false, .. }, Some(re)) => {
                let ttl_indexed = matches!(k, LedgerKey::ContractData(_) | LedgerKey::ContractCode(_))
                    && !matches!(index.lookup(&query::ttl_key(k), last)?, crate::index::Resolved::Untouched);
                let xdr = entry.data.to_xdr_base64(Limits::none()).unwrap();
                let ext = entry.ext.to_xdr_base64(Limits::none()).unwrap();
                let same = xdr == re.xdr
                    && entry.last_modified_ledger_seq == re.last_modified_ledger_seq
                    && *live_until == re.live_until_ledger_seq
                    && re.ext_xdr.as_ref().is_none_or(|x| *x == ext);
                (
                    if same { "match" } else { "mismatch" },
                    json!({"localXdrSha": h(&xdr), "rpcXdrSha": h(&re.xdr), "localLastModified": entry.last_modified_ledger_seq,
                           "rpcLastModified": re.last_modified_ledger_seq, "localLiveUntil": live_until, "rpcLiveUntil": re.live_until_ledger_seq,
                           "liveUntilFromIndex": ttl_indexed}),
                )
            }
            (At::Entry { archived: true, .. }, Some(re)) => (
                "archived_local_rpc_returns_entry",
                json!({"rpcLastModified": re.last_modified_ledger_seq, "rpcLiveUntil": re.live_until_ledger_seq}),
            ),
            (At::Entry { archived: true, .. }, None) => ("archived_local_rpc_absent", json!({})),
            (At::Absent, None) => ("match_absent", json!({})),
            (At::Absent, Some(re)) => ("mismatch", json!({"local": "absent", "rpcLastModified": re.last_modified_ledger_seq})),
            (At::Entry { entry, .. }, None) => (
                if rpc_latest == last { "mismatch" } else { "local_live_rpc_absent_maybe_removed_after_head" },
                json!({"localLastModified": entry.last_modified_ledger_seq}),
            ),
            (At::Unresolved(why), None) => ("unresolved_rpc_absent", json!({"reason": why})),
            (At::Unresolved(why), Some(_)) => ("unresolved", json!({"reason": why})),
        };
        *counts.entry(t.to_string()).or_default().entry(verdict).or_default() += 1;
        rows.push(json!({"type": t, "key": b64, "verdict": verdict, "detail": detail}));
    }
    let total = |v: &str| counts.values().map(|m| m.get(v).copied().unwrap_or(0)).sum::<u64>();
    Ok(json!({
        "indexWindow": [first, last],
        "comparedAtLedger": last,
        "rpc": rpc.url,
        "rpcLatestLedger": rpc_latest,
        "sampleSeed": seed,
        "perType": per_type,
        "sampled": keys.len(),
        "summary": {"match": total("match"), "matchAbsent": total("match_absent"), "mismatch": total("mismatch"),
                    "skippedChangedAfterHead": total("skipped_changed_after_head"), "unresolved": total("unresolved"),
                    "unresolvedRpcAbsent": total("unresolved_rpc_absent"),
                    "localLiveRpcAbsent": total("local_live_rpc_absent_maybe_removed_after_head")},
        "countsByType": counts,
        "rows": rows,
    }))
}
