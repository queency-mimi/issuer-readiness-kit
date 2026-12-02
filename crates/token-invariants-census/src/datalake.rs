// SPDX-License-Identifier: Apache-2.0
//! Public Galexie data lake (SDF, AWS Open Data): object naming, fetch,
//! zstd decode, XDR parse, and extraction of the transactions that touched a
//! token (its events and its balance-candidate entry changes).
//!
//! Layout read from `<base>/.config.json` on 2026-11-03:
//! `{"networkPassphrase":"Public Global Stellar Network ; September 2015",
//! "version":"1.0","compression":"zstd","ledgersPerBatch":1,"batchesPerPartition":64000}`.

use crate::drift::TokenCtx;
use crate::net::Http;
use crate::obs::{ChangeObs, RawEvent, TxObs};
use crate::scval::b64;
use std::collections::BTreeMap;
use std::io::Read;
use stellar_xdr::{
    ContractEvent, ContractEventBody, ContractId, LedgerCloseMeta, LedgerCloseMetaBatch, LedgerEntry, LedgerEntryChange,
    LedgerEntryChanges, LedgerEntryData, LedgerKey, Limits, ReadXdr, ScAddress, ScVal, TransactionMeta, TransactionResultPair,
    TransactionResultResult,
};

pub const BASE_URL: &str = "https://aws-public-blockchain.s3.us-east-2.amazonaws.com/v1.1/stellar/ledgers/pubnet";
pub const LEDGERS_PER_FILE: u32 = 1;
pub const FILES_PER_PARTITION: u32 = 64_000;

/// Object path relative to the base, e.g. `FC1BE7FF--65280000-65343999/FC1BC0EF--65290000.xdr.zst`.
pub fn object_path(seq: u32) -> String {
    let per_part = LEDGERS_PER_FILE * FILES_PER_PARTITION;
    let ps = (seq / per_part) * per_part;
    let pe = ps + per_part - 1;
    let fs = (seq / LEDGERS_PER_FILE) * LEDGERS_PER_FILE;
    let fname = if LEDGERS_PER_FILE == 1 {
        format!("{:08X}--{fs}.xdr.zst", u32::MAX - fs)
    } else {
        format!("{:08X}--{fs}-{}.xdr.zst", u32::MAX - fs, fs + LEDGERS_PER_FILE - 1)
    };
    format!("{:08X}--{ps}-{pe}/{fname}", u32::MAX - ps)
}

pub fn decompress(zst: &[u8]) -> Result<Vec<u8>, String> {
    let mut d = ruzstd::decoding::StreamingDecoder::new(zst).map_err(|e| format!("zstd: {e}"))?;
    let mut out = vec![];
    d.read_to_end(&mut out).map_err(|e| format!("zstd: {e}"))?;
    Ok(out)
}

pub fn parse_batch(xdr: &[u8]) -> Result<LedgerCloseMetaBatch, String> {
    LedgerCloseMetaBatch::from_xdr(xdr, Limits::none()).map_err(|e| format!("LedgerCloseMetaBatch: {e}"))
}

/// Fetch one ledger's meta. `Ok(None)` when the object does not exist (not exported yet).
pub fn fetch(http: &mut Http, seq: u32) -> Result<Option<LedgerCloseMeta>, String> {
    let url = format!("{BASE_URL}/{}", object_path(seq));
    let Some(z) = http.get_bytes(&url, true)? else { return Ok(None) };
    let batch = parse_batch(&decompress(&z)?)?;
    Ok(batch.ledger_close_metas.into_iter().find(|m| ledger_seq(m) == seq))
}

pub fn ledger_seq(m: &LedgerCloseMeta) -> u32 {
    match m {
        LedgerCloseMeta::V0(v) => v.ledger_header.header.ledger_seq,
        LedgerCloseMeta::V1(v) => v.ledger_header.header.ledger_seq,
        LedgerCloseMeta::V2(v) => v.ledger_header.header.ledger_seq,
    }
}

fn close_time(m: &LedgerCloseMeta) -> u64 {
    match m {
        LedgerCloseMeta::V0(v) => v.ledger_header.header.scp_value.close_time.0,
        LedgerCloseMeta::V1(v) => v.ledger_header.header.scp_value.close_time.0,
        LedgerCloseMeta::V2(v) => v.ledger_header.header.scp_value.close_time.0,
    }
}

/// One applied transaction: hash, success, contract events (operation level), entry changes in order.
struct AppliedTx<'a> {
    hash: String,
    success: bool,
    events: Vec<&'a ContractEvent>,
    changes: Vec<&'a LedgerEntryChange>,
}

