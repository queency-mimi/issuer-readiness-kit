// SPDX-License-Identifier: Apache-2.0
//! Record-date holder snapshot on top of the state index (HAL-019 with the
//! index as the replay source; SPEC 14.6).
//!
//! 1. Candidate keys come from the index: every trustline / account / claimable
//!    balance / liquidity pool / SAC contract-data key it saw change.
//! 2. Each is resolved at N; entries feed the holder resolvers of `hal_assets`
//!    as final states, absences as removals.
//! 3. A baseline CSV (SPEC 7.1) seeds the resolvers first; its `asOfLedger` must
//!    equal the index's `first - 1`, so index data supersedes it key by key.
//! 4. Without a baseline, completeness is **proven** only when the issuer account
//!    was created inside the window (its baseline record is "absent"): then no
//!    entry of the asset can predate the window. Otherwise every class is
//!    recorded as excluded and the snapshot is `unreconciled`.
//! 6. A custom token `C...` (OpenZeppelin `stellar-tokens` layout, HAL-017 first profile): holders are its
//!    `Balance` entries (archived ones included: the holder can restore them). Completeness is proven when
//!    the contract instance was created inside the window. RC-04 compares the holders with the token's own
//!    `TotalSupply`; RC-03 compares them with its `mint` / `burn` / `clawback` events.
//! 5. RC-03 `event_delta`: baseline sum + net CAP-67 `mint - burn - clawback`
//!    emitted by the asset's SAC over `[first, N]`, read from the (cached) lake.

use crate::index::{Resolved, StateIndex};
use crate::query::{self, At};
use hal_assets::{resolvers_for, HolderResolver};
use hal_core::amount::Amount;
use hal_core::asset::AssetId;
use hal_core::error::{ErrorCode, HalError, Result};
use hal_core::snapshot::{Check, CheckStatus, HolderType, HoldersSnapshot};
use hal_reconcile::{AssembleInput, SupplyReference};
use hal_sources::decode::{self, holder_entry, removed_entry, sac_contract_id};
use hal_sources::{BaselineRow, BaselineSource, ChangeKind, CsvBaseline, EntryChange, HttpLake};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;
use stellar_xdr::{ContractExecutable, ContractId, LedgerEntryData, LedgerKey, ScVal};

pub struct SnapshotRequest<'a> {
    pub asset: AssetId,
    pub at: u32,
    pub baseline: Option<&'a CsvBaseline>,
    /// Lake (normally with the same cache dir used to build the index) for RC-03.
    pub lake: Option<&'a HttpLake>,
    /// SPEC 7.4: the caller asserts the asset had no state before the window
    /// (`--assert-new`), e.g. because an explorer reports it was first seen inside it.
    /// Recorded in provenance; RC-03 still has to pass for `exact`.
    pub asserted_new: bool,
}

fn prefix(t: u32) -> Vec<u8> {
    t.to_be_bytes().to_vec()
}

fn issuer_created_in_window(index: &StateIndex, issuer: &str) -> Result<bool> {
    let k = crate::fork::account_key(issuer)?;
    let (first, _) = index.range()?.unwrap_or((0, 0));
    Ok(matches!(index.history(&k)?.first(), Some((l, Resolved::Absent)) if *l == first - 1))
}

fn i128_of(p: &stellar_xdr::Int128Parts) -> i128 {
    ((p.hi as i128) << 64) | p.lo as i128
}

