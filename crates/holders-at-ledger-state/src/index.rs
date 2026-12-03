// SPDX-License-Identifier: Apache-2.0
//! Ledger-entry version index (HAL-040): `LedgerKey -> [(ledger, state)]`.
//!
//! The index covers a contiguous window of ledgers `[first, last]` read from the
//! Galexie lake. For every key changed in the window it stores:
//!
//! * a **baseline record** at `base = first - 1`, taken from the first change
//!   seen for that key (a `STATE` pre-image gives the entry before the window,
//!   a `CREATED` proves it did not exist, a `RESTORED` proves it was archived);
//! * one record per ledger in which the key changed, holding the state after
//!   that ledger closed (the last change of the ledger wins).
//!
//! A lookup at `N` in `[base, last]` returns the latest record `<= N`. A key with
//! no record was not changed anywhere in `[first, last]`: its state at any `N`
//! in the window equals its state at `last` (`Resolved::Untouched`), which the
//! query layer may confirm from a live RPC (see `query`).
//!
//! The window can only grow forward (`append` requires `last + 1`), which keeps
//! the baseline records valid. Each ledger's `previous_hash` must equal the
//! stored hash of the ledger before it, so the indexed range is a hash chain.

use hal_core::error::{ErrorCode, HalError, Result};
use hal_core::lake::{LakeNetwork, PUBNET, TESTNET};
use hal_sources::decode::{entry_xdr, key_xdr, DecodedLedger, LedgerInfo, RawKind};
use redb::{Database, ReadableTable, ReadableTableMetadata, TableDefinition};
use std::collections::HashMap;
use std::path::Path;
use stellar_xdr::{ContractDataDurability, LedgerEntry, LedgerKey, Limits, ReadXdr};

const VERSIONS: TableDefinition<(&[u8], u32), &[u8]> = TableDefinition::new("versions");
const LEDGERS: TableDefinition<u32, &[u8]> = TableDefinition::new("ledgers");
const META: TableDefinition<&str, u64> = TableDefinition::new("meta");
/// First pre-image mismatches (diagnostics): `(ledger, ordinal) -> JSON text`.
const MISMATCHES: TableDefinition<(u32, u32), &str> = TableDefinition::new("preimage_mismatches");
const MAX_MISMATCH_RECORDS: u64 = 200;

const TAG_ABSENT: u8 = 0;
const TAG_LIVE: u8 = 1;
const TAG_ARCHIVED: u8 = 2;
const TAG_UNKNOWN: u8 = 3;

/// Index format version stored in `meta.format`.
pub const FORMAT: u64 = 1;

