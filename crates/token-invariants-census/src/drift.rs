// SPDX-License-Identifier: Apache-2.0
//! Event-replay drift detector (INV-024; IV-EVT-07 applied to mainnet data).
//!
//! For every transaction in the sample, the balance change implied by the
//! token's own SEP-41 events is compared, holder by holder, with the change of
//! the holder's balance entry in storage (pre/post `LedgerEntry` from ledger
//! meta). A difference is drift: replaying events would not reproduce
//! `balance()`. This needs no history before the sample, so a bounded window
//! is enough; holders whose balance entry is *created* inside the sample are
//! also reconstructed absolutely (start from zero).
//!
//! Balance storage is contract-specific. Recognised layouts (SPEC 11.4):
//! * contract data, key `Vec[Symbol(S), .., Address, ..]` with exactly one
//!   address, value a number (`i128`, `u128`, `i64`, `u64`) or a map with an
//!   `amount`/`balance` number (the SAC stores `{amount, authorized, clawback}`);
//! * trustlines, for Stellar Asset Contract rows (classic `G...` holders).
//!
//! If several contract-data layouts exist, the one keyed `Balance`
//! (case-insensitive) wins, otherwise the one that reconciles best; the choice
//! and all candidates are reported. The output columns map onto Hubble's
//! `contract_token_balance_sources` seed (`balance_key_symbol`,
//! `holder_key_index`, `amount_value_type`).

use crate::events;
use crate::obs::TxObs;
use crate::scval::{from_b64, i128_of, map_get, symbol_of};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use stellar_xdr::{LedgerEntry, LedgerEntryData, ScAddress, ScVal, TrustLineAsset};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Layout {
    ContractData { symbol: String, holder_index: usize, field: Option<String>, value_type: String },
    Trustline,
}

