// SPDX-License-Identifier: Apache-2.0
//! Record-date snapshot of a custom (OpenZeppelin layout) token over synthetic testnet ledgers: no network.

use hal_core::asset::AssetId;
use hal_core::error::ErrorCode;
use hal_core::lake::{PUBNET, TESTNET};
use hal_core::snapshot::{CheckStatus, HolderType, HoldersSnapshot, ReconStatus};
use hal_sources::decode::{DecodedLedger, LedgerInfo, Phase, RawChange, RawKind};
use hal_state::holders::{snapshot, SnapshotRequest};
use hal_state::StateIndex;
use sha2::{Digest, Sha256};
use stellar_xdr::*;

const G: &str = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
const HOLDER_C: &str = "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAABSC4";
const FIRST: u32 = 100;

fn token_id() -> String {
    ContractId(Hash([9; 32])).to_string()
}

fn sym(s: &str) -> ScVal {
    ScVal::Symbol(ScSymbol(s.try_into().unwrap()))
}
fn int(n: u64) -> ScVal {
    ScVal::I128(Int128Parts { hi: 0, lo: n })
}
fn vec_of(items: Vec<ScVal>) -> ScVal {
    ScVal::Vec(Some(ScVec(items.try_into().unwrap())))
}

/// A contract-data entry and its TTL, as the changes that create or update them.
fn data(key: ScVal, val: ScVal, kind: RawKind) -> Vec<RawChange> {
    let contract = ScAddress::Contract(ContractId(Hash([9; 32])));
    let k = LedgerKey::ContractData(LedgerKeyContractData {
        contract: contract.clone(),
        key: key.clone(),
        durability: ContractDataDurability::Persistent,
    });
    let entry = |d| LedgerEntry { last_modified_ledger_seq: FIRST, data: d, ext: LedgerEntryExt::V0 };
    let key_hash = Hash(Sha256::digest(k.to_xdr(Limits::none()).unwrap()).into());
    let change = |key: LedgerKey, e: LedgerEntry| RawChange { ordinal: 0, kind, key, entry: Some(e), phase: Phase::Operation, tx: Some(0) };
    let contract_data = LedgerEntryData::ContractData(ContractDataEntry {
        ext: ExtensionPoint::V0,
        contract,
        key,
        durability: ContractDataDurability::Persistent,
        val,
    });
    let ttl = LedgerEntryData::Ttl(TtlEntry { key_hash: key_hash.clone(), live_until_ledger_seq: 100_000 });
    vec![change(k, entry(contract_data)), change(LedgerKey::Ttl(LedgerKeyTtl { key_hash }), entry(ttl))]
}

fn instance(total_supply: u64, kind: RawKind) -> Vec<RawChange> {
    let meta = ScVal::Map(Some(ScMap(vec![ScMapEntry { key: sym("decimals"), val: ScVal::U32(0) }].try_into().unwrap())));
    let storage = vec![
        ScMapEntry { key: vec_of(vec![sym("Meta")]), val: meta },
        ScMapEntry { key: vec_of(vec![sym("TotalSupply")]), val: int(total_supply) },
    ];
    let inst =
        ScContractInstance { executable: ContractExecutable::Wasm(Hash([1; 32])), storage: Some(ScMap(storage.try_into().unwrap())) };
    data(ScVal::LedgerKeyContractInstance, ScVal::ContractInstance(inst), kind)
}

fn balance(holder: &str, n: u64) -> Vec<RawChange> {
    data(vec_of(vec![sym("Balance"), ScVal::Address(holder.parse().unwrap())]), int(n), RawKind::Created)
}

fn ledger(seq: u32, changes: Vec<Vec<RawChange>>) -> DecodedLedger {
    let mut changes: Vec<RawChange> = changes.into_iter().flatten().collect();
    for (i, c) in changes.iter_mut().enumerate() {
        c.ordinal = i as u32;
    }
    let info = LedgerInfo {
        sequence: seq,
        close_time: 1_800_000_000 + u64::from(seq),
        protocol_version: 30,
        base_reserve: 5_000_000,
        hash: [seq as u8; 32],
        previous_hash: [(seq - 1) as u8; 32],
        tx_count: 1,
    };
    DecodedLedger { info, changes }
}

fn take(ledgers: &[DecodedLedger], at: u32) -> hal_core::error::Result<HoldersSnapshot> {
    let index = StateIndex::open_in_memory().unwrap();
    index.set_network(TESTNET).unwrap();
    index.append(ledgers).unwrap();
    assert!(index.set_network(PUBNET).is_err(), "an index never mixes networks");
    let req = SnapshotRequest { asset: AssetId::parse(&token_id()).unwrap(), at, baseline: None, lake: None, asserted_new: false };
    snapshot(&index, &req)
}

fn check(s: &HoldersSnapshot, id: &str) -> CheckStatus {
    s.reconciliation.checks.iter().find(|c| c.id == id).unwrap().status
}

#[test]
fn a_token_born_in_the_window_reconciles_to_its_own_total_supply() {
    let s = take(&[ledger(FIRST, vec![instance(12, RawKind::Created), balance(G, 5), balance(HOLDER_C, 7)])], FIRST).unwrap();
    assert_eq!(s.reconciliation.status, ReconStatus::Exact);
    assert_eq!(s.reconciliation.reference_method.as_deref(), Some("contract_total_supply"));
    assert_eq!((check(&s, "RC-04"), check(&s, "RC-03")), (CheckStatus::Pass, CheckStatus::Skipped));
    assert_eq!((s.network.name.as_str(), s.asset.decimals), ("testnet", 0));
    assert_eq!(s.holders.iter().map(|h| h.holder_type).collect::<Vec<_>>().len(), 2);
    assert!(s.holders.iter().any(|h| h.holder_type == HolderType::Contract && h.address == HOLDER_C));
    s.verify_hashes().unwrap();
}

#[test]
fn a_supply_that_differs_from_the_balances_is_a_mismatch() {
    let s = take(&[ledger(FIRST, vec![instance(13, RawKind::Created), balance(G, 5), balance(HOLDER_C, 7)])], FIRST).unwrap();
    assert_eq!(s.reconciliation.status, ReconStatus::Mismatch);
    assert_eq!(s.reconciliation.delta.as_deref(), Some("-1"));
    assert_eq!(check(&s, "RC-04"), CheckStatus::Fail);
}

#[test]
fn a_token_older_than_the_window_is_never_exact() {
    // The instance is only updated inside the window, so balances may exist that the index never saw.
    let s = take(&[ledger(FIRST, vec![instance(12, RawKind::State), instance(12, RawKind::Updated), balance(G, 12)])], FIRST).unwrap();
    assert_eq!(s.reconciliation.status, ReconStatus::Unreconciled);
    assert!(!s.coverage.account.included);
}

#[test]
fn a_contract_without_the_token_layout_is_refused() {
    let plain = data(
        ScVal::LedgerKeyContractInstance,
        ScVal::ContractInstance(ScContractInstance { executable: ContractExecutable::Wasm(Hash([1; 32])), storage: None }),
        RawKind::Created,
    );
    let err = take(&[ledger(FIRST, vec![plain])], FIRST).unwrap_err();
    assert_eq!(err.code, ErrorCode::UnsupportedAssetClass);
}
