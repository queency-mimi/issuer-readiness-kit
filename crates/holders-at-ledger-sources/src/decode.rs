// SPDX-License-Identifier: Apache-2.0
//! Native decoding of lake objects (HAL-009): zstd -> `LedgerCloseMetaBatch`
//! -> ordered ledger-entry changes, with `stellar-xdr` =30.0.0 (it reads
//! LedgerCloseMeta V0/V1/V2 and TransactionMeta V0-V4; checked on recorded
//! protocol-23..29 pubnet ledgers and live protocol-30 testnet ledgers).
//!
//! Apply order inside one ledger (SPEC 5.8 and 14.1):
//! 1. fee processing of every transaction (core charges all fees first);
//! 2. LedgerCloseMeta V0/V1: per transaction in `tx_processing` order:
//!    `tx_changes_before`, operation changes, `tx_changes_after`.
//!    LedgerCloseMeta V2 (protocol 23+): first the classic phase (classic
//!    transactions as above, in order), then the Soroban phase: the
//!    `tx_changes_before` (sequence bumps) of every Soroban transaction, then each
//!    Soroban transaction's operation changes and `tx_changes_after`. Derived from
//!    pre-images on pubnet ledgers 65293159/60/62 (`key-changes`): a Soroban bump
//!    precedes another Soroban tx's operation but follows a classic tx's operation.
//!    Moving all bumps first gave 42 and 410 mismatches on two windows; this order gives 0;
//! 3. `post_tx_apply_fee_processing` of every transaction (V2 meta, P23+ refunds);
//! 4. upgrade changes;
//! 5. evictions (`evicted_keys`).
//!
//! The order is checked, not assumed: `hal_state` verifies that every `STATE`
//! pre-image equals the running state it reconstructs (`verify-chain`).

use crate::{ChangeKind, Entry, EntryChange};
use hal_core::amount::Amount;
use hal_core::error::{ErrorCode, HalError, Result};
use stellar_xdr::{
    AccountId, Asset, ContractDataDurability, ContractEvent, LedgerCloseMeta, LedgerCloseMetaBatch, LedgerEntry, LedgerEntryChange,
    LedgerEntryChanges, LedgerEntryData, LedgerKey, Limits, LiquidityPoolEntryBody, ReadXdr, TransactionMeta, TrustLineAsset, WriteXdr,
};

/// One decoded change. `entry` is the post-state (`None` for removal/eviction).
#[derive(Debug, Clone, PartialEq)]
pub struct RawChange {
    /// Position in apply order within the ledger.
    pub ordinal: u32,
    pub kind: RawKind,
    pub key: LedgerKey,
    /// Post-state for Created/Updated/Restored; pre-image for State; None otherwise.
    pub entry: Option<LedgerEntry>,
    /// Where in the meta the change came from (diagnostics; see module docs).
    pub phase: Phase,
    /// Index into `tx_processing` for transaction phases.
    pub tx: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Fee,
    TxBefore,
    Operation,
    TxAfter,
    Refund,
    Upgrade,
    Eviction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawKind {
    Created,
    Updated,
    Removed,
    /// Pre-image of the entry, emitted before an Updated/Removed.
    State,
    /// Restored from the hot archive (protocol 23+).
    Restored,
    /// Listed in `evicted_keys` (persistent: moved to the hot archive; temporary/TTL: deleted).
    Evicted,
}

/// Header facts the index and the fork export need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerInfo {
    pub sequence: u32,
    pub close_time: u64,
    pub protocol_version: u32,
    pub base_reserve: u32,
    pub hash: [u8; 32],
    pub previous_hash: [u8; 32],
    pub tx_count: u32,
}

#[derive(Debug, Clone)]
pub struct DecodedLedger {
    pub info: LedgerInfo,
    pub changes: Vec<RawChange>,
}

fn xdr_err(msg: impl Into<String>) -> HalError {
    HalError::new(ErrorCode::XdrDecode, msg)
}

/// zstd-decompress and XDR-decode one lake object.
pub fn decode_object(compressed: &[u8]) -> Result<LedgerCloseMetaBatch> {
    let raw = zstd::stream::decode_all(compressed).map_err(|e| xdr_err(format!("zstd: {e}")))?;
    LedgerCloseMetaBatch::from_xdr(&raw, Limits::none()).map_err(|e| xdr_err(format!("LedgerCloseMetaBatch: {e}")))
}

