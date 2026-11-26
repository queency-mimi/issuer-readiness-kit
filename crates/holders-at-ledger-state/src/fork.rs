// SPDX-License-Identifier: Apache-2.0
//! Fork export (HAL-044): the state at ledger N of chosen contracts and
//! accounts, written in the `soroban-ledger-snapshot` JSON format (the
//! `ledger_entries: [{entry, live_until}]` "V2" form of soroban-ledger-snapshot
//! 29.0.1, which `stellar snapshot create` and `Env::from_ledger_snapshot_file`
//! use), so a soroban-sdk test can load real pubnet state, including classic
//! accounts and trustlines.
//!
//! What is included for each requested item:
//! * contract `C...`: its instance entry; its Wasm code entry when the executable
//!   is Wasm; every contract-data key of that contract the index saw change;
//!   TTLs of all of these;
//! * account `G...`: the account entry and every trustline of that account the
//!   index saw change, plus trustlines named with `--trustline G...:CODE:ISSUER`;
//! * any extra base64 `LedgerKey`s.
//!
//! Contract-data keys that never changed in the window are invisible to the
//! index (it is a change log, not a full state copy); pass them as extra keys.
//! Every key's source (`index` or `upstream`) goes to the provenance sidecar.

use crate::index::StateIndex;
use crate::query::{self, At};
use crate::rpc_client::RpcClient;
use hal_core::error::{ErrorCode, HalError, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::str::FromStr;
use stellar_xdr::{
    AccountId, AlphaNum12, AlphaNum4, AssetCode12, AssetCode4, ConfigSettingEntry, ConfigSettingId, ContractDataDurability,
    ContractExecutable, ContractId, Hash, LedgerEntryData, LedgerKey, LedgerKeyAccount, LedgerKeyConfigSetting, LedgerKeyContractCode,
    LedgerKeyContractData, LedgerKeyTrustLine, Limits, ScAddress, ScVal, TrustLineAsset, WriteXdr,
};

#[derive(Debug, Clone, Default)]
pub struct ForkRequest {
    pub at: u32,
    pub contracts: Vec<String>,
    pub accounts: Vec<String>,
    /// `G...:CODE:ISSUER` or `G...:native` is rejected (native has no trustline).
    pub trustlines: Vec<String>,
    pub extra_keys: Vec<String>,
    /// Network passphrase (network id = sha256 of it).
    pub passphrase: String,
    /// `(min_persistent_ttl, min_temporary_ttl, max_entry_ttl)` to use instead of
    /// reading the `StateArchival` config entry at N (offline use; recorded in provenance).
    pub archival_override: Option<(u32, u32, u32)>,
}

pub struct ForkOutput {
    pub snapshot: Value,
    pub provenance: Value,
    /// SAC balances a test should read from the snapshot: `{ledger, balances: [{token, holder, balance}]}`.
    /// C holders come from SAC `Balance` contract data, G holders from classic trustlines.
    pub expect: Value,
}

/// Token balances implied by the exported entries for the requested SAC contracts.
fn sac_expectations(at: u32, contracts: &[String], exported: &[stellar_xdr::LedgerEntry], per_token: usize) -> Value {
    let mut out = Vec::new();
    for c in contracts {
        let mut n = 0;
        for e in exported {
            if n >= per_token {
                break;
            }
            match &e.data {
                LedgerEntryData::ContractData(d) if d.contract.to_string() == *c => {
                    let (kb, vb) = (d.key.to_xdr_base64(Limits::none()).unwrap(), d.val.to_xdr_base64(Limits::none()).unwrap());
                    if let Ok(Some((holder, Some(amount)))) = hal_assets::sac_balance(&kb, &vb) {
                        out.push(json!({"token": c, "holder": holder, "balance": amount.to_string(), "via": "contract_data"}));
                        n += 1;
                    }
                }
                LedgerEntryData::Trustline(t) => {
                    let asset = match &t.asset {
                        TrustLineAsset::CreditAlphanum4(a) => stellar_xdr::Asset::CreditAlphanum4(a.clone()),
                        TrustLineAsset::CreditAlphanum12(a) => stellar_xdr::Asset::CreditAlphanum12(a.clone()),
                        _ => continue,
                    };
                    if hal_sources::decode::sac_contract_id(&asset, hal_core::PUBNET_PASSPHRASE) == *c {
                        out.push(
                            json!({"token": c, "holder": t.account_id.to_string(), "balance": t.balance.to_string(), "via": "trustline"}),
                        );
                        n += 1;
                    }
                }
                _ => {}
            }
        }
    }
    json!({"ledger": at, "balances": out})
}

fn arg(msg: impl Into<String>) -> HalError {
    HalError::new(ErrorCode::InvalidArgument, msg)
}

fn contract_hash(c: &str) -> Result<Hash> {
    ContractId::from_str(c).map(|id| id.0).map_err(|e| arg(format!("bad contract id {c}: {e}")))
}

pub fn instance_key(c: &str) -> Result<LedgerKey> {
    Ok(LedgerKey::ContractData(LedgerKeyContractData {
        contract: ScAddress::Contract(ContractId(contract_hash(c)?)),
        key: ScVal::LedgerKeyContractInstance,
        durability: ContractDataDurability::Persistent,
    }))
}

pub fn account_key(g: &str) -> Result<LedgerKey> {
    let account_id = AccountId::from_str(g).map_err(|e| arg(format!("bad account {g}: {e}")))?;
    Ok(LedgerKey::Account(LedgerKeyAccount { account_id }))
}

/// `asset` is `CODE:ISSUER`.
pub fn trustline_key(g: &str, asset: &str) -> Result<LedgerKey> {
    let account_id = AccountId::from_str(g).map_err(|e| arg(format!("bad account {g}: {e}")))?;
    let (code, issuer) = asset.split_once(':').ok_or_else(|| arg(format!("trustline asset must be CODE:ISSUER, got {asset}")))?;
    let issuer = AccountId::from_str(issuer).map_err(|e| arg(format!("bad issuer {issuer}: {e}")))?;
    let tl = if code.len() <= 4 {
        let mut b = [0u8; 4];
        b[..code.len()].copy_from_slice(code.as_bytes());
        TrustLineAsset::CreditAlphanum4(AlphaNum4 { asset_code: AssetCode4(b), issuer })
    } else if code.len() <= 12 {
        let mut b = [0u8; 12];
        b[..code.len()].copy_from_slice(code.as_bytes());
        TrustLineAsset::CreditAlphanum12(AlphaNum12 { asset_code: AssetCode12(b), issuer })
    } else {
        return Err(arg(format!("asset code too long: {code}")));
    };
    Ok(LedgerKey::Trustline(LedgerKeyTrustLine { account_id, asset: tl }))
}

/// XDR prefix shared by every contract-data key of contract `c`.
fn contract_data_prefix(c: &str) -> Result<Vec<u8>> {
    let mut p = 6u32.to_be_bytes().to_vec(); // LedgerEntryType::ContractData
    p.extend(ScAddress::Contract(ContractId(contract_hash(c)?)).to_xdr(Limits::none()).expect("encodes"));
    Ok(p)
}

fn trustline_prefix(g: &str) -> Result<Vec<u8>> {
    let account_id = AccountId::from_str(g).map_err(|e| arg(format!("bad account {g}: {e}")))?;
    let mut p = 1u32.to_be_bytes().to_vec(); // LedgerEntryType::Trustline
    p.extend(account_id.to_xdr(Limits::none()).expect("encodes"));
    Ok(p)
}

/// State-archival settings at N: (min_persistent, min_temporary, max_entry_ttl).
fn archival_settings(index: &StateIndex, at: u32, upstream: Option<&RpcClient>) -> Result<(u32, u32, u32, &'static str)> {
    let k = LedgerKey::ConfigSetting(LedgerKeyConfigSetting { config_setting_id: ConfigSettingId::StateArchival });
    match query::resolve(index, &[k], at, upstream)?.pop() {
        Some(At::Entry { entry, source, .. }) => match entry.data {
            LedgerEntryData::ConfigSetting(ConfigSettingEntry::StateArchival(s)) => {
                Ok((s.min_persistent_ttl, s.min_temporary_ttl, s.max_entry_ttl, source))
            }
            _ => Err(HalError::new(ErrorCode::XdrDecode, "StateArchival config setting has an unexpected shape")),
        },
        other => Err(HalError::new(ErrorCode::LakeUnavailable, format!("state-archival settings at {at} not resolvable: {other:?}"))),
    }
}

pub fn export(index: &StateIndex, req: &ForkRequest, upstream: Option<&RpcClient>) -> Result<ForkOutput> {
    let info = index.ledger_info(req.at)?.ok_or_else(|| arg(format!("ledger {} is not in the index (its header is needed)", req.at)))?;
    // Ordered, de-duplicated key set.
    let mut keys: BTreeMap<Vec<u8>, (LedgerKey, String)> = BTreeMap::new();
    let mut add = |k: LedgerKey, why: String| {
        keys.entry(hal_sources::decode::key_xdr(&k)).or_insert((k, why));
    };
    for c in &req.contracts {
        add(instance_key(c)?, format!("instance of {c}"));
        for k in index.keys_with_prefix(&contract_data_prefix(c)?, 100_000)? {
            add(k, format!("contract data of {c} changed in the window"));
        }
    }
    for g in &req.accounts {
        add(account_key(g)?, format!("account {g}"));
        for k in index.keys_with_prefix(&trustline_prefix(g)?, 10_000)? {
            add(k, format!("trustline of {g} changed in the window"));
        }
    }
    for t in &req.trustlines {
        let (g, asset) = t.split_once(':').ok_or_else(|| arg(format!("--trustline wants G...:CODE:ISSUER, got {t}")))?;
        add(trustline_key(g, asset)?, format!("requested trustline {t}"));
    }
    for k in &req.extra_keys {
        add(query::parse_key(k)?, "requested key".into());
    }
    // Resolve, then add Wasm code entries named by instances.
    let mut list: Vec<(LedgerKey, String)> = keys.into_values().collect();
    let mut resolved = query::resolve(index, &list.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(), req.at, upstream)?;
    let mut code_keys = Vec::new();
    for a in &resolved {
        if let At::Entry { entry, .. } = a {
            if let LedgerEntryData::ContractData(d) = &entry.data {
                if let ScVal::ContractInstance(inst) = &d.val {
                    if let ContractExecutable::Wasm(h) = &inst.executable {
                        let k = LedgerKey::ContractCode(LedgerKeyContractCode { hash: h.clone() });
                        if !list.iter().any(|(x, _)| *x == k) && !code_keys.iter().any(|(x, _)| *x == k) {
                            code_keys.push((k, format!("wasm code {}", hex::encode(h.0))));
                        }
                    }
                }
            }
        }
    }
    if !code_keys.is_empty() {
        resolved.extend(query::resolve(index, &code_keys.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(), req.at, upstream)?);
        list.extend(code_keys);
    }
    let (min_p, min_t, max_ttl, settings_src) = match req.archival_override {
        Some((p, t, m)) => (p, t, m, "override"),
        None => archival_settings(index, req.at, upstream)?,
    };
    let mut entries = Vec::new();
    let mut exported = Vec::new();
    let mut prov_keys = Vec::new();
    let mut unresolved = Vec::new();
    for ((k, why), a) in list.iter().zip(resolved) {
        let kb = query::key_b64(k);
        match a {
            At::Entry { entry, live_until, source, archived, ttl_from_tip } => {
                if archived {
                    unresolved.push(json!({"key": kb, "why": why, "reason": "archived at this ledger (not live); left out"}));
                    continue;
                }
                entries.push(json!({"entry": serde_json::to_value(&entry).map_err(|e| HalError::new(ErrorCode::XdrDecode, e.to_string()))?, "live_until": live_until}));
                exported.push(entry.clone());
                prov_keys.push(json!({"key": kb, "why": why, "source": source, "lastModifiedLedgerSeq": entry.last_modified_ledger_seq, "liveUntilFromTip": ttl_from_tip}));
            }
            At::Absent => prov_keys.push(json!({"key": kb, "why": why, "source": "absent"})),
            At::Unresolved(reason) => unresolved.push(json!({"key": kb, "why": why, "reason": reason})),
        }
    }
    let network_id: [u8; 32] = Sha256::digest(req.passphrase.as_bytes()).into();
    let snapshot = json!({
        "protocol_version": info.protocol_version,
        "sequence_number": req.at,
        "timestamp": info.close_time,
        "network_id": hex::encode(network_id),
        "base_reserve": info.base_reserve,
        "min_persistent_entry_ttl": min_p,
        "min_temp_entry_ttl": min_t,
        "max_entry_ttl": max_ttl,
        "ledger_entries": entries,
    });
    let (first, last) = index.range()?.unwrap_or((0, 0));
    let provenance = json!({
        "generator": {"name": "holders-at-ledger fork", "version": env!("CARGO_PKG_VERSION")},
        "ledger": req.at,
        "ledgerHash": hex::encode(info.hash),
        "closeTime": info.close_time,
        "indexWindow": [first, last],
        "upstream": upstream.map(|u| u.url.clone()),
        "stateArchivalSettingsSource": settings_src,
        "keys": prov_keys,
        "unresolved": unresolved,
        "note": "upstream entries are accepted only when lastModifiedLedgerSeq < index first ledger (unchanged through the window)",
    });
    let expect = sac_expectations(req.at, &req.contracts, &exported, 5);
    Ok(ForkOutput { snapshot, provenance, expect })
}