/// State of one key at one ledger, as stored.
#[derive(Debug, Clone, PartialEq)]
// Short-lived values returned per key; boxing the entry would only add allocations.
#[allow(clippy::large_enum_variant)]
pub enum Resolved {
    Live(LedgerEntry),
    /// Did not exist (never created, or removed).
    Absent,
    /// Persistent Soroban entry evicted to the hot archive (P23+); the entry is
    /// the last live version when the index saw it, `None` if it never did.
    Archived(Option<LedgerEntry>),
    /// Changed in the window but the meta gave no pre-image (should not happen;
    /// counted in `IndexStats::unknown_baselines`).
    Unknown,
    /// Not changed anywhere in `[first, last]`.
    Untouched,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexStats {
    /// TTL pre-images older than the running state inside one ledger: protocol 23+
    /// applies Soroban transactions in parallel clusters that each see the TTL of a
    /// shared read-only entry as of the stage start; core keeps the maximum extension.
    pub ttl_stale_preimages: u64,
    pub first: u32,
    pub last: u32,
    pub ledgers: u64,
    pub versions: u64,
    pub changes_seen: u64,
    /// `STATE` pre-images compared with the reconstructed running state.
    pub preimage_checks: u64,
    /// Pre-images that disagreed with the running state (ordering or decode bug).
    pub preimage_mismatches: u64,
    pub unknown_baselines: u64,
    pub file_bytes: u64,
}

pub struct StateIndex {
    db: Database,
    /// `None` for an in-memory index.
    path: Option<std::path::PathBuf>,
}

fn db_err(e: impl std::fmt::Display) -> HalError {
    HalError::new(ErrorCode::LakeUnavailable, format!("index: {e}"))
}

fn encode(tag: u8, e: Option<&LedgerEntry>) -> Vec<u8> {
    let mut v = vec![tag];
    if let Some(e) = e {
        v.extend(entry_xdr(e));
    }
    v
}

fn decode_val(v: &[u8]) -> Result<Resolved> {
    let entry =
        |b: &[u8]| LedgerEntry::from_xdr(b, Limits::none()).map_err(|e| HalError::new(ErrorCode::XdrDecode, format!("index value: {e}")));
    Ok(match v.first() {
        Some(&TAG_LIVE) => Resolved::Live(entry(&v[1..])?),
        Some(&TAG_ABSENT) => Resolved::Absent,
        Some(&TAG_ARCHIVED) if v.len() > 1 => Resolved::Archived(Some(entry(&v[1..])?)),
        Some(&TAG_ARCHIVED) => Resolved::Archived(None),
        Some(&TAG_UNKNOWN) => Resolved::Unknown,
        _ => return Err(HalError::new(ErrorCode::XdrDecode, "index value: bad tag")),
    })
}

/// Ledger header facts stored per indexed ledger.
fn encode_info(i: &LedgerInfo, changes: u32) -> Vec<u8> {
    let mut v = Vec::with_capacity(92);
    v.extend(i.close_time.to_be_bytes());
    v.extend(i.protocol_version.to_be_bytes());
    v.extend(i.base_reserve.to_be_bytes());
    v.extend(i.hash);
    v.extend(i.previous_hash);
    v.extend(i.tx_count.to_be_bytes());
    v.extend(changes.to_be_bytes());
    v
}

fn decode_info(seq: u32, v: &[u8]) -> LedgerInfo {
    let u32_at = |o: usize| u32::from_be_bytes(v[o..o + 4].try_into().unwrap());
    LedgerInfo {
        sequence: seq,
        close_time: u64::from_be_bytes(v[0..8].try_into().unwrap()),
        protocol_version: u32_at(8),
        base_reserve: u32_at(12),
        hash: v[16..48].try_into().unwrap(),
        previous_hash: v[48..80].try_into().unwrap(),
        tx_count: u32_at(80),
    }
}

/// `live_until_ledger_seq` of an encoded live TTL value.
fn ttl_of(v: &[u8]) -> Option<u32> {
    if v.first() != Some(&TAG_LIVE) {
        return None;
    }
    match LedgerEntry::from_xdr(&v[1..], Limits::none()).ok()?.data {
        stellar_xdr::LedgerEntryData::Ttl(t) => Some(t.live_until_ledger_seq),
        _ => None,
    }
}

fn is_persistent_soroban(k: &LedgerKey) -> bool {
    match k {
        LedgerKey::ContractData(d) => d.durability == ContractDataDurability::Persistent,
        LedgerKey::ContractCode(_) => true,
        _ => false,
    }
}

impl StateIndex {
    pub fn open(path: &Path) -> Result<StateIndex> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(db_err)?;
        }
        let db = Database::create(path).map_err(db_err)?;
        Self::init(db, Some(path.to_path_buf()))
    }

    /// An index that lives in memory only (tests, one-off queries).
    pub fn open_in_memory() -> Result<StateIndex> {
        let db = Database::builder().create_with_backend(redb::backends::InMemoryBackend::new()).map_err(db_err)?;
        Self::init(db, None)
    }

    fn init(db: Database, path: Option<std::path::PathBuf>) -> Result<StateIndex> {
        let w = db.begin_write().map_err(db_err)?;
        {
            w.open_table(VERSIONS).map_err(db_err)?;
            w.open_table(LEDGERS).map_err(db_err)?;
            w.open_table(MISMATCHES).map_err(db_err)?;
            let mut m = w.open_table(META).map_err(db_err)?;
            let fmt = m.get("format").map_err(db_err)?.map(|g| g.value());
            match fmt {
                None => {
                    m.insert("format", FORMAT).map_err(db_err)?;
                }
                Some(FORMAT) => {}
                Some(other) => return Err(db_err(format!("index format {other}, this build reads {FORMAT}"))),
            }
        }
        w.commit().map_err(db_err)?;
        Ok(StateIndex { db, path })
    }

    fn meta(&self, k: &str) -> Result<Option<u64>> {
        let r = self.db.begin_read().map_err(db_err)?;
        let t = r.open_table(META).map_err(db_err)?;
        Ok(t.get(k).map_err(db_err)?.map(|g| g.value()))
    }

    /// The network the indexed ledgers come from (pubnet for indexes built before this was recorded).
    pub fn network(&self) -> Result<LakeNetwork> {
        Ok(if self.meta("network")? == Some(1) { TESTNET } else { PUBNET })
    }

    /// Record the network before the first ledger; an index never mixes two.
    pub fn set_network(&self, network: LakeNetwork) -> Result<()> {
        if self.range()?.is_some() {
            let have = self.network()?;
            return if have == network {
                Ok(())
            } else {
                Err(HalError::new(ErrorCode::InvalidArgument, format!("index holds {} ledgers, not {}", have.name, network.name)))
            };
        }
        let w = self.db.begin_write().map_err(db_err)?;
        {
            let mut m = w.open_table(META).map_err(db_err)?;
            m.insert("network", u64::from(network == TESTNET)).map_err(db_err)?;
        }
        w.commit().map_err(db_err)
    }

    /// `(first, last)` indexed ledgers, `None` when empty.
    pub fn range(&self) -> Result<Option<(u32, u32)>> {
        match (self.meta("first")?, self.meta("last")?) {
            (Some(f), Some(l)) => Ok(Some((f as u32, l as u32))),
            _ => Ok(None),
        }
    }

    /// Ledgers a query may ask for: `[first - 1, last]`.
    pub fn queryable(&self) -> Result<Option<(u32, u32)>> {
        Ok(self.range()?.map(|(f, l)| (f - 1, l)))
    }

    pub fn ledger_info(&self, seq: u32) -> Result<Option<LedgerInfo>> {
        let r = self.db.begin_read().map_err(db_err)?;
        let t = r.open_table(LEDGERS).map_err(db_err)?;
        Ok(t.get(seq).map_err(db_err)?.map(|g| decode_info(seq, g.value())))
    }

    pub fn stats(&self) -> Result<IndexStats> {
        let r = self.db.begin_read().map_err(db_err)?;
        let m = r.open_table(META).map_err(db_err)?;
        let g = |k: &str| -> Result<u64> { Ok(m.get(k).map_err(db_err)?.map(|g| g.value()).unwrap_or(0)) };
        Ok(IndexStats {
            first: g("first")? as u32,
            last: g("last")? as u32,
            ledgers: r.open_table(LEDGERS).map_err(db_err)?.len().map_err(db_err)?,
            versions: r.open_table(VERSIONS).map_err(db_err)?.len().map_err(db_err)?,
            changes_seen: g("changes_seen")?,
            preimage_checks: g("preimage_checks")?,
            ttl_stale_preimages: g("ttl_stale_preimages")?,
            preimage_mismatches: g("preimage_mismatches")?,
            unknown_baselines: g("unknown_baselines")?,
            file_bytes: self.path.as_ref().and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len()).unwrap_or(0),
        })
    }

    /// Append consecutive ledgers in one durable (fsynced) write transaction.
    pub fn append(&self, ledgers: &[DecodedLedger]) -> Result<()> {
        self.append_with(ledgers, true)
    }

    /// Like `append`; `durable = false` skips the fsync (a later durable commit
    /// persists it; a crash loses only the non-durable tail, never consistency).
    pub fn append_with(&self, ledgers: &[DecodedLedger], durable: bool) -> Result<()> {
        if ledgers.is_empty() {
            return Ok(());
        }
        let range = self.range()?;
        let first = range.map(|r| r.0).unwrap_or(ledgers[0].info.sequence);
        if first < 3 {
            return Err(HalError::new(ErrorCode::InvalidArgument, "the index window must start at ledger 3 or later"));
        }
        let base = first - 1;
        let mut expect = range.map(|r| r.1 + 1).unwrap_or(first);
        let mut w = self.db.begin_write().map_err(db_err)?;
        if !durable {
            w.set_durability(redb::Durability::Eventual);
        }
        {
            let mut vt = w.open_table(VERSIONS).map_err(db_err)?;
            let mut lt = w.open_table(LEDGERS).map_err(db_err)?;
            let mut mt = w.open_table(META).map_err(db_err)?;
            let mut xt = w.open_table(MISMATCHES).map_err(db_err)?;
            let recorded = xt.len().map_err(db_err)?;
            let mut counter = |k: &str, add: u64| -> Result<()> {
                let cur = mt.get(k).map_err(db_err)?.map(|g| g.value()).unwrap_or(0);
                mt.insert(k, cur + add).map_err(db_err)?;
                Ok(())
            };
            let (mut seen, mut checks, mut mism, mut unknown, mut ttl_stale) = (0u64, 0u64, 0u64, 0u64, 0u64);
            for l in ledgers {
                let seq = l.info.sequence;
                if seq != expect {
                    return Err(HalError::new(ErrorCode::LakeGap, format!("index expects ledger {expect}, got {seq}")));
                }
                if let Some(prev) = lt.get(seq - 1).map_err(db_err)? {
                    if decode_info(seq - 1, prev.value()).hash != l.info.previous_hash {
                        return Err(HalError::new(
                            ErrorCode::HashMismatch,
                            format!("ledger {seq}: previous_hash does not match stored hash of {}", seq - 1),
                        ));
                    }
                }
                // First change per key (baseline source) and final state per key.
                let mut firsts: HashMap<Vec<u8>, Vec<u8>> = HashMap::new();
                let mut finals: HashMap<Vec<u8>, Vec<u8>> = HashMap::new();
                let mut order: Vec<Vec<u8>> = Vec::new();
                for c in &l.changes {
                    seen += 1;
                    let k = key_xdr(&c.key);
                    if !firsts.contains_key(&k) {
                        let b = match c.kind {
                            RawKind::State => encode(TAG_LIVE, c.entry.as_ref()),
                            RawKind::Created => encode(TAG_ABSENT, None),
                            RawKind::Restored => encode(TAG_ARCHIVED, c.entry.as_ref()),
                            RawKind::Updated | RawKind::Removed | RawKind::Evicted => encode(TAG_UNKNOWN, None),
                        };
                        firsts.insert(k.clone(), b);
                        order.push(k.clone());
                    }
                    match c.kind {
                        RawKind::State => {
                            // Order check: the pre-image must equal the running state.
                            let running = match finals.get(&k) {
                                Some(v) => Some(v.clone()),
                                None => vt
                                    .range((k.as_slice(), 0u32)..=(k.as_slice(), seq - 1))
                                    .map_err(db_err)?
                                    .next_back()
                                    .transpose()
                                    .map_err(db_err)?
                                    .map(|(_, v)| v.value().to_vec()),
                            };
                            if let Some(r) = running {
                                if r[0] == TAG_LIVE {
                                    checks += 1;
                                    let pre = encode(TAG_LIVE, c.entry.as_ref());
                                    let stale_ttl = matches!(c.key, LedgerKey::Ttl(_))
                                        && finals.contains_key(&k)
                                        && matches!((ttl_of(&pre), ttl_of(&r)), (Some(p), Some(run)) if p <= run);
                                    if stale_ttl {
                                        ttl_stale += 1;
                                    } else if r != pre {
                                        mism += 1;
                                        if recorded + mism <= MAX_MISMATCH_RECORDS {
                                            let running_lm =
                                                LedgerEntry::from_xdr(&r[1..], Limits::none()).map(|e| e.last_modified_ledger_seq).ok();
                                            let note = serde_json::json!({
                                                "ledger": seq, "ordinal": c.ordinal,
                                                "type": format!("{:?}", c.key.discriminant()),
                                                "key": stellar_xdr::WriteXdr::to_xdr_base64(&c.key, Limits::none()).unwrap_or_default(),
                                                "runningLastModified": running_lm,
                                                "preimageLastModified": c.entry.as_ref().map(|e| e.last_modified_ledger_seq),
                                                "runningFromThisLedger": finals.contains_key(&k),
                                            })
                                            .to_string();
                                            xt.insert((seq, c.ordinal), note.as_str()).map_err(db_err)?;
                                        }
                                    }
                                }
                            }
                        }
                        RawKind::Created | RawKind::Updated | RawKind::Restored => {
                            let v = encode(TAG_LIVE, c.entry.as_ref());
                            // Parallel clusters may emit TTL extensions out of order; core keeps the max.
                            let keep_old = matches!(c.key, LedgerKey::Ttl(_))
                                && matches!((finals.get(&k).and_then(|o| ttl_of(o)), ttl_of(&v)), (Some(old), Some(new)) if old > new);
                            if !keep_old {
                                finals.insert(k, v);
                            }
                        }
                        RawKind::Removed => {
                            finals.insert(k, encode(TAG_ABSENT, None));
                        }
                        RawKind::Evicted => {
                            let v = if is_persistent_soroban(&c.key) {
                                let last_live = match finals.get(&k) {
                                    Some(v) if v[0] == TAG_LIVE => Some(v[1..].to_vec()),
                                    Some(_) => None,
                                    None => vt
                                        .range((k.as_slice(), 0u32)..=(k.as_slice(), seq - 1))
                                        .map_err(db_err)?
                                        .next_back()
                                        .transpose()
                                        .map_err(db_err)?
                                        .filter(|(_, v)| v.value()[0] == TAG_LIVE)
                                        .map(|(_, v)| v.value()[1..].to_vec()),
                                };
                                let mut v = vec![TAG_ARCHIVED];
                                v.extend(last_live.unwrap_or_default());
                                v
                            } else {
                                encode(TAG_ABSENT, None)
                            };
                            finals.insert(k, v);
                        }
                    }
                }
                for k in &order {
                    if vt.get((k.as_slice(), base)).map_err(db_err)?.is_none() && seq > base {
                        let b = &firsts[k];
                        if b[0] == TAG_UNKNOWN {
                            unknown += 1;
                        }
                        // A key first seen after `first` has no record before `seq`
                        // (we would have seen the change), so the pre-image is its
                        // state for the whole of [base, seq - 1].
                        let has_earlier = vt.range((k.as_slice(), 0u32)..(k.as_slice(), seq)).map_err(db_err)?.next().is_some();
                        if !has_earlier {
                            vt.insert((k.as_slice(), base), b.as_slice()).map_err(db_err)?;
                        }
                    }
                    if let Some(f) = finals.get(k) {
                        vt.insert((k.as_slice(), seq), f.as_slice()).map_err(db_err)?;
                    }
                }
                lt.insert(seq, encode_info(&l.info, l.changes.len() as u32).as_slice()).map_err(db_err)?;
                expect = seq + 1;
            }
            counter("changes_seen", seen)?;
            counter("preimage_checks", checks)?;
            counter("preimage_mismatches", mism)?;
            counter("unknown_baselines", unknown)?;
            counter("ttl_stale_preimages", ttl_stale)?;
            mt.insert("first", first as u64).map_err(db_err)?;
            mt.insert("last", (expect - 1) as u64).map_err(db_err)?;
        }
        w.commit().map_err(db_err)?;
        Ok(())
    }

    /// State of `key` after ledger `at` closed. `at` must be in `queryable()`.
    pub fn lookup(&self, key: &LedgerKey, at: u32) -> Result<Resolved> {
        let (lo, hi) = self.queryable()?.ok_or_else(|| HalError::new(ErrorCode::InvalidArgument, "index is empty"))?;
        if at < lo || at > hi {
            return Err(HalError::new(ErrorCode::InvalidArgument, format!("ledger {at} outside the indexed window [{lo}, {hi}]")));
        }
        let k = key_xdr(key);
        let r = self.db.begin_read().map_err(db_err)?;
        let t = r.open_table(VERSIONS).map_err(db_err)?;
        let found = t.range((k.as_slice(), 0u32)..=(k.as_slice(), at)).map_err(db_err)?.next_back().transpose().map_err(db_err)?;
        match found {
            Some((_, v)) => decode_val(v.value()),
            None => Ok(Resolved::Untouched),
        }
    }

    /// Every ledger at which `key` has a record, with its state (history view).
    pub fn history(&self, key: &LedgerKey) -> Result<Vec<(u32, Resolved)>> {
        let k = key_xdr(key);
        let r = self.db.begin_read().map_err(db_err)?;
        let t = r.open_table(VERSIONS).map_err(db_err)?;
        let mut out = Vec::new();
        for item in t.range((k.as_slice(), 0u32)..=(k.as_slice(), u32::MAX)).map_err(db_err)? {
            let (kk, v) = item.map_err(db_err)?;
            out.push((kk.value().1, decode_val(v.value())?));
        }
        Ok(out)
    }

    /// Distinct keys whose XDR starts with `prefix` (e.g. all contract-data keys of
    /// one contract, all trustlines of one account), in key order.
    pub fn keys_with_prefix(&self, prefix: &[u8], limit: usize) -> Result<Vec<LedgerKey>> {
        let r = self.db.begin_read().map_err(db_err)?;
        let t = r.open_table(VERSIONS).map_err(db_err)?;
        let mut out: Vec<LedgerKey> = Vec::new();
        let mut last: Option<Vec<u8>> = None;
        for item in t.range((prefix, 0u32)..).map_err(db_err)? {
            let (kk, _) = item.map_err(db_err)?;
            let k = kk.value().0;
            if !k.starts_with(prefix) {
                break;
            }
            if last.as_deref() != Some(k) {
                out.push(LedgerKey::from_xdr(k, Limits::none()).map_err(|e| HalError::new(ErrorCode::XdrDecode, e.to_string()))?);
                last = Some(k.to_vec());
                if out.len() >= limit {
                    break;
                }
            }
        }
        Ok(out)
    }

    /// Recorded pre-image mismatches (first 200), as JSON text.
    pub fn mismatches(&self) -> Result<Vec<String>> {
        let r = self.db.begin_read().map_err(db_err)?;
        let t = r.open_table(MISMATCHES).map_err(db_err)?;
        let mut out = Vec::new();
        for item in t.iter().map_err(db_err)? {
            out.push(item.map_err(db_err)?.1.value().to_string());
        }
        Ok(out)
    }

    /// Call `f` once per distinct key in key order (validation sampling).
    pub fn for_each_key(&self, mut f: impl FnMut(&[u8]) -> bool) -> Result<()> {
        let r = self.db.begin_read().map_err(db_err)?;
        let t = r.open_table(VERSIONS).map_err(db_err)?;
        let mut last: Option<Vec<u8>> = None;
        for item in t.iter().map_err(db_err)? {
            let (kk, _) = item.map_err(db_err)?;
            let k = kk.value().0;
            if last.as_deref() == Some(k) {
                continue;
            }
            last = Some(k.to_vec());
            if !f(k) {
                break;
            }
        }
        Ok(())
    }

    /// Up to `limit` distinct keys spread over the key space (every `stride`-th
    /// distinct key), used to sample keys for validation.
    pub fn sample_keys(&self, stride: usize, limit: usize) -> Result<Vec<LedgerKey>> {
        let r = self.db.begin_read().map_err(db_err)?;
        let t = r.open_table(VERSIONS).map_err(db_err)?;
        let mut out = Vec::new();
        let mut last: Option<Vec<u8>> = None;
        let mut n = 0usize;
        for item in t.iter().map_err(db_err)? {
            let (kk, _) = item.map_err(db_err)?;
            let k = kk.value().0;
            if last.as_deref() == Some(k) {
                continue;
            }
            last = Some(k.to_vec());
            if n.is_multiple_of(stride.max(1)) {
                out.push(LedgerKey::from_xdr(k, Limits::none()).map_err(|e| HalError::new(ErrorCode::XdrDecode, e.to_string()))?);
                if out.len() >= limit {
                    break;
                }
            }
            n += 1;
        }
        Ok(out)
    }
}