pub fn ledger_info(meta: &LedgerCloseMeta) -> LedgerInfo {
    let (h, tx_count) = match meta {
        LedgerCloseMeta::V0(m) => (&m.ledger_header, m.tx_processing.len()),
        LedgerCloseMeta::V1(m) => (&m.ledger_header, m.tx_processing.len()),
        LedgerCloseMeta::V2(m) => (&m.ledger_header, m.tx_processing.len()),
    };
    LedgerInfo {
        sequence: h.header.ledger_seq,
        close_time: h.header.scp_value.close_time.0,
        protocol_version: h.header.ledger_version,
        base_reserve: h.header.base_reserve,
        hash: h.hash.0,
        previous_hash: h.header.previous_ledger_hash.0,
        tx_count: tx_count as u32,
    }
}

struct Sink {
    out: Vec<RawChange>,
    phase: Phase,
    tx: Option<u32>,
}

impl Sink {
    fn push_changes(&mut self, changes: &LedgerEntryChanges) {
        for c in changes.iter() {
            let (kind, key, entry) = match c {
                LedgerEntryChange::Created(e) => (RawKind::Created, e.to_key(), Some(e.clone())),
                LedgerEntryChange::Updated(e) => (RawKind::Updated, e.to_key(), Some(e.clone())),
                LedgerEntryChange::Removed(k) => (RawKind::Removed, k.clone(), None),
                LedgerEntryChange::State(e) => (RawKind::State, e.to_key(), Some(e.clone())),
                LedgerEntryChange::Restored(e) => (RawKind::Restored, e.to_key(), Some(e.clone())),
            };
            let ordinal = self.out.len() as u32;
            self.out.push(RawChange { ordinal, kind, key, entry, phase: self.phase, tx: self.tx });
        }
    }

    fn at(&mut self, phase: Phase, tx: Option<usize>) -> &mut Self {
        self.phase = phase;
        self.tx = tx.map(|t| t as u32);
        self
    }

    /// `tx_changes_before` only (protocol 23+ applies every transaction's
    /// sequence-number bump before any operation; see module docs).
    fn push_before(&mut self, m: &TransactionMeta) {
        self.phase = Phase::TxBefore;
        match m {
            TransactionMeta::V0(_) => {}
            TransactionMeta::V1(v) => self.push_changes(&v.tx_changes),
            TransactionMeta::V2(v) => self.push_changes(&v.tx_changes_before),
            TransactionMeta::V3(v) => self.push_changes(&v.tx_changes_before),
            TransactionMeta::V4(v) => self.push_changes(&v.tx_changes_before),
        }
    }

    /// Operation changes and `tx_changes_after`.
    fn push_ops_after(&mut self, m: &TransactionMeta) {
        self.phase = Phase::Operation;
        match m {
            TransactionMeta::V0(ops) => ops.iter().for_each(|o| self.push_changes(&o.changes)),
            TransactionMeta::V1(v) => v.operations.iter().for_each(|o| self.push_changes(&o.changes)),
            TransactionMeta::V2(v) => {
                v.operations.iter().for_each(|o| self.push_changes(&o.changes));
                self.phase = Phase::TxAfter;
                self.push_changes(&v.tx_changes_after);
            }
            TransactionMeta::V3(v) => {
                v.operations.iter().for_each(|o| self.push_changes(&o.changes));
                self.phase = Phase::TxAfter;
                self.push_changes(&v.tx_changes_after);
            }
            TransactionMeta::V4(v) => {
                v.operations.iter().for_each(|o| self.push_changes(&o.changes));
                self.phase = Phase::TxAfter;
                self.push_changes(&v.tx_changes_after);
            }
        }
    }