fn success(r: &TransactionResultPair) -> bool {
    matches!(r.result.result, TransactionResultResult::TxSuccess(_) | TransactionResultResult::TxFeeBumpInnerSuccess(_))
}

fn push_changes<'a>(out: &mut Vec<&'a LedgerEntryChange>, c: &'a LedgerEntryChanges) {
    out.extend(c.iter());
}

fn applied(meta: &TransactionMeta) -> (Vec<&ContractEvent>, Vec<&LedgerEntryChange>) {
    let mut ev = vec![];
    let mut ch = vec![];
    match meta {
        TransactionMeta::V4(m) => {
            push_changes(&mut ch, &m.tx_changes_before);
            for op in m.operations.iter() {
                push_changes(&mut ch, &op.changes);
                ev.extend(op.events.iter());
            }
            push_changes(&mut ch, &m.tx_changes_after);
        }
        TransactionMeta::V3(m) => {
            push_changes(&mut ch, &m.tx_changes_before);
            for op in m.operations.iter() {
                push_changes(&mut ch, &op.changes);
            }
            push_changes(&mut ch, &m.tx_changes_after);
            if let Some(s) = &m.soroban_meta {
                ev.extend(s.events.iter());
            }
        }
        TransactionMeta::V2(m) => {
            push_changes(&mut ch, &m.tx_changes_before);
            for op in m.operations.iter() {
                push_changes(&mut ch, &op.changes);
            }
            push_changes(&mut ch, &m.tx_changes_after);
        }
        TransactionMeta::V1(m) => {
            push_changes(&mut ch, &m.tx_changes);
            for op in m.operations.iter() {
                push_changes(&mut ch, &op.changes);
            }
        }
        TransactionMeta::V0(ops) => {
            for op in ops.iter() {
                push_changes(&mut ch, &op.changes);
            }
        }
    }
    (ev, ch)
}

fn txs(m: &LedgerCloseMeta) -> Vec<AppliedTx<'_>> {
    let mut out = vec![];
    match m {
        LedgerCloseMeta::V0(v) => {
            for t in v.tx_processing.iter() {
                let (events, changes) = applied(&t.tx_apply_processing);
                out.push(AppliedTx { hash: hex::encode(t.result.transaction_hash.0), success: success(&t.result), events, changes });
            }
        }
        LedgerCloseMeta::V1(v) => {
            for t in v.tx_processing.iter() {
                let (events, changes) = applied(&t.tx_apply_processing);
                out.push(AppliedTx { hash: hex::encode(t.result.transaction_hash.0), success: success(&t.result), events, changes });
            }
        }
        LedgerCloseMeta::V2(v) => {
            for t in v.tx_processing.iter() {
                let (events, changes) = applied(&t.tx_apply_processing);
                out.push(AppliedTx { hash: hex::encode(t.result.transaction_hash.0), success: success(&t.result), events, changes });
            }
        }
    }
    out
}

/// Is this entry (or key) one of the token's balance-candidate entries?
/// Contract data of the token (except the instance entry), or a trustline of the SAC asset.
fn relevant_key(ctx: &TokenCtx, id: Option<&ContractId>, k: &LedgerKey) -> bool {
    match k {
        LedgerKey::ContractData(cd) => {
            matches!((&cd.contract, id), (ScAddress::Contract(c), Some(t)) if c == t) && cd.key != ScVal::LedgerKeyContractInstance
        }
        LedgerKey::Trustline(t) => {
            ctx.sac_asset.is_some() && crate::drift::trustline_asset_str(&t.asset).as_deref() == ctx.sac_asset.as_deref()
        }
        _ => false,
    }
}

fn key_of(c: &LedgerEntryChange) -> LedgerKey {
    match c {
        LedgerEntryChange::Created(e) | LedgerEntryChange::Updated(e) | LedgerEntryChange::State(e) | LedgerEntryChange::Restored(e) => {
            e.to_key()
        }
        LedgerEntryChange::Removed(k) => k.clone(),
    }
}