impl Layout {
    pub fn label(&self) -> String {
        match self {
            Layout::ContractData { symbol, holder_index, field, value_type } => match field {
                Some(f) => format!("Vec[Symbol({symbol}),Address@{holder_index}] -> map.{f}:{value_type}"),
                None => format!("Vec[Symbol({symbol}),Address@{holder_index}] -> {value_type}"),
            },
            Layout::Trustline => "trustline".into(),
        }
    }
    fn is_balance_symbol(&self) -> bool {
        matches!(self, Layout::ContractData { symbol, .. } if symbol.eq_ignore_ascii_case("balance"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BalanceEntry {
    pub holder: String,
    pub amount: i128,
    pub layout: Layout,
}

/// Token context for recognition.
#[derive(Debug, Clone, Default)]
pub struct TokenCtx {
    pub contract: String,
    /// SEP-11 asset of a Stellar Asset Contract (`native` or `CODE:ISSUER`).
    pub sac_asset: Option<String>,
}

impl TokenCtx {
    pub fn issuer(&self) -> Option<&str> {
        self.sac_asset.as_deref().and_then(|a| a.split_once(':')).map(|(_, i)| i)
    }
    pub fn is_native(&self) -> bool {
        self.sac_asset.as_deref() == Some("native")
    }
}

fn numeric(v: &ScVal) -> Option<(i128, &'static str)> {
    let t = match v {
        ScVal::I128(_) => "i128",
        ScVal::U128(_) => "u128",
        ScVal::I64(_) => "i64",
        ScVal::U64(_) => "u64",
        _ => return None,
    };
    i128_of(v).map(|x| (x, t))
}

pub fn trustline_asset_str(a: &TrustLineAsset) -> Option<String> {
    match a {
        TrustLineAsset::Native => Some("native".into()),
        TrustLineAsset::CreditAlphanum4(x) => Some(format!("{}:{}", x.asset_code, x.issuer)),
        TrustLineAsset::CreditAlphanum12(x) => Some(format!("{}:{}", x.asset_code, x.issuer)),
        TrustLineAsset::PoolShare(_) => None,
    }
}

/// Recognise a balance-candidate entry of the token.
pub fn recognise(ctx: &TokenCtx, data: &LedgerEntryData) -> Option<BalanceEntry> {
    match data {
        LedgerEntryData::ContractData(cd) => {
            if cd.contract.to_string() != ctx.contract {
                return None;
            }
            let ScVal::Vec(Some(items)) = &cd.key else { return None };
            if items.len() < 2 {
                return None;
            }
            let symbol = symbol_of(&items[0])?;
            let addr_pos: Vec<(usize, &ScAddress)> = items
                .iter()
                .enumerate()
                .skip(1)
                .filter_map(|(i, v)| match v {
                    ScVal::Address(a) => Some((i, a)),
                    _ => None,
                })
                .collect();
            let [(holder_index, holder)] = addr_pos.as_slice() else { return None };
            let (amount, field, value_type) = match &cd.val {
                ScVal::Map(Some(m)) => {
                    let (f, (x, t)) = ["amount", "balance"].iter().find_map(|f| map_get(m, f).and_then(numeric).map(|n| (*f, n)))?;
                    (x, Some(f.to_string()), t)
                }
                v => {
                    let (x, t) = numeric(v)?;
                    (x, None, t)
                }
            };
            Some(BalanceEntry {
                holder: crate::scval::base_holder(holder),
                amount,
                layout: Layout::ContractData { symbol, holder_index: *holder_index, field, value_type: value_type.into() },
            })
        }
        LedgerEntryData::Trustline(t) => {
            let want = ctx.sac_asset.as_deref()?;
            (trustline_asset_str(&t.asset)?.as_str() == want).then(|| BalanceEntry {
                holder: t.account_id.to_string(),
                amount: t.balance as i128,
                layout: Layout::Trustline,
            })
        }
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Mismatch {
    pub ledger: u32,
    pub tx_hash: String,
    pub holder: String,
    pub event_delta: String,
    pub storage_delta: String,
}

#[derive(Debug, Clone, Serialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Reconciliation {
    /// Every balance-candidate layout seen, with the number of entry changes.
    pub candidate_layouts: BTreeMap<String, u32>,
    /// Layouts used for the comparison (`None` when no candidate was found).
    pub chosen_layouts: Vec<Layout>,
    pub txs_in_sample: u32,
    pub txs_with_sep41_events: u32,
    /// Transactions with at least one in-scope holder comparison.
    pub txs_compared: u32,
    pub holder_checks: u32,
    pub matches: u32,
    pub mismatch_count: u32,
    /// First 20 mismatches, in sample order.
    pub mismatches: Vec<Mismatch>,
    /// Mismatches where storage moved and the token emitted no SEP-41 event at all in that transaction.
    pub silent_storage_changes: u32,
    /// Balance entries created inside the sample (absolute reconstruction from zero possible).
    pub created_in_sample: u32,
    pub created_reconstructed: u32,
    /// Holder deltas skipped: native XLM `G...` holders (account balances, fee events; covered by SDF's Go `VerifyEvents`), the SAC issuer.
    pub out_of_scope_holder_deltas: u32,
    /// SEP-41-named events whose shape could not be replayed.
    pub undecodable_sep41_events: u32,
}

struct TxDecoded {
    ledger: u32,
    tx_hash: String,
    sep41_events: u32,
    event_deltas: BTreeMap<String, i128>,
    /// (pre, post) recognised entries per change.
    changes: Vec<(Option<BalanceEntry>, Option<BalanceEntry>)>,
}

fn decode_entry(ctx: &TokenCtx, x: &Option<String>) -> Option<BalanceEntry> {
    let e: LedgerEntry = from_b64(x.as_deref()?).ok()?;
    recognise(ctx, &e.data)
}

fn decode_txs(ctx: &TokenCtx, txs: &[TxObs], undecodable: &mut u32) -> Vec<TxDecoded> {
    txs.iter()
        .map(|t| {
            let mut event_deltas = BTreeMap::new();
            let mut sep41 = 0;
            for e in &t.events {
                let topics: Vec<ScVal> = e.topics_xdr.iter().filter_map(|x| from_b64(x).ok()).collect();
                let Ok(data) = from_b64::<ScVal>(&e.data_xdr) else { continue };
                let d = events::decode(&topics, &data);
                if events::SEP41_NAMES.contains(&d.name.as_str()) {
                    sep41 += 1;
                    if matches!(d.classification, events::Class::Deviation(_)) {
                        *undecodable += 1;
                    }
                }
                for (h, x) in d.deltas {
                    *event_deltas.entry(h).or_insert(0) += x;
                }
            }
            let changes = t.changes.iter().map(|c| (decode_entry(ctx, &c.pre_xdr), decode_entry(ctx, &c.post_xdr))).collect();
            TxDecoded { ledger: t.ledger, tx_hash: t.tx_hash.clone(), sep41_events: sep41, event_deltas, changes }
        })
        .collect()
}

fn in_scope(ctx: &TokenCtx, holder: &str) -> bool {
    if ctx.is_native() && holder.starts_with('G') {
        return false;
    }
    ctx.issuer() != Some(holder)
}

fn compare(ctx: &TokenCtx, txs: &[TxDecoded], layouts: &BTreeSet<Layout>, mut r: Reconciliation) -> Reconciliation {
    for t in txs {
        let mut storage: BTreeMap<String, i128> = BTreeMap::new();
        let mut created: BTreeSet<String> = BTreeSet::new();
        for (pre, post) in &t.changes {
            let pre = pre.as_ref().filter(|b| layouts.contains(&b.layout));
            let post = post.as_ref().filter(|b| layouts.contains(&b.layout));
            let Some(holder) = pre.or(post).map(|b| b.holder.clone()) else { continue };
            if pre.is_none() && post.is_some() {
                created.insert(holder.clone());
            }
            let d = post.map_or(0, |b| b.amount) - pre.map_or(0, |b| b.amount);
            *storage.entry(holder).or_insert(0) += d;
        }
        let holders: BTreeSet<&String> = storage.keys().chain(t.event_deltas.keys()).collect();
        let mut compared = false;
        for h in holders {
            let ev = t.event_deltas.get(h).copied().unwrap_or(0);
            let st = storage.get(h).copied().unwrap_or(0);
            if ev == 0 && st == 0 {
                continue;
            }
            if !in_scope(ctx, h) {
                r.out_of_scope_holder_deltas += 1;
                continue;
            }
            compared = true;
            r.holder_checks += 1;
            if ev == st {
                r.matches += 1;
                if created.contains(h) {
                    r.created_reconstructed += 1;
                }
            } else {
                r.mismatch_count += 1;
                if t.sep41_events == 0 {
                    r.silent_storage_changes += 1;
                }
                if r.mismatches.len() < 20 {
                    r.mismatches.push(Mismatch {
                        ledger: t.ledger,
                        tx_hash: t.tx_hash.clone(),
                        holder: h.clone(),
                        event_delta: ev.to_string(),
                        storage_delta: st.to_string(),
                    });
                }
            }
        }
        r.created_in_sample += created.iter().filter(|h| in_scope(ctx, h)).count() as u32;
        if compared {
            r.txs_compared += 1;
        }
    }
    r
}

/// Contract-holder balance layout of the Stellar Asset Contract: key `Balance(Address)`, value `{amount: i128, authorized, clawback}`.
pub fn sac_contract_layout() -> Layout {
    Layout::ContractData { symbol: "Balance".into(), holder_index: 1, field: Some("amount".into()), value_type: "i128".into() }
}

/// Reconcile event replay with storage over the sampled transactions.
pub fn reconcile(ctx: &TokenCtx, txs: &[TxObs]) -> Reconciliation {
    let mut undecodable = 0;
    let decoded = decode_txs(ctx, txs, &mut undecodable);
    let mut base = Reconciliation {
        txs_in_sample: txs.len() as u32,
        txs_with_sep41_events: decoded.iter().filter(|t| t.sep41_events > 0).count() as u32,
        undecodable_sep41_events: undecodable,
        ..Reconciliation::default()
    };
    let mut cands: BTreeMap<Layout, u32> = BTreeMap::new();
    for t in &decoded {
        for (pre, post) in &t.changes {
            if let Some(b) = pre.as_ref().or(post.as_ref()) {
                *cands.entry(b.layout.clone()).or_insert(0) += 1;
            }
        }
    }
    base.candidate_layouts = cands.iter().map(|(l, n)| (l.label(), *n)).collect();
    // SAC rows: the host defines the layouts (trustlines for G holders, `Balance(Address) -> {amount,..}` for C holders).
    if ctx.sac_asset.is_some() {
        let mut chosen = BTreeSet::from([sac_contract_layout()]);
        if !ctx.is_native() {
            chosen.insert(Layout::Trustline);
        }
        base.chosen_layouts = chosen.iter().cloned().collect();
        return compare(ctx, &decoded, &chosen, base);
    }
    if cands.is_empty() {
        return base;
    }
    let chosen: BTreeSet<Layout> =
        if let Some(l) = cands.iter().filter(|(l, _)| l.is_balance_symbol()).max_by_key(|(_, n)| **n).map(|(l, _)| l.clone()) {
            BTreeSet::from([l])
        } else {
            // No `Balance` key: take the candidate that reconciles best (most matches, then fewest mismatches).
            cands
                .keys()
                .map(|l| {
                    let set = BTreeSet::from([l.clone()]);
                    let r = compare(ctx, &decoded, &set, Reconciliation::default());
                    ((r.matches, std::cmp::Reverse(r.mismatch_count)), set)
                })
                .max_by(|a, b| a.0.cmp(&b.0))
                .map(|(_, s)| s)
                .unwrap_or_default()
        };
    base.chosen_layouts = chosen.iter().cloned().collect();
    compare(ctx, &decoded, &chosen, base)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::obs::{ChangeObs, RawEvent};
    use crate::scval::b64;
    use stellar_xdr::{ContractDataDurability, ContractDataEntry, ExtensionPoint, Int128Parts, LedgerEntryExt, ScSymbol, ScVal};

    const TOKEN: &str = "CAS3FL6TLZKDGGSISDBWGGPXT3NRR4DYTZD7YOD3HMYO6LTJUVGRVEAM";
    const G1: &str = "GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN";
    const G2: &str = "GA7QYNF7SOWQ3GLR2BGMZEHXAVIRZA4KVWLTJJFC7MGXUA74P7UJVSGZ";

    fn sym(s: &str) -> ScVal {
        ScVal::Symbol(ScSymbol(s.try_into().unwrap()))
    }
    fn i(x: i128) -> ScVal {
        ScVal::I128(Int128Parts { hi: (x >> 64) as i64, lo: x as u64 })
    }
    fn bal_entry(symbol: &str, holder: &str, amount: i128) -> LedgerEntry {
        LedgerEntry {
            last_modified_ledger_seq: 1,
            data: LedgerEntryData::ContractData(ContractDataEntry {
                ext: ExtensionPoint::V0,
                contract: TOKEN.parse().unwrap(),
                key: ScVal::Vec(Some(vec![sym(symbol), ScVal::Address(holder.parse().unwrap())].try_into().unwrap())),
                durability: ContractDataDurability::Persistent,
                val: i(amount),
            }),
            ext: LedgerEntryExt::V0,
        }
    }
    fn change(symbol: &str, holder: &str, pre: Option<i128>, post: Option<i128>) -> ChangeObs {
        let any = bal_entry(symbol, holder, 0);
        ChangeObs {
            key_xdr: b64(&any.to_key()),
            pre_xdr: pre.map(|a| b64(&bal_entry(symbol, holder, a))),
            post_xdr: post.map(|a| b64(&bal_entry(symbol, holder, a))),
        }
    }
    fn ev(name: &str, addrs: &[&str], amount: i128) -> RawEvent {
        let mut topics = vec![b64(&sym(name))];
        topics.extend(addrs.iter().map(|a| b64(&ScVal::Address(a.parse().unwrap()))));
        RawEvent { ledger: 10, tx_hash: "aa".into(), topics_xdr: topics, data_xdr: b64(&i(amount)), in_successful_call: true }
    }
    fn tx(events: Vec<RawEvent>, changes: Vec<ChangeObs>) -> TxObs {
        TxObs { ledger: 10, close_time: 0, tx_hash: "aa".into(), events, changes }
    }
    fn ctx() -> TokenCtx {
        TokenCtx { contract: TOKEN.into(), sac_asset: None }
    }

    #[test]
    fn consistent_transfer_and_created_holder() {
        let t = tx(
            vec![ev("transfer", &[G1, G2], 40)],
            vec![change("Balance", G1, Some(100), Some(60)), change("Balance", G2, None, Some(40))],
        );
        let r = reconcile(&ctx(), &[t]);
        assert_eq!((r.matches, r.mismatch_count, r.created_in_sample, r.created_reconstructed), (2, 0, 1, 1), "{r:?}");
        assert_eq!(r.chosen_layouts.len(), 1);
        assert_eq!(r.chosen_layouts[0].label(), "Vec[Symbol(Balance),Address@1] -> i128");
    }

    #[test]
    fn silent_mint_is_drift() {
        // The pattern reported for Comet's CPAL in wallet-backend#610 / PR #764: shares minted, no event.
        let t = tx(vec![], vec![change("Balance", G1, Some(5), Some(105))]);
        let r = reconcile(&ctx(), &[t]);
        assert_eq!((r.mismatch_count, r.silent_storage_changes), (1, 1), "{r:?}");
        assert_eq!(r.mismatches[0].storage_delta, "100");
        assert_eq!(r.mismatches[0].event_delta, "0");
    }

    #[test]
    fn event_without_storage_change_is_drift() {
        let t = tx(vec![ev("mint", &[G1], 7)], vec![]);
        // No candidate layout at all -> nothing chosen, no comparison (reported as layout-unknown upstream).
        let r = reconcile(&ctx(), std::slice::from_ref(&t));
        assert!(r.chosen_layouts.is_empty());
        // With a layout known from another tx, the missing storage change is a mismatch.
        let t2 = tx(vec![ev("mint", &[G2], 1)], vec![change("Balance", G2, Some(0), Some(1))]);
        let r = reconcile(&ctx(), &[t, t2]);
        assert_eq!((r.matches, r.mismatch_count), (1, 1), "{r:?}");
    }

    #[test]
    fn non_balance_layout_chosen_by_fit() {
        let t = tx(
            vec![ev("transfer", &[G1, G2], 3)],
            vec![change("Shares", G1, Some(10), Some(7)), change("Shares", G2, Some(0), Some(3)), change("Locked", G1, Some(1), Some(9))],
        );
        let r = reconcile(&ctx(), &[t]);
        assert_eq!(r.chosen_layouts[0].label(), "Vec[Symbol(Shares),Address@1] -> i128");
        assert_eq!((r.matches, r.mismatch_count), (2, 0));
        assert_eq!(r.candidate_layouts.len(), 2);
    }

    #[test]
    fn sac_rows_use_host_layouts_and_skip_native_accounts() {
        // Native XLM: a G->G transfer with no storage in scope is skipped, not a mismatch.
        let t = tx(vec![ev("transfer", &[G1, G2], 4)], vec![]);
        let native = TokenCtx { contract: TOKEN.into(), sac_asset: Some("native".into()) };
        let r = reconcile(&native, std::slice::from_ref(&t));
        assert_eq!(r.chosen_layouts, vec![sac_contract_layout()]);
        assert_eq!((r.holder_checks, r.out_of_scope_holder_deltas), (0, 2), "{r:?}");
        // Credit SAC: the issuer is out of scope; G holders compare against trustlines (none here -> mismatch).
        let credit = TokenCtx { contract: TOKEN.into(), sac_asset: Some(format!("USDC:{G1}")) };
        let r = reconcile(&credit, &[t]);
        assert_eq!((r.holder_checks, r.mismatch_count, r.out_of_scope_holder_deltas), (1, 1, 1), "{r:?}");
    }

    #[test]
    fn removed_entry_counts_as_zero() {
        let t = tx(vec![ev("burn", &[G1], 5)], vec![change("Balance", G1, Some(5), None)]);
        let r = reconcile(&ctx(), &[t]);
        assert_eq!((r.matches, r.mismatch_count), (1, 0), "{r:?}");
    }
}