    fn push_apply(&mut self, m: &TransactionMeta) {
        match m {
            TransactionMeta::V0(ops) => {
                self.phase = Phase::Operation;
                ops.iter().for_each(|o| self.push_changes(&o.changes))
            }
            TransactionMeta::V1(v) => {
                self.phase = Phase::TxBefore;
                self.push_changes(&v.tx_changes);
                self.phase = Phase::Operation;
                v.operations.iter().for_each(|o| self.push_changes(&o.changes));
            }
            TransactionMeta::V2(v) => {
                self.phase = Phase::TxBefore;
                self.push_changes(&v.tx_changes_before);
                self.phase = Phase::Operation;
                v.operations.iter().for_each(|o| self.push_changes(&o.changes));
                self.phase = Phase::TxAfter;
                self.push_changes(&v.tx_changes_after);
            }
            TransactionMeta::V3(v) => {
                self.phase = Phase::TxBefore;
                self.push_changes(&v.tx_changes_before);
                self.phase = Phase::Operation;
                v.operations.iter().for_each(|o| self.push_changes(&o.changes));
                self.phase = Phase::TxAfter;
                self.push_changes(&v.tx_changes_after);
            }
            TransactionMeta::V4(v) => {
                self.phase = Phase::TxBefore;
                self.push_changes(&v.tx_changes_before);
                self.phase = Phase::Operation;
                v.operations.iter().for_each(|o| self.push_changes(&o.changes));
                self.phase = Phase::TxAfter;
                self.push_changes(&v.tx_changes_after);
            }
        }
    }

    fn push_evicted(&mut self, keys: &[LedgerKey]) {
        for k in keys {
            let ordinal = self.out.len() as u32;
            self.out.push(RawChange { ordinal, kind: RawKind::Evicted, key: k.clone(), entry: None, phase: Phase::Eviction, tx: None });
        }
    }
}

/// A transaction with Soroban meta (protocol 20+ InvokeHostFunction / TTL / restore ops).
fn is_soroban(m: &TransactionMeta) -> bool {
    match m {
        TransactionMeta::V3(v) => v.soroban_meta.is_some(),
        TransactionMeta::V4(v) => v.soroban_meta.is_some(),
        _ => false,
    }
}

/// All entry changes of one ledger in apply order (module docs).
pub fn ledger_changes(meta: &LedgerCloseMeta) -> DecodedLedger {
    let mut s = Sink { out: Vec::new(), phase: Phase::Fee, tx: None };
    match meta {
        LedgerCloseMeta::V0(m) => {
            m.tx_processing.iter().enumerate().for_each(|(i, t)| s.at(Phase::Fee, Some(i)).push_changes(&t.fee_processing));
            m.tx_processing.iter().enumerate().for_each(|(i, t)| s.at(Phase::TxBefore, Some(i)).push_apply(&t.tx_apply_processing));
            m.upgrades_processing.iter().for_each(|u| s.at(Phase::Upgrade, None).push_changes(&u.changes));
        }
        LedgerCloseMeta::V1(m) => {
            m.tx_processing.iter().enumerate().for_each(|(i, t)| s.at(Phase::Fee, Some(i)).push_changes(&t.fee_processing));
            m.tx_processing.iter().enumerate().for_each(|(i, t)| s.at(Phase::TxBefore, Some(i)).push_apply(&t.tx_apply_processing));
            m.upgrades_processing.iter().for_each(|u| s.at(Phase::Upgrade, None).push_changes(&u.changes));
            s.push_evicted(&m.evicted_keys);
        }
        LedgerCloseMeta::V2(m) => {
            m.tx_processing.iter().enumerate().for_each(|(i, t)| s.at(Phase::Fee, Some(i)).push_changes(&t.fee_processing));
            // Classic phase first (each tx: before, ops, after); then the Soroban
            // phase: every Soroban tx's sequence bump, then their operations.
            let txs = &m.tx_processing;
            txs.iter()
                .enumerate()
                .filter(|(_, t)| !is_soroban(&t.tx_apply_processing))
                .for_each(|(i, t)| s.at(Phase::TxBefore, Some(i)).push_apply(&t.tx_apply_processing));
            txs.iter()
                .enumerate()
                .filter(|(_, t)| is_soroban(&t.tx_apply_processing))
                .for_each(|(i, t)| s.at(Phase::TxBefore, Some(i)).push_before(&t.tx_apply_processing));
            txs.iter()
                .enumerate()
                .filter(|(_, t)| is_soroban(&t.tx_apply_processing))
                .for_each(|(i, t)| s.at(Phase::Operation, Some(i)).push_ops_after(&t.tx_apply_processing));
            m.tx_processing
                .iter()
                .enumerate()
                .for_each(|(i, t)| s.at(Phase::Refund, Some(i)).push_changes(&t.post_tx_apply_fee_processing));
            m.upgrades_processing.iter().for_each(|u| s.at(Phase::Upgrade, None).push_changes(&u.changes));
            s.push_evicted(&m.evicted_keys);
        }
    }
    DecodedLedger { info: ledger_info(meta), changes: s.out }
}