/// A supply-changing contract event: `mint` (+), `burn` / `clawback` (-), with
/// the amount from CAP-67 i128 data or a map with an `amount` member.
fn supply_event(ev: &stellar_xdr::ContractEvent) -> Result<Option<(&ContractId, i128)>> {
    let Some(id) = ev.contract_id.as_ref() else { return Ok(None) };
    let stellar_xdr::ContractEventBody::V0(body) = &ev.body;
    let Some(ScVal::Symbol(name)) = body.topics.first() else { return Ok(None) };
    let sign: i128 = match name.0.as_slice() {
        b"mint" => 1,
        b"burn" | b"clawback" => -1,
        _ => return Ok(None),
    };
    let amount = match &body.data {
        ScVal::I128(p) => i128_of(p),
        ScVal::Map(Some(m)) => m
            .iter()
            .find_map(|e| match (&e.key, &e.val) {
                (ScVal::Symbol(k), ScVal::I128(p)) if k.0.as_slice() == b"amount" => Some(i128_of(p)),
                _ => None,
            })
            .ok_or_else(|| HalError::new(ErrorCode::XdrDecode, "SAC event map without amount"))?,
        other => return Err(HalError::new(ErrorCode::XdrDecode, format!("unexpected SAC event data {other:?}"))),
    };
    Ok(Some((id, sign * amount)))
}

/// Net SAC supply change (mint - burn - clawback) over `[from, to]` from CAP-67 events.
/// One full scan per call; [`EventDeltas`] scans once for many contracts and ledgers.
pub fn sac_event_delta(lake: &HttpLake, sac_id: &str, from: u32, to: u32) -> Result<i128> {
    let target = ContractId::from_str(sac_id).map_err(|e| HalError::new(ErrorCode::InvalidAsset, e.to_string()))?;
    let mut net: i128 = 0;
    for seq in from..=to {
        let batch = decode::decode_object(&lake.fetch(seq)?)?;
        for meta in batch.ledger_close_metas.iter() {
            for ev in decode::contract_events(meta) {
                if ev.contract_id.as_ref() != Some(&target) {
                    continue;
                }
                if let Some((_, v)) = supply_event(&ev)? {
                    net += v;
                }
            }
        }
    }
    Ok(net)
}

type PerLedger = BTreeMap<String, BTreeMap<u32, i128>>;

/// Net supply events (`mint` +, `burn` / `clawback` -) per contract and per
/// ledger over a scanned range, so RC-03 for any ledger inside it is a prefix
/// sum instead of a new lake scan (HAL-048).
#[derive(Debug, Clone)]
pub struct EventDeltas {
    from: u32,
    to: u32,
    by_contract: PerLedger,
}

fn scan_chunk(lake: &HttpLake, only: Option<&BTreeSet<ContractId>>, seqs: &[u32]) -> Result<(PerLedger, BTreeSet<String>)> {
    let mut out = PerLedger::new();
    let mut malformed = BTreeSet::new();
    for &seq in seqs {
        let batch = decode::decode_object(&lake.fetch(seq)?)?;
        for meta in batch.ledger_close_metas.iter() {
            for ev in decode::contract_events(meta) {
                if let (Some(set), Some(id)) = (only, ev.contract_id.as_ref()) {
                    if !set.contains(id) {
                        continue;
                    }
                }
                match supply_event(&ev) {
                    Ok(Some((id, v))) => *out.entry(id.to_string()).or_default().entry(seq).or_default() += v,
                    Ok(None) => {}
                    // A requested contract with an unreadable supply event is an error;
                    // in an all-contracts scan the contract is dropped, never guessed.
                    Err(e) if only.is_some() => return Err(e),
                    Err(_) => {
                        if let Some(id) = ev.contract_id.as_ref() {
                            malformed.insert(id.to_string());
                        }
                    }
                }
            }
        }
    }
    Ok((out, malformed))
}

