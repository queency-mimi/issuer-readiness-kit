// SPDX-License-Identifier: Apache-2.0
//! Offline analysis: one observation file -> one census row (SPEC 11.6).

use crate::drift::{self, recognise, Layout, Reconciliation, TokenCtx};
use crate::events::{self, Class};
use crate::interface::{self, InterfaceReport};
use crate::obs::{RawEvent, SimResult, TokenObs};
use crate::scval::{from_b64, i128_of, shape};
use serde::Serialize;
use std::collections::BTreeMap;
use stellar_xdr::{LedgerEntry, LedgerEntryData, ScVal};

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Metadata {
    pub decimals: Option<u32>,
    pub name: Option<String>,
    pub symbol: Option<String>,
    /// Conformance issues: failed reads, wrong return types, empty strings, unusual decimals.
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct EventReport {
    pub rpc_events_sampled: u32,
    pub ledger_events_sampled: u32,
    /// `name [topics] -> data` with counts, over both samples.
    pub shapes: BTreeMap<String, u32>,
    /// Classification of SEP-41-named events (`conforming`, `legacy-admin-topic`, `deviation:...`).
    pub classes: BTreeMap<String, u32>,
    /// Data format of SEP-41-named events: `single` (i128 / approve vec) or `map`.
    pub data_formats: BTreeMap<String, u32>,
    /// `to_muxed_id` value types seen in transfer/mint map data.
    pub to_muxed_id_types: BTreeMap<String, u32>,
    /// `to_muxed_id` == u64 0 (cf. stellar-etl#450).
    pub zero_muxed_id: u32,
    pub muxed_address_topics: u32,
    /// Counterparties that hold no storage balance: `B` (claimable balance), `L` (liquidity pool).
    pub non_holder_counterparties: BTreeMap<String, u32>,
    /// Custom (non-SEP-41) event names seen.
    pub custom_event_names: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct TipReport {
    pub checked: u32,
    pub matches: u32,
    /// `holder: balance()=x storage=y` or a read problem.
    pub differences: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SeedSuggestion {
    pub contract_id: String,
    pub balance_key_symbol: String,
    pub holder_key_index: usize,
    pub amount_value_type: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub contract: String,
    pub code: Option<String>,
    pub origin: Vec<String>,
    pub holders_reported: Option<u64>,
    pub executable: String,
    pub wasm_hash: Option<String>,
    /// `rssdkver` from `contractmetav0` (soroban-sdk version that built the Wasm), when present.
    pub sdk_version: Option<String>,
    pub metadata: Metadata,
    pub interface: Option<InterfaceReport>,
    pub interface_note: Option<String>,
    pub events: EventReport,
    pub reconciliation: Reconciliation,
    pub tip: TipReport,
    /// `consistent | drift | layout-unknown | no-comparable-change | no-activity-in-sample`.
    pub replay_verdict: String,
    /// `sep41-v0.5 | sep41-v0.5+map | legacy-shapes | deviating | none-seen`.
    pub event_shape_verdict: String,
    /// Catalogue invariants observable from chain data: `pass | fail | not-observed`.
    pub invariants_observed: BTreeMap<String, String>,
    /// Row for Hubble's `contract_token_balance_sources` seed, when replay drifts and a layout is known.
    pub hubble_seed_suggestion: Option<SeedSuggestion>,
    pub notes: Vec<String>,
}

fn sim_val(s: &SimResult) -> Result<ScVal, String> {
    if !s.ok {
        return Err(s.error.clone().unwrap_or_else(|| "simulation failed".into()));
    }
    from_b64(s.retval_xdr.as_deref().unwrap_or(""))
}

/// First line of an error, without the host's diagnostic event log.
fn short(e: &str) -> String {
    let first = e.split("Event log").next().unwrap_or(e);
    let one = first.replace('\n', " ");
    one.trim().chars().take(160).collect()
}

fn metadata(o: &TokenObs) -> Metadata {
    let mut m = Metadata::default();
    match sim_val(&o.decimals) {
        Ok(ScVal::U32(d)) => {
            m.decimals = Some(d);
            if d > 18 {
                m.issues.push(format!("decimals {d} > 18 (project policy flag; SEP-41 sets no bound)"));
            }
        }
        Ok(v) => m.issues.push(format!("decimals() returns {}, SEP-41 says u32", shape(&v))),
        Err(e) => m.issues.push(format!("decimals() failed: {}", short(&e))),
    }
    for (label, s, slot) in [("name", &o.name, &mut m.name), ("symbol", &o.symbol, &mut m.symbol)] {
        match sim_val(s) {
            Ok(ScVal::String(x)) => {
                let t = x.to_utf8_string_lossy();
                if t.trim().is_empty() {
                    m.issues.push(format!("{label}() is empty"));
                }
                *slot = Some(t);
            }
            Ok(v) => m.issues.push(format!("{label}() returns {}, SEP-41 says String", shape(&v))),
            Err(e) => m.issues.push(format!("{label}() failed: {}", short(&e))),
        }
    }
    m
}

fn decode_raw(e: &RawEvent) -> Option<events::Decoded> {
    let topics: Vec<ScVal> = e.topics_xdr.iter().map(|t| from_b64(t)).collect::<Result<_, _>>().ok()?;
    let data: ScVal = from_b64(&e.data_xdr).ok()?;
    let d = events::decode(&topics, &data);
    Some(d)
}

fn event_report(o: &TokenObs) -> EventReport {
    let mut r = EventReport { rpc_events_sampled: o.rpc_events.len() as u32, ..EventReport::default() };
    let ledger_events: Vec<&RawEvent> = o.txs.iter().flat_map(|t| t.events.iter()).collect();
    r.ledger_events_sampled = ledger_events.len() as u32;
    let mut custom = std::collections::BTreeSet::new();
    for e in o.rpc_events.iter().filter(|e| e.in_successful_call).chain(ledger_events) {
        let Some(d) = decode_raw(e) else { continue };
        *r.shapes.entry(d.shape.clone()).or_insert(0) += 1;
        if d.classification == Class::NotSep41 {
            custom.insert(d.name.clone());
            continue;
        }
        *r.classes.entry(d.classification.label()).or_insert(0) += 1;
        let fmt = if d.shape.ends_with('}') { "map" } else { "single" };
        *r.data_formats.entry(fmt.into()).or_insert(0) += 1;
        if let Some(t) = &d.muxed.to_muxed_id {
            *r.to_muxed_id_types.entry(t.clone()).or_insert(0) += 1;
        }
        r.zero_muxed_id += d.muxed.zero_id as u32;
        r.muxed_address_topics += d.muxed.muxed_topic as u32;
        for c in &d.non_holder_counterparties {
            *r.non_holder_counterparties.entry(c[..1].to_string()).or_insert(0) += 1;
        }
    }
    r.custom_event_names = custom.into_iter().collect();
    r
}

fn tip_report(ctx: &TokenCtx, o: &TokenObs) -> TipReport {
    let mut r = TipReport::default();
    for t in &o.tip {
        r.checked += 1;
        let bal = sim_val(&t.balance).map(|v| i128_of(&v));
        let stored = t.entry_xdr.as_deref().map(|x| from_b64::<LedgerEntryData>(x).map(|d| recognise(ctx, &d).map(|b| b.amount)));
        match (bal, stored) {
            (Ok(Some(b)), Some(Ok(Some(s)))) if b == s => r.matches += 1,
            (Ok(Some(b)), Some(Ok(Some(s)))) => r.differences.push(format!("{}: balance()={b} storage={s}", t.holder)),
            (Ok(Some(b)), None) => r.differences.push(format!("{}: balance()={b}, entry absent at tip (archived or removed)", t.holder)),
            (Err(e), _) => r.differences.push(format!("{}: balance() failed: {}", t.holder, short(&e))),
            (Ok(None), _) => r.differences.push(format!("{}: balance() returned a non-integer", t.holder)),
            (_, Some(Err(e))) => r.differences.push(format!("{}: entry decode failed: {e}", t.holder)),
            (_, Some(Ok(None))) => r.differences.push(format!("{}: entry at tip not recognised as a balance", t.holder)),
        }
    }
    r
}

fn negative_storage(ctx: &TokenCtx, o: &TokenObs) -> bool {
    o.txs.iter().flat_map(|t| t.changes.iter()).any(|c| {
        c.post_xdr
            .as_deref()
            .and_then(|x| from_b64::<LedgerEntry>(x).ok())
            .and_then(|e| recognise(ctx, &e.data))
            .is_some_and(|b| b.amount < 0)
    })
}

fn class_status(ev: &EventReport, o: &TokenObs, name: &str) -> String {
    let mut seen = false;
    let mut bad = false;
    for e in o.rpc_events.iter().chain(o.txs.iter().flat_map(|t| t.events.iter())) {
        if let Some(d) = decode_raw(e) {
            if d.name == name {
                seen = true;
                bad |= matches!(d.classification, Class::Deviation(_) | Class::LegacyAdminTopic);
            }
        }
    }
    let _ = ev;
    match (seen, bad) {
        (false, _) => "not-observed".into(),
        (true, false) => "pass".into(),
        (true, true) => "fail".into(),
    }
}

pub fn analyze(o: &TokenObs) -> Row {
    let ctx = TokenCtx { contract: o.token.contract.clone(), sac_asset: o.token.sac_asset.clone() };
    let metadata = metadata(o);
    let (interface, interface_note) = match (o.executable.kind.as_str(), &o.executable.spec_xdr) {
        ("stellar-asset", _) => (None, Some(interface::SAC_NOTE.to_string())),
        ("wasm", Some(s)) => {
            use base64::Engine as _;
            match base64::engine::general_purpose::STANDARD.decode(s).map_err(|e| e.to_string()).and_then(|b| crate::wasm::spec_entries(&b))
            {
                Ok(spec) => (Some(interface::check(&spec)), None),
                Err(e) => (None, Some(format!("spec unreadable: {e}"))),
            }
        }
        ("wasm", None) => (None, Some("wasm has no contractspecv0 section (or code unavailable)".into())),
        (k, _) => (None, Some(format!("executable {k}: {}", o.executable.error.as_deref().unwrap_or("")))),
    };
    let events = event_report(o);
    let reconciliation = drift::reconcile(&ctx, &o.txs);
    let tip = tip_report(&ctx, o);
    let replay_verdict = if reconciliation.holder_checks == 0 {
        if o.txs.is_empty() {
            "no-activity-in-sample"
        } else if reconciliation.chosen_layouts.is_empty() {
            "layout-unknown"
        } else {
            "no-comparable-change"
        }
    } else if reconciliation.mismatch_count > 0 {
        "drift"
    } else {
        "consistent"
    }
    .to_string();
    let sep41_total: u32 = events.classes.values().sum();
    let deviating = events.classes.keys().any(|k| k.starts_with("deviation"));
    let legacy = events.classes.contains_key("legacy-admin-topic");
    let event_shape_verdict = if sep41_total == 0 {
        "none-seen"
    } else if deviating {
        "deviating"
    } else if legacy {
        "legacy-shapes"
    } else if events.data_formats.contains_key("map") {
        "sep41-v0.5+map"
    } else {
        "sep41-v0.5"
    }
    .to_string();
    let mut inv = BTreeMap::new();
    inv.insert("IV-EVT-01".to_string(), class_status(&events, o, "transfer"));
    inv.insert("IV-EVT-03".to_string(), class_status(&events, o, "mint"));
    inv.insert("IV-EVT-04".to_string(), class_status(&events, o, "burn"));
    inv.insert(
        "IV-EVT-07".to_string(),
        match replay_verdict.as_str() {
            "consistent" => "pass",
            "drift" => "fail",
            _ => "not-observed",
        }
        .into(),
    );
    inv.insert(
        "IV-S41-03".to_string(),
        if negative_storage(&ctx, o) {
            "fail"
        } else if reconciliation.candidate_layouts.is_empty() {
            "not-observed"
        } else {
            "pass"
        }
        .into(),
    );
    let hubble_seed_suggestion = (replay_verdict == "drift" && ctx.sac_asset.is_none())
        .then(|| {
            reconciliation.chosen_layouts.iter().find_map(|l| match l {
                Layout::ContractData { symbol, holder_index, field, value_type } => Some(SeedSuggestion {
                    contract_id: o.token.contract.clone(),
                    balance_key_symbol: symbol.clone(),
                    holder_key_index: *holder_index,
                    amount_value_type: field.clone().unwrap_or_else(|| value_type.clone()),
                }),
                Layout::Trustline => None,
            })
        })
        .flatten();
    let mut notes = o.provenance.notes.clone();
    if o.provenance.txs_truncated > 0 {
        notes.push(format!("{} sampled transactions dropped by the per-token cap", o.provenance.txs_truncated));
    }
    if ctx.is_native() {
        notes.push(
            "native XLM: only contract (C...) holders reconciled; account balances also move by fees (SDF Go VerifyEvents covers them)"
                .into(),
        );
    }
    Row {
        contract: o.token.contract.clone(),
        code: o.token.code.clone(),
        origin: o.token.origin.clone(),
        holders_reported: o.token.holders_reported,
        executable: o.executable.kind.clone(),
        wasm_hash: o.executable.wasm_hash.clone(),
        sdk_version: o.executable.meta.iter().find(|(k, _)| k == "rssdkver").map(|(_, v)| v.clone()),
        metadata,
        interface,
        interface_note,
        events,
        reconciliation,
        tip,
        replay_verdict,
        event_shape_verdict,
        invariants_observed: inv,
        hubble_seed_suggestion,
        notes,
    }
}