/// Contract events of successful operations, in apply order (CAP-67 events for
/// classic operations exist from protocol 23 in TransactionMeta V4).
pub fn contract_events(meta: &LedgerCloseMeta) -> Vec<ContractEvent> {
    let mut out = Vec::new();
    let mut take = |m: &TransactionMeta| match m {
        TransactionMeta::V3(v) => {
            if let Some(sm) = &v.soroban_meta {
                out.extend(sm.events.iter().cloned());
            }
        }
        TransactionMeta::V4(v) => {
            for op in v.operations.iter() {
                out.extend(op.events.iter().cloned());
            }
        }
        _ => {}
    };
    match meta {
        LedgerCloseMeta::V0(m) => m.tx_processing.iter().for_each(|t| take(&t.tx_apply_processing)),
        LedgerCloseMeta::V1(m) => m.tx_processing.iter().for_each(|t| take(&t.tx_apply_processing)),
        LedgerCloseMeta::V2(m) => m.tx_processing.iter().for_each(|t| take(&t.tx_apply_processing)),
    }
    out
}

/// Decode a lake object into per-ledger change lists.
pub fn decode_ledgers(compressed: &[u8]) -> Result<Vec<DecodedLedger>> {
    Ok(decode_object(compressed)?.ledger_close_metas.iter().map(ledger_changes).collect())
}

pub fn key_xdr(k: &LedgerKey) -> Vec<u8> {
    k.to_xdr(Limits::none()).expect("LedgerKey always encodes")
}

pub fn entry_xdr(e: &LedgerEntry) -> Vec<u8> {
    e.to_xdr(Limits::none()).expect("LedgerEntry always encodes")
}

/// Canonical HAL asset string (`native`, `CODE:ISSUER`) of an XDR asset.
pub fn asset_canonical(a: &Asset) -> String {
    match a {
        Asset::Native => "native".to_string(),
        Asset::CreditAlphanum4(x) => format!("{}:{}", code_str(&x.asset_code.0), account_str(&x.issuer)),
        Asset::CreditAlphanum12(x) => format!("{}:{}", code_str(&x.asset_code.0), account_str(&x.issuer)),
    }
}

fn trustline_asset_canonical(a: &TrustLineAsset) -> String {
    match a {
        TrustLineAsset::Native => "native".to_string(),
        TrustLineAsset::CreditAlphanum4(x) => format!("{}:{}", code_str(&x.asset_code.0), account_str(&x.issuer)),
        TrustLineAsset::CreditAlphanum12(x) => format!("{}:{}", code_str(&x.asset_code.0), account_str(&x.issuer)),
        TrustLineAsset::PoolShare(p) => format!("pool:{p}"),
    }
}

pub fn code_str(b: &[u8]) -> String {
    b.iter().take_while(|c| **c != 0).map(|c| *c as char).collect()
}

pub fn account_str(a: &AccountId) -> String {
    a.to_string()
}

fn amount(v: i64) -> Result<Amount> {
    u128::try_from(v).map(Amount).map_err(|_| HalError::new(ErrorCode::NegativeBalance, format!("negative amount {v}")))
}

fn b64<T: WriteXdr>(v: &T) -> String {
    v.to_xdr_base64(Limits::none()).expect("encodes")
}