impl EventDeltas {
    /// Scan ledgers `[from, to]` (an empty range when `to < from`) with `workers`
    /// threads. `only`: restrict to these contract ids; `None`: every contract
    /// (contracts with an unreadable supply event are left out).
    pub fn scan(lake: &HttpLake, only: Option<&BTreeSet<String>>, from: u32, to: u32, workers: usize) -> Result<EventDeltas> {
        let targets: Option<BTreeSet<ContractId>> = only
            .map(|s| {
                s.iter()
                    .map(|c| ContractId::from_str(c).map_err(|e| HalError::new(ErrorCode::InvalidAsset, format!("{c}: {e}"))))
                    .collect::<Result<_>>()
            })
            .transpose()?;
        let seqs: Vec<u32> = if to >= from { (from..=to).collect() } else { Vec::new() };
        let mut by_contract = PerLedger::new();
        let mut malformed = BTreeSet::new();
        if !seqs.is_empty() {
            let chunk = seqs.len().div_ceil(workers.clamp(1, seqs.len()));
            let parts: Vec<Result<(PerLedger, BTreeSet<String>)>> = std::thread::scope(|s| {
                let handles: Vec<_> = seqs.chunks(chunk).map(|ch| s.spawn(|| scan_chunk(lake, targets.as_ref(), ch))).collect();
                handles
                    .into_iter()
                    .map(|h| h.join().unwrap_or_else(|_| Err(HalError::new(ErrorCode::XdrDecode, "event scan worker panicked"))))
                    .collect()
            });
            for p in parts {
                let (part, bad) = p?;
                malformed.extend(bad);
                for (c, m) in part {
                    by_contract.entry(c).or_default().extend(m);
                }
            }
        }
        for c in &malformed {
            by_contract.remove(c);
        }
        Ok(EventDeltas { from, to, by_contract })
    }

    /// Net change of `contract` over `[from, to]`; `None` if the range is not
    /// inside the scanned one (or the contract was dropped as malformed in an
    /// all-contracts scan and so is not listed by [`EventDeltas::contracts`]).
    pub fn net(&self, contract: &str, from: u32, to: u32) -> Option<i128> {
        if from < self.from || to > self.to {
            return None;
        }
        if to < from {
            return Some(0);
        }
        Some(self.by_contract.get(contract).map_or(0, |m| m.range(from..=to).map(|(_, v)| *v).sum()))
    }

    /// Contracts that emitted at least one supply event in the range, sorted.
    pub fn contracts(&self) -> impl Iterator<Item = &String> {
        self.by_contract.keys()
    }

    pub fn range(&self) -> (u32, u32) {
        (self.from, self.to)
    }
}

/// What the snapshot needs from a custom token's instance entry at the requested ledger.
struct Token {
    decimals: u32,
    total_supply: i128,
}

fn unsupported(why: impl Into<String>) -> HalError {
    HalError::new(ErrorCode::UnsupportedAssetClass, why.into())
}

/// Read an OpenZeppelin-layout token instance (`Meta`, `TotalSupply`); anything else is unsupported.
fn token_instance(index: &StateIndex, contract_id: &str, at: u32) -> Result<Token> {
    let key = crate::fork::instance_key(contract_id)?;
    let entry = match query::resolve_opts(index, std::slice::from_ref(&key), at, None, false)?.into_iter().next() {
        Some(At::Entry { entry, .. }) => entry,
        _ => return Err(unsupported(format!("{contract_id} has no contract instance at ledger {at} in this index"))),
    };
    let LedgerEntryData::ContractData(data) = &entry.data else { return Err(unsupported("instance key is not contract data")) };
    let ScVal::ContractInstance(instance) = &data.val else { return Err(unsupported("not a contract instance")) };
    if matches!(instance.executable, ContractExecutable::StellarAsset) {
        return Err(unsupported("this is a Stellar Asset Contract: pass the asset as CODE:ISSUER (HAL-018)"));
    }
    let named = |key: &ScVal, name: &str| matches!(key, ScVal::Vec(Some(v)) if v.len() == 1 && matches!(&v[0], ScVal::Symbol(s) if s.0.as_slice() == name.as_bytes()));
    let get = |name: &str| instance.storage.as_ref().and_then(|m| m.iter().find(|e| named(&e.key, name))).map(|e| &e.val);
    let decimals = match get("Meta") {
        Some(ScVal::Map(Some(m))) => m.iter().find_map(|e| match (&e.key, &e.val) {
            (ScVal::Symbol(k), ScVal::U32(d)) if k.0.as_slice() == b"decimals" => Some(*d),
            _ => None,
        }),
        _ => None,
    };
    let total_supply = match get("TotalSupply") {
        Some(ScVal::I128(p)) => Some(i128_of(p)),
        _ => None,
    };
    match (decimals, total_supply) {
        (Some(decimals), Some(total_supply)) => Ok(Token { decimals, total_supply }),
        _ => Err(unsupported("no token profile matches: only the OpenZeppelin stellar-tokens storage layout is read (HAL-017)")),
    }
}