/// Collapse the change sequence of one transaction to (first pre, last post) per key, dropping no-ops.
pub fn collapse(changes: &[&LedgerEntryChange], keep: impl Fn(&LedgerKey) -> bool) -> Vec<ChangeObs> {
    struct Slot {
        order: usize,
        pre: Option<LedgerEntry>,
        post: Option<LedgerEntry>,
    }
    let mut slots: BTreeMap<String, Slot> = BTreeMap::new();
    for c in changes {
        let k = key_of(c);
        if !keep(&k) {
            continue;
        }
        let kb = b64(&k);
        let n = slots.len();
        match c {
            LedgerEntryChange::State(e) | LedgerEntryChange::Restored(e) => {
                slots.entry(kb).or_insert_with(|| Slot { order: n, pre: Some(e.clone()), post: Some(e.clone()) });
            }
            LedgerEntryChange::Created(e) | LedgerEntryChange::Updated(e) => {
                slots.entry(kb).or_insert_with(|| Slot { order: n, pre: None, post: None }).post = Some(e.clone());
            }
            LedgerEntryChange::Removed(_) => {
                slots.entry(kb).or_insert_with(|| Slot { order: n, pre: None, post: None }).post = None;
            }
        }
    }
    let same = |a: &Option<LedgerEntry>, b: &Option<LedgerEntry>| match (a, b) {
        (Some(x), Some(y)) => x.data == y.data,
        (None, None) => true,
        _ => false,
    };
    let mut v: Vec<(usize, ChangeObs)> = slots
        .into_iter()
        .filter(|(_, s)| !same(&s.pre, &s.post))
        .map(|(k, s)| (s.order, ChangeObs { key_xdr: k, pre_xdr: s.pre.as_ref().map(b64), post_xdr: s.post.as_ref().map(b64) }))
        .collect();
    v.sort_by_key(|(o, _)| *o);
    v.into_iter().map(|(_, c)| c).collect()
}

/// Per token: the successful transactions in this ledger that emitted an event from the token or changed one of its entries.
pub fn extract(m: &LedgerCloseMeta, tokens: &[TokenCtx]) -> BTreeMap<String, Vec<TxObs>> {
    let seq = ledger_seq(m);
    let ct = close_time(m);
    let mut out: BTreeMap<String, Vec<TxObs>> = BTreeMap::new();
    // Parse the contract ids once; compare raw ids in the hot loop (no strkey encoding per change).
    let ids: Vec<Option<ContractId>> = tokens.iter().map(|c| c.contract.parse().ok()).collect();
    for t in txs(m).into_iter().filter(|t| t.success) {
        for (ctx, id) in tokens.iter().zip(&ids) {
            let events: Vec<RawEvent> = t
                .events
                .iter()
                .filter(|e| e.contract_id.is_some() && e.contract_id.as_ref() == id.as_ref())
                .map(|e| {
                    let ContractEventBody::V0(b) = &e.body;
                    RawEvent {
                        ledger: seq,
                        tx_hash: t.hash.clone(),
                        topics_xdr: b.topics.iter().map(b64).collect(),
                        data_xdr: b64(&b.data),
                        in_successful_call: true,
                    }
                })
                .collect();
            let changes = collapse(&t.changes, |k| relevant_key(ctx, id.as_ref(), k));
            if events.is_empty() && changes.is_empty() {
                continue;
            }
            out.entry(ctx.contract.clone()).or_default().push(TxObs {
                ledger: seq,
                close_time: ct,
                tx_hash: t.hash.clone(),
                events,
                changes,
            });
        }
    }
    out
}

/// Data the trustline/contract-data recogniser accepts, for the tip lookup.
pub fn entry_data_b64(e: &LedgerEntryData) -> String {
    b64(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_path_matches_the_published_layout() {
        // Checked against a real object fetched on 2026-11-03 (HTTP 200, 120771 bytes).
        assert_eq!(object_path(65_290_000), "FC1BE7FF--65280000-65343999/FC1BC0EF--65290000.xdr.zst");
        assert_eq!(object_path(65_343_999), "FC1BE7FF--65280000-65343999/FC1AEE00--65343999.xdr.zst");
    }

    #[test]
    fn decompress_reads_a_zstd_frame() {
        // Frame produced by the reference `zstd` CLI for the text below (guards the ruzstd 0.9 bump, RUSTSEC-2026-0344).
        let frame = [
            0x28, 0xb5, 0x2f, 0xfd, 0x4, 0x58, 0x51, 0x1, 0x0, 0x74, 0x6f, 0x6b, 0x65, 0x6e, 0x2d, 0x69, 0x6e, 0x76, 0x61, 0x72, 0x69,
            0x61, 0x6e, 0x74, 0x73, 0x20, 0x64, 0x61, 0x74, 0x61, 0x6c, 0x61, 0x6b, 0x65, 0x20, 0x64, 0x65, 0x63, 0x6f, 0x6d, 0x70, 0x72,
            0x65, 0x73, 0x73, 0x20, 0x63, 0x68, 0x65, 0x63, 0x6b, 0x95, 0xac, 0xde, 0x6f,
        ];
        assert_eq!(decompress(&frame).unwrap(), b"token-invariants datalake decompress check");
        assert!(decompress(&[1, 2, 3]).is_err());
    }
}