/// Map an XDR entry to the holder-resolution `Entry` (classic + raw contract data).
/// Other entry types (offers, data, code, TTL, config) return `None`.
pub fn holder_entry(e: &LedgerEntry) -> Result<Option<Entry>> {
    Ok(Some(match &e.data {
        LedgerEntryData::Account(a) => Entry::Account { account_id: account_str(&a.account_id), balance: amount(a.balance)? },
        LedgerEntryData::Trustline(t) => Entry::Trustline {
            account_id: account_str(&t.account_id),
            asset: trustline_asset_canonical(&t.asset),
            balance: amount(t.balance)?,
            flags: t.flags,
        },
        LedgerEntryData::ClaimableBalance(c) => Entry::ClaimableBalance {
            balance_id: c.balance_id.to_string(),
            asset: asset_canonical(&c.asset),
            amount: amount(c.amount)?,
            claimants: c
                .claimants
                .iter()
                .map(|cl| match cl {
                    stellar_xdr::Claimant::ClaimantTypeV0(v) => (account_str(&v.destination), b64(&v.predicate)),
                })
                .collect(),
        },
        LedgerEntryData::LiquidityPool(p) => {
            let LiquidityPoolEntryBody::LiquidityPoolConstantProduct(cp) = &p.body;
            Entry::LiquidityPool {
                pool_id: p.liquidity_pool_id.to_string(),
                asset_a: asset_canonical(&cp.params.asset_a),
                asset_b: asset_canonical(&cp.params.asset_b),
                reserve_a: amount(cp.reserve_a)?,
                reserve_b: amount(cp.reserve_b)?,
                total_shares: amount(cp.total_pool_shares)?,
            }
        }
        LedgerEntryData::ContractData(d) => Entry::ContractData {
            contract_id: d.contract.to_string(),
            key_xdr: b64(&d.key),
            val_xdr: b64(&d.val),
            persistent: d.durability == ContractDataDurability::Persistent,
        },
        _ => return Ok(None),
    }))
}

/// Zero-valued holder entry for a removed key (so resolvers can drop the holder).
pub fn removed_entry(k: &LedgerKey) -> Option<Entry> {
    Some(match k {
        LedgerKey::Account(a) => Entry::Account { account_id: account_str(&a.account_id), balance: Amount::ZERO },
        LedgerKey::Trustline(t) => Entry::Trustline {
            account_id: account_str(&t.account_id),
            asset: trustline_asset_canonical(&t.asset),
            balance: Amount::ZERO,
            flags: 0,
        },
        LedgerKey::ClaimableBalance(c) => {
            Entry::ClaimableBalance { balance_id: c.balance_id.to_string(), asset: String::new(), amount: Amount::ZERO, claimants: vec![] }
        }
        LedgerKey::LiquidityPool(p) => Entry::LiquidityPool {
            pool_id: p.liquidity_pool_id.to_string(),
            asset_a: String::new(),
            asset_b: String::new(),
            reserve_a: Amount::ZERO,
            reserve_b: Amount::ZERO,
            total_shares: Amount::ZERO,
        },
        LedgerKey::ContractData(d) => Entry::ContractData {
            contract_id: d.contract.to_string(),
            key_xdr: b64(&d.key),
            val_xdr: String::new(),
            persistent: d.durability == ContractDataDurability::Persistent,
        },
        _ => return None,
    })
}

/// Contract id of the Stellar Asset Contract of `asset` on the network with
/// `passphrase`: sha256(XDR(HashIdPreimage::ContractId{network_id, FromAsset})).
pub fn sac_contract_id(asset: &Asset, passphrase: &str) -> String {
    use sha2::{Digest, Sha256};
    let network_id = stellar_xdr::Hash(Sha256::digest(passphrase.as_bytes()).into());
    let pre = stellar_xdr::HashIdPreimage::ContractId(stellar_xdr::HashIdPreimageContractId {
        network_id,
        contract_id_preimage: stellar_xdr::ContractIdPreimage::Asset(asset.clone()),
    });
    let h: [u8; 32] = Sha256::digest(pre.to_xdr(Limits::none()).expect("encodes")).into();
    stellar_xdr::ContractId(stellar_xdr::Hash(h)).to_string()
}