/// The key was absent before the first indexed ledger, so it was created inside the window.
fn created_in_window(index: &StateIndex, k: &LedgerKey) -> Result<bool> {
    let (first, _) = index.range()?.unwrap_or((0, 0));
    Ok(matches!(index.history(k)?.first(), Some((l, Resolved::Absent)) if *l == first - 1))
}

/// Everything about one request that does not need the shared key lists or events.
struct Plan<'a> {
    req: &'a SnapshotRequest<'a>,
    /// The contract whose storage and supply events are read: the asset's SAC, or the custom token itself.
    sac: String,
    token: Option<Token>,
    canonical: String,
    issuer: Option<String>,
    rows: Vec<BaselineRow>,
    baseline_sum: i128,
    excluded: Vec<(HolderType, String)>,
    baseline_desc: serde_json::Value,
}

impl Plan<'_> {
    fn needs_events(&self) -> bool {
        self.req.lake.is_some() && self.excluded.is_empty()
    }
}

fn plan<'a>(index: &StateIndex, req: &'a SnapshotRequest<'a>, first: u32, last: u32) -> Result<Plan<'a>> {
    if req.at < first - 1 || req.at > last {
        return Err(HalError::new(
            ErrorCode::InvalidArgument,
            format!("ledger {} outside the index window [{}, {last}]", req.at, first - 1),
        ));
    }
    let passphrase = index.network()?.passphrase;
    let (issuer, sac, token) = match &req.asset {
        AssetId::Classic { issuer, .. } => {
            (Some(issuer.clone()), sac_contract_id(&decode::asset_from_canonical(&req.asset.canonical())?, passphrase), None)
        }
        AssetId::Native => (None, sac_contract_id(&stellar_xdr::Asset::Native, passphrase), None),
        AssetId::Contract { contract_id } => {
            if req.baseline.is_some() {
                return Err(unsupported("there is no baseline format for custom tokens: index from before the contract was deployed"));
            }
            (None, contract_id.clone(), Some(token_instance(index, contract_id, req.at)?))
        }
    };
    let canonical = req.asset.canonical();
    let mut rows = Vec::new();
    let mut baseline_sum: i128 = 0;
    let mut excluded: Vec<(HolderType, String)> = Vec::new();
    let proven_new = match (&issuer, &token) {
        (Some(i), _) => issuer_created_in_window(index, i)?,
        (None, Some(_)) => created_in_window(index, &crate::fork::instance_key(&sac)?)?,
        (None, None) => false,
    };
    let baseline_desc = match req.baseline {
        Some(b) => {
            if b.meta().as_of_ledger != first - 1 {
                return Err(HalError::new(
                    ErrorCode::BaselineSchema,
                    format!("baseline asOfLedger {} must equal the index base ledger {}", b.meta().as_of_ledger, first - 1),
                ));
            }
            rows = b.rows(&canonical)?;
            baseline_sum = rows.iter().map(|r| r.balance.0 as i128).sum();
            if !proven_new && !rows.iter().any(|r| r.class == hal_sources::BaselineClass::ClaimableBalance) {
                excluded.push((
                    HolderType::ClaimableBalance,
                    "baseline has no claimable-balance rows (Hubble has no claimable-balance snapshot, SPEC 5.4)".into(),
                ));
            }
            json!({"source": b.meta().source, "asOfLedger": b.meta().as_of_ledger, "rows": rows.len()})
        }
        None if proven_new => {
            let proof = if token.is_some() {
                "token contract created inside the index window"
            } else {
                "issuer account created inside the index window"
            };
            json!({"source": "none", "assertedEmptyBefore": first, "proof": proof})
        }
        None if req.asserted_new => {
            json!({"source": "none", "assertedEmptyBefore": first, "proof": "asserted by the caller (--assert-new), not proven"})
        }
        None => {
            let why = format!("asset existed before the index window (starts at {first}) and no baseline was given");
            for t in [HolderType::Account, HolderType::Contract, HolderType::ClaimableBalance, HolderType::LiquidityPool] {
                excluded.push((t, why.clone()));
            }
            json!({"source": "none", "complete": false})
        }
    };
    Ok(Plan { req, sac, token, canonical, issuer, rows, baseline_sum, excluded, baseline_desc })
}

