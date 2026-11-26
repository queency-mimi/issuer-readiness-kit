// SPDX-License-Identifier: Apache-2.0
//! `getLedgerEntries(keys, ledger = N)` over the index (HAL-041).
//!
//! Resolution per key, at ledger `N` in the queryable window `[first-1, last]`:
//!
//! 1. The key changed in the window: the index answers exactly (latest record <= N).
//! 2. The key never changed in `[first, last]` (`Untouched`): its state at N equals
//!    its state at `last`. With an upstream RPC configured, an upstream entry whose
//!    `lastModifiedLedgerSeq < first` is accepted (it has not changed since before
//!    the window). An upstream entry modified at or after `first` contradicts the
//!    index (it would have been seen) unless it was modified after `last`; either
//!    way the key is returned as unresolved. An upstream *absence* is accepted only
//!    when the upstream tip is not ahead of `last` (otherwise the entry could have
//!    been deleted after `last`).
//! 3. Everything else is listed in `unresolved` with a reason. Absence and
//!    "unknown" are never conflated.
//!
//! `liveUntilLedgerSeq` for contract data/code comes from the TTL entry at N,
//! resolved by the same rules.

use crate::index::{Resolved, StateIndex};
use crate::rpc_client::RpcClient;
use hal_core::error::{ErrorCode, HalError, Result};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use stellar_xdr::{Hash, LedgerEntry, LedgerEntryData, LedgerKey, LedgerKeyTtl, Limits, ReadXdr, WriteXdr};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryOut {
    pub key: String,
    /// base64 `LedgerEntryData`, as RPC returns it.
    pub xdr: String,
    pub last_modified_ledger_seq: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub live_until_ledger_seq: Option<u32>,
    /// base64 `LedgerEntryExt`.
    pub ext_xdr: String,
    /// `index` or `upstream` (non-standard member; RPC clients ignore it).
    pub source: String,
    /// Present (true) only for persistent entries evicted to the hot archive.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived: Option<bool>,
    /// Present (true) when `liveUntilLedgerSeq` is the upstream's value at its tip:
    /// the TTL did not change in the window, but may have been extended after it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub live_until_from_tip: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Unresolved {
    pub key: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerEntriesAt {
    pub entries: Vec<EntryOut>,
    /// The ledger the answer is for (the `ledger` parameter, default = index last).
    pub ledger: u32,
    /// Newest ledger in the index (RPC's `latestLedger` analogue).
    pub latest_ledger: u32,
    pub oldest_ledger: u32,
    /// Keys proven absent at `ledger`.
    pub absent: Vec<String>,
    pub unresolved: Vec<Unresolved>,
}

pub fn parse_key(b64: &str) -> Result<LedgerKey> {
    LedgerKey::from_xdr_base64(b64, Limits::none())
        .map_err(|e| HalError::new(ErrorCode::InvalidArgument, format!("bad LedgerKey {b64:?}: {e}")))
}

pub fn key_b64(k: &LedgerKey) -> String {
    k.to_xdr_base64(Limits::none()).expect("encodes")
}

pub fn ttl_key(k: &LedgerKey) -> LedgerKey {
    let h: [u8; 32] = Sha256::digest(hal_sources::decode::key_xdr(k)).into();
    LedgerKey::Ttl(LedgerKeyTtl { key_hash: Hash(h) })
}

fn has_ttl(k: &LedgerKey) -> bool {
    matches!(k, LedgerKey::ContractData(_) | LedgerKey::ContractCode(_))
}

fn out(key: &str, e: &LedgerEntry, live_until: Option<u32>, source: &str, archived: bool, ttl_from_tip: bool) -> EntryOut {
    EntryOut {
        key: key.to_string(),
        xdr: e.data.to_xdr_base64(Limits::none()).expect("encodes"),
        last_modified_ledger_seq: e.last_modified_ledger_seq,
        live_until_ledger_seq: live_until,
        ext_xdr: e.ext.to_xdr_base64(Limits::none()).expect("encodes"),
        source: source.to_string(),
        archived: archived.then_some(true),
        live_until_from_tip: ttl_from_tip.then_some(true),
    }
}

/// An entry as resolved at N (used by fork export and the holder pipeline).
#[derive(Debug, Clone, PartialEq)]
// Short-lived values returned per key; boxing the entry would only add allocations.
#[allow(clippy::large_enum_variant)]
pub enum At {
    Entry { entry: LedgerEntry, live_until: Option<u32>, source: &'static str, archived: bool, ttl_from_tip: bool },
    Absent,
    Unresolved(String),
}

/// Resolve many keys at `at`. `upstream` is consulted only for untouched keys.
pub fn resolve(index: &StateIndex, keys: &[LedgerKey], at: u32, upstream: Option<&RpcClient>) -> Result<Vec<At>> {
    resolve_opts(index, keys, at, upstream, true)
}

/// `resolve` with `with_ttl = false`: `live_until` is always `None` (holder
/// resolution needs balances, not TTLs).
pub fn resolve_opts(index: &StateIndex, keys: &[LedgerKey], at: u32, upstream: Option<&RpcClient>, with_ttl: bool) -> Result<Vec<At>> {
    let (first, last) = index.range()?.ok_or_else(|| HalError::new(ErrorCode::InvalidArgument, "index is empty"))?;
    // Pass 1: index lookups for keys and their TTL keys.
    let mut want_upstream: BTreeMap<String, LedgerKey> = BTreeMap::new();
    let mut local: Vec<(Resolved, Option<Resolved>)> = Vec::with_capacity(keys.len());
    for k in keys {
        let r = index.lookup(k, at)?;
        let ttl = if with_ttl && has_ttl(k) { Some(index.lookup(&ttl_key(k), at)?) } else { None };
        if r == Resolved::Untouched {
            want_upstream.insert(key_b64(k), k.clone());
        }
        if ttl == Some(Resolved::Untouched) {
            // RPC refuses TTL keys ("ledger ttl entries cannot be queried directly");
            // the data entry's response carries liveUntilLedgerSeq instead.
            want_upstream.insert(key_b64(k), k.clone());
        }
        local.push((r, ttl));
    }
    // Pass 2: upstream for untouched keys.
    let mut up: BTreeMap<String, LedgerEntry> = BTreeMap::new();
    let mut up_live_until: BTreeMap<String, Option<u32>> = BTreeMap::new();
    let mut up_tip: Option<u32> = None;
    if let (Some(rpc), false) = (upstream, want_upstream.is_empty()) {
        let ks: Vec<String> = want_upstream.keys().cloned().collect();
        let (tip, entries) = rpc.get_ledger_entries(&ks)?;
        up_tip = Some(tip);
        for e in entries {
            let data =
                LedgerEntryData::from_xdr_base64(&e.xdr, Limits::none()).map_err(|x| HalError::new(ErrorCode::XdrDecode, x.to_string()))?;
            let ext = match &e.ext_xdr {
                Some(x) => stellar_xdr::LedgerEntryExt::from_xdr_base64(x, Limits::none())
                    .map_err(|x| HalError::new(ErrorCode::XdrDecode, x.to_string()))?,
                None => stellar_xdr::LedgerEntryExt::V0,
            };
            up_live_until.insert(e.key.clone(), e.live_until_ledger_seq);
            up.insert(e.key.clone(), LedgerEntry { last_modified_ledger_seq: e.last_modified_ledger_seq, data, ext });
        }
    }
    let from_upstream = |kb: &str| -> std::result::Result<Option<LedgerEntry>, String> {
        let Some(tip) = up_tip else { return Err("not changed in the indexed window and no upstream RPC configured".into()) };
        match up.get(kb) {
            Some(e) if e.last_modified_ledger_seq < first => Ok(Some(e.clone())),
            Some(e) => Err(format!(
                "upstream entry modified at {} (index window [{first}, {last}] saw no change): index behind upstream or missed a change",
                e.last_modified_ledger_seq
            )),
            None if tip <= last => Ok(None),
            None => Err(format!("absent at upstream tip {tip}, but the index ends at {last}; it may have been deleted after {last}")),
        }
    };
    let mut res = Vec::with_capacity(keys.len());
    for (k, (r, ttl)) in keys.iter().zip(local) {
        let kb = key_b64(k);
        let mut ttl_from_tip = false;
        let live_until = match ttl {
            None => Ok(None),
            Some(Resolved::Live(e)) => match e.data {
                LedgerEntryData::Ttl(t) => Ok(Some(t.live_until_ledger_seq)),
                _ => Err("TTL key holds a non-TTL entry".to_string()),
            },
            Some(Resolved::Untouched) => match (up_tip, up_live_until.get(&kb)) {
                (Some(tip), Some(Some(lu))) => {
                    ttl_from_tip = tip > last;
                    Ok(Some(*lu))
                }
                (Some(tip), _) => Err(format!(
                    "TTL unchanged in the window; the upstream has no live entry for this key at its tip {tip} (deleted or evicted after the window?)"
                )),
                (None, _) => Err("TTL unchanged in the window and no upstream RPC configured".to_string()),
            },
            Some(Resolved::Absent) | Some(Resolved::Archived(_)) => Ok(None),
            Some(Resolved::Unknown) => Err("TTL pre-window state unknown".to_string()),
        };
        let item = match r {
            Resolved::Live(e) => match live_until {
                Ok(lu) => At::Entry { entry: e, live_until: lu, source: "index", archived: false, ttl_from_tip },
                Err(why) => At::Unresolved(why),
            },
            Resolved::Absent => At::Absent,
            Resolved::Archived(Some(e)) => At::Entry { entry: e, live_until: None, source: "index", archived: true, ttl_from_tip: false },
            Resolved::Archived(None) => At::Unresolved("archived; entry body not seen by the index".into()),
            Resolved::Unknown => At::Unresolved("changed in the window but the meta carried no pre-image".into()),
            Resolved::Untouched => match from_upstream(&kb) {
                Ok(Some(e)) => match live_until {
                    Ok(lu) => At::Entry { entry: e, live_until: lu, source: "upstream", archived: false, ttl_from_tip },
                    Err(why) => At::Unresolved(why),
                },
                Ok(None) => At::Absent,
                Err(why) => At::Unresolved(why),
            },
        };
        res.push(item);
    }
    Ok(res)
}

/// RPC-shaped answer (`getLedgerEntries` + `ledger`).
pub fn get_ledger_entries(
    index: &StateIndex,
    keys_b64: &[String],
    at: Option<u32>,
    upstream: Option<&RpcClient>,
) -> Result<LedgerEntriesAt> {
    let (first, last) = index.range()?.ok_or_else(|| HalError::new(ErrorCode::InvalidArgument, "index is empty"))?;
    let at = at.unwrap_or(last);
    let keys: Vec<LedgerKey> = keys_b64.iter().map(|k| parse_key(k)).collect::<Result<_>>()?;
    let resolved = resolve(index, &keys, at, upstream)?;
    let mut r =
        LedgerEntriesAt { entries: vec![], ledger: at, latest_ledger: last, oldest_ledger: first - 1, absent: vec![], unresolved: vec![] };
    for (kb, a) in keys_b64.iter().zip(resolved) {
        match a {
            At::Entry { entry, live_until, source, archived, ttl_from_tip } => {
                r.entries.push(out(kb, &entry, live_until, source, archived, ttl_from_tip))
            }
            At::Absent => r.absent.push(kb.clone()),
            At::Unresolved(reason) => r.unresolved.push(Unresolved { key: kb.clone(), reason }),
        }
    }
    Ok(r)
}