/// Parse a canonical `native` / `CODE:ISSUER` string into an XDR asset.
pub fn asset_from_canonical(s: &str) -> Result<Asset> {
    use std::str::FromStr;
    if s == "native" {
        return Ok(Asset::Native);
    }
    let (code, issuer) = s.split_once(':').ok_or_else(|| HalError::new(ErrorCode::InvalidAsset, format!("not CODE:ISSUER: {s}")))?;
    let issuer = AccountId::from_str(issuer).map_err(|e| HalError::new(ErrorCode::InvalidAsset, format!("{issuer}: {e}")))?;
    match code.len() {
        1..=4 => {
            let mut b = [0u8; 4];
            b[..code.len()].copy_from_slice(code.as_bytes());
            Ok(Asset::CreditAlphanum4(stellar_xdr::AlphaNum4 { asset_code: stellar_xdr::AssetCode4(b), issuer }))
        }
        5..=12 => {
            let mut b = [0u8; 12];
            b[..code.len()].copy_from_slice(code.as_bytes());
            Ok(Asset::CreditAlphanum12(stellar_xdr::AlphaNum12 { asset_code: stellar_xdr::AssetCode12(b), issuer }))
        }
        _ => Err(HalError::new(ErrorCode::InvalidAsset, format!("bad asset code {code}"))),
    }
}

/// `RawChange`s -> SPEC `EntryChange`s for holder resolution (State pre-images kept
/// as `ChangeKind::State`; removals and evictions become `ChangeKind::Removed`
/// with a zero-valued entry from `removed_entry`).
pub fn holder_changes(ledger: &DecodedLedger) -> Result<Vec<EntryChange>> {
    let mut out = Vec::new();
    for c in &ledger.changes {
        let kind = match c.kind {
            RawKind::Created => ChangeKind::Created,
            RawKind::Updated | RawKind::Restored => ChangeKind::Updated,
            RawKind::State => ChangeKind::State,
            RawKind::Removed | RawKind::Evicted => {
                if let Some(e) = removed_entry(&c.key) {
                    out.push(EntryChange {
                        ledger_sequence: ledger.info.sequence,
                        ordinal: c.ordinal,
                        kind: ChangeKind::Removed,
                        entry: e,
                    });
                }
                continue;
            }
        };
        if let Some(e) = c.entry.as_ref().map(holder_entry).transpose()?.flatten() {
            out.push(EntryChange { ledger_sequence: ledger.info.sequence, ordinal: c.ordinal, kind, entry: e });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrupt_input_is_e_xdr_decode() {
        assert_eq!(decode_object(b"not zstd").unwrap_err().code, ErrorCode::XdrDecode);
        let z = zstd::stream::encode_all(&b"\x00\x00\x00\x01garbage"[..], 1).unwrap();
        assert_eq!(decode_object(&z).unwrap_err().code, ErrorCode::XdrDecode);
    }

    #[test]
    fn sac_ids_match_stellar_cli() {
        // `stellar contract id asset --asset <a> --network-passphrase "Public Global Stellar Network ; September 2015"`
        // (CLI 25.2.0, offline) printed these on 2026-11-03; see scripts/check-sac-id.sh.
        let p = hal_core::PUBNET_PASSPHRASE;
        assert_eq!(sac_contract_id(&Asset::Native, p), "CAS3J7GYLGXMF6TDJBBYYSE3HQ6BBSMLNUQ34T6TZMYMW2EVH34XOWMA");
        let usdc = asset_from_canonical("USDC:GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN").unwrap();
        assert_eq!(sac_contract_id(&usdc, p), "CCW67TSZV3SSS2HXMBQ5JFGCKJNXKZM7UQUWUZPUTHXSTZLEO7SJMI75");
        let eurc = asset_from_canonical("EURC:GDHU6WRG4IEQXM5NZ4BMPKOXHW76MZM4Y2IEMFDVXBSDP6SJY4ITNPP2").unwrap();
        assert_eq!(sac_contract_id(&eurc, p), "CDTKPWPLOURQA2SGTKTUQOWRCBZEORB4BWBOMJ3D3ZTQQSGE5F6JBQLV");
        assert_eq!(asset_canonical(&usdc), "USDC:GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN");
    }

    #[test]
    fn asset_code_trims_nul_padding() {
        assert_eq!(code_str(b"USDC"), "USDC");
        assert_eq!(code_str(b"AB\0\0"), "AB");
    }
}