/// Candidate keys read once per batch: trustlines grouped by asset (only the
/// assets asked for), accounts (only if native is asked for), claimable
/// balances and liquidity pools.
struct SharedKeys {
    trustlines: BTreeMap<String, Vec<LedgerKey>>,
    accounts: Vec<LedgerKey>,
    claimable_and_pools: Vec<LedgerKey>,
}

fn shared_keys(index: &StateIndex, plans: &[&Plan]) -> Result<SharedKeys> {
    let wanted: BTreeSet<&str> = plans.iter().filter(|p| p.req.asset != AssetId::Native).map(|p| p.canonical.as_str()).collect();
    let mut trustlines: BTreeMap<String, Vec<LedgerKey>> = BTreeMap::new();
    if !wanted.is_empty() {
        for k in index.keys_with_prefix(&prefix(1), usize::MAX)? {
            if let Some(hal_sources::Entry::Trustline { asset, .. }) = removed_entry(&k) {
                if wanted.contains(asset.as_str()) {
                    trustlines.entry(asset).or_default().push(k);
                }
            }
        }
    }
    let mut accounts = Vec::new();
    if plans.iter().any(|p| p.req.asset == AssetId::Native) {
        accounts = index.keys_with_prefix(&prefix(0), usize::MAX)?.into_iter().filter(|k| matches!(k, LedgerKey::Account(_))).collect();
    }
    let mut claimable_and_pools = Vec::new();
    if !plans.is_empty() {
        claimable_and_pools.extend(index.keys_with_prefix(&prefix(4), usize::MAX)?);
        claimable_and_pools.extend(index.keys_with_prefix(&prefix(5), usize::MAX)?);
    }
    Ok(SharedKeys { trustlines, accounts, claimable_and_pools })
}

pub fn snapshot(index: &StateIndex, req: &SnapshotRequest) -> Result<HoldersSnapshot> {
    snapshot_batch(index, std::slice::from_ref(req), 1)?.remove(0)
}

/// Many snapshots over one index (HAL-048): candidate keys are enumerated once
/// and the lake is scanned for RC-03 supply events once, over `[first, max N]`
/// for every SAC whose request can reconcile, with `workers` threads. Each
/// document is identical to what [`snapshot`] gives for that request alone.
/// Per-request problems (ledger outside the window, unsupported asset, ...) are
/// returned per item; an empty index or a failed event scan fails the batch.
/// The lake of the first request that needs events is used for the scan.
pub fn snapshot_batch(index: &StateIndex, reqs: &[SnapshotRequest], workers: usize) -> Result<Vec<Result<HoldersSnapshot>>> {
    let (first, last) = index.range()?.ok_or_else(|| HalError::new(ErrorCode::InvalidArgument, "index is empty"))?;
    let plans: Vec<Result<Plan>> = reqs.iter().map(|r| plan(index, r, first, last)).collect();
    let ok: Vec<&Plan> = plans.iter().filter_map(|p| p.as_ref().ok()).collect();
    let shared = shared_keys(index, &ok)?;
    let needing: Vec<&&Plan> = ok.iter().filter(|p| p.needs_events()).collect();
    let deltas = match needing.first().and_then(|p| p.req.lake) {
        Some(lake) => {
            let sacs: BTreeSet<String> = needing.iter().map(|p| p.sac.clone()).collect();
            let to = needing.iter().map(|p| p.req.at).max().unwrap_or(first);
            Some(EventDeltas::scan(lake, Some(&sacs), first, to, workers)?)
        }
        None => None,
    };
    Ok(plans.into_iter().map(|p| finish(index, p?, &shared, deltas.as_ref(), first, last)).collect())
}

fn finish(
    index: &StateIndex,
    p: Plan,
    shared: &SharedKeys,
    deltas: Option<&EventDeltas>,
    first: u32,
    last: u32,
) -> Result<HoldersSnapshot> {
    let req = p.req;
    // 1. Candidate keys.
    let mut keys: Vec<LedgerKey> = Vec::new();
    if req.asset == AssetId::Native {
        keys.extend(shared.accounts.iter().cloned());
    } else {
        let issuer = p.issuer.clone().unwrap_or_default();
        keys.extend(
            shared
                .trustlines
                .get(&p.canonical)
                .into_iter()
                .flatten()
                .filter(|k| !matches!(k, LedgerKey::Trustline(t) if t.account_id.to_string() == issuer))
                .cloned(),
        );
    }
    // A custom token's balances live only in its own storage.
    if p.token.is_none() {
        keys.extend(shared.claimable_and_pools.iter().cloned());
    }
    let mut sac_prefix = prefix(6);
    sac_prefix.extend(
        stellar_xdr::WriteXdr::to_xdr(
            &stellar_xdr::ScAddress::Contract(ContractId::from_str(&p.sac).unwrap()),
            stellar_xdr::Limits::none(),
        )
        .unwrap(),
    );
    keys.extend(index.keys_with_prefix(&sac_prefix, usize::MAX)?);
    // 2. Resolve at N.
    let resolved = query::resolve_opts(index, &keys, req.at, None, false)?;
    let mut changes = Vec::new();
    let mut unresolved = Vec::new();
    for (k, a) in keys.iter().zip(resolved) {
        match a {
            At::Entry { entry, archived, .. } if !archived || p.token.is_some() => {
                if matches!(entry.data, LedgerEntryData::Ttl(_)) {
                    continue;
                }
                if let Some(e) = holder_entry(&entry)? {
                    changes.push(EntryChange { ledger_sequence: req.at, ordinal: 0, kind: ChangeKind::Updated, entry: e });
                }
            }
            At::Entry { .. } | At::Absent => {
                if let Some(e) = removed_entry(k) {
                    changes.push(EntryChange { ledger_sequence: req.at, ordinal: 0, kind: ChangeKind::Removed, entry: e });
                }
            }
            At::Unresolved(why) => unresolved.push(json!({"key": query::key_b64(k), "reason": why})),
        }
    }
    if !unresolved.is_empty() {
        return Err(HalError::new(
            ErrorCode::LakeGap,
            format!("{} candidate keys unresolved at {}: {:?}", unresolved.len(), req.at, unresolved.first()),
        ));
    }
    // 3. Baseline seeds, then the index states on top.
    let mut resolvers: Vec<Box<dyn HolderResolver>> = resolvers_for(&req.asset, Some(&p.sac));
    for r in &p.rows {
        for res in resolvers.iter_mut() {
            res.seed(r)?;
        }
    }
    for c in &changes {
        for res in resolvers.iter_mut() {
            res.apply(c)?;
        }
    }
    let mut holders = Vec::new();
    for res in resolvers {
        holders.extend(res.finish()?);
    }
    // 5. Reference supply (RC-03, and RC-04 for a custom token) and checks.
    let mut checks = vec![Check { id: "RC-01".into(), status: CheckStatus::Pass }, Check { id: "RC-02".into(), status: CheckStatus::Pass }];
    let mut reference = None;
    let mut events_note = None;
    if p.needs_events() {
        let net = deltas.and_then(|d| d.net(&p.sac, first, req.at)).ok_or_else(|| {
            HalError::new(ErrorCode::LakeUnavailable, format!("no RC-03 event scan covers {} over [{first}, {}]", p.sac, req.at))
        })?;
        let r = p.baseline_sum + net;
        let holders_sum: i128 = holders.iter().map(|h| h.balance.0 as i128).sum();
        if r < 0 {
            return Err(HalError::new(ErrorCode::SupplyMismatch, format!("event-delta reference is negative ({r})")));
        }
        checks.push(Check { id: "RC-03".into(), status: if holders_sum == r { CheckStatus::Pass } else { CheckStatus::Fail } });
        reference = Some(SupplyReference { value: Amount(r as u128), method: "event_delta".into() });
        events_note = Some(
            json!({"sac": p.sac, "from": first, "to": req.at, "netMintBurnClawback": net.to_string(), "baselineSum": p.baseline_sum.to_string()}),
        );
    } else {
        checks.push(Check { id: "RC-03".into(), status: CheckStatus::Skipped });
    }
    // A token's own supply counter is the reference when there is one; RC-03 stays as a second check.
    let mut remaining = vec!["RC-04", "RC-05", "RC-06"];
    if let Some(token) = p.token.as_ref().filter(|_| p.excluded.is_empty()) {
        let supply = u128::try_from(token.total_supply).map_err(|_| HalError::new(ErrorCode::SupplyMismatch, "negative total supply"))?;
        let holders_sum: u128 = holders.iter().map(|h| h.balance.0).sum();
        checks.push(Check { id: "RC-04".into(), status: if holders_sum == supply { CheckStatus::Pass } else { CheckStatus::Fail } });
        reference = Some(SupplyReference { value: Amount(supply), method: "contract_total_supply".into() });
        remaining.remove(0);
    }
    for id in remaining {
        checks.push(Check { id: id.into(), status: CheckStatus::Skipped });
    }
    let info = index.ledger_info(req.at)?.ok_or_else(|| HalError::new(ErrorCode::LakeGap, format!("no header for {}", req.at)))?;
    let mut provenance = json!({
        "generator": {"name": "holders-at-ledger", "version": env!("CARGO_PKG_VERSION")},
        "requested": {"kind": "ledger", "value": req.at},
        "baseline": p.baseline_desc,
        "replay": {"source": "hal-state index", "fromLedger": first, "toLedger": req.at, "indexWindow": [first, last], "ledgerHash": hex::encode(info.hash)},
        "candidateKeys": keys.len(),
    });
    // Canonical output has no nulls: the member is omitted when RC-03 did not run.
    if let Some(e) = events_note {
        provenance["eventDelta"] = e;
    }
    hal_reconcile::assemble(AssembleInput {
        network: index.network()?,
        asset: req.asset.clone(),
        decimals: p.token.as_ref().map_or(7, |t| t.decimals),
        ledger_sequence: req.at,
        closed_at_unix: info.close_time,
        holders,
        excluded: p.excluded,
        reference,
        checks,
        provenance: Some(provenance),
    })
}

/// Classic assets whose issuer account was created inside the index window
/// (so a no-baseline snapshot of them is provably complete), with the number of
/// trustline keys the index holds for each. Sorted by trustline count, descending.
pub fn assets_issued_in_window(index: &StateIndex) -> Result<Vec<(String, usize)>> {
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for k in index.keys_with_prefix(&prefix(1), usize::MAX)? {
        if let Some(hal_sources::Entry::Trustline { asset, .. }) = removed_entry(&k) {
            if !asset.starts_with("pool:") {
                *counts.entry(asset).or_default() += 1;
            }
        }
    }
    let mut out = Vec::new();
    for (asset, n) in counts {
        let issuer = asset.split_once(':').map(|x| x.1.to_string()).unwrap_or_default();
        if issuer_created_in_window(index, &issuer)? {
            out.push((asset, n));
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    Ok(out)
}
