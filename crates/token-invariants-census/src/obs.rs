// SPDX-License-Identifier: Apache-2.0
//! Observation files: what `capture` writes and `analyze` reads (SPEC 11.3).
//! All chain data is kept as base64 XDR so the analysis decodes it itself.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Population {
    pub format: String,
    pub format_version: String,
    pub captured_at: String,
    pub min_holders: u64,
    pub sources: Vec<String>,
    pub tokens: Vec<PopToken>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PopToken {
    pub contract: String,
    /// Holder count reported by Stellar Expert (`trustlines.total`), if known.
    pub holders_reported: Option<u64>,
    pub code: Option<String>,
    /// `stellar-expert`, `hubble-seed`, `sac-baseline` (a token may have several).
    pub origin: Vec<String>,
    /// SEP-11 asset string for a Stellar Asset Contract baseline row (`native` or `CODE:ISSUER`).
    pub sac_asset: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SimResult {
    pub ok: bool,
    /// Return value, base64 `ScVal`.
    pub retval_xdr: Option<String>,
    pub error: Option<String>,
    pub latest_ledger: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RawEvent {
    pub ledger: u32,
    pub tx_hash: String,
    /// base64 `ScVal` per topic.
    pub topics_xdr: Vec<String>,
    pub data_xdr: String,
    /// From RPC: event emitted in a successful contract call (always true for data-lake events, failed txs are skipped).
    pub in_successful_call: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChangeObs {
    /// base64 `LedgerKey`.
    pub key_xdr: String,
    /// base64 `LedgerEntry` before the transaction touched it (`None` = did not exist).
    pub pre_xdr: Option<String>,
    /// base64 `LedgerEntry` after the transaction (`None` = removed).
    pub post_xdr: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TxObs {
    pub ledger: u32,
    pub close_time: u64,
    pub tx_hash: String,
    /// Events emitted by the token contract in this (successful) transaction, in order.
    pub events: Vec<RawEvent>,
    /// The token's balance-candidate entries touched by the transaction, collapsed to first pre / last post.
    pub changes: Vec<ChangeObs>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TipObs {
    pub holder: String,
    /// `balance(holder)` simulated at the tip.
    pub balance: SimResult,
    /// The holder's balance entry key as observed in the ledger sample (base64 `LedgerKey`).
    pub key_xdr: String,
    /// The entry at the tip (base64 `LedgerEntryData`) from `getLedgerEntries`; `None` = absent/archived.
    pub entry_xdr: Option<String>,
    pub entry_last_modified: Option<u32>,
    pub latest_ledger: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Executable {
    /// `wasm`, `stellar-asset`, `missing` (no instance entry), `error`.
    pub kind: String,
    pub wasm_hash: Option<String>,
    pub wasm_size: Option<usize>,
    /// base64 of the `contractspecv0` custom section (a stream of `ScSpecEntry`).
    pub spec_xdr: Option<String>,
    /// `contractmetav0` key/value pairs (e.g. `rssdkver`).
    pub meta: Vec<(String, String)>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Provenance {
    pub captured_at: String,
    pub tool: String,
    pub rpc_url: String,
    pub datalake_url: String,
    pub network_passphrase: String,
    pub rpc_oldest_ledger: u32,
    pub rpc_latest_ledger: u32,
    /// Ledgers read from the data lake for this token (sampled + trailing window).
    pub ledgers_read: Vec<u32>,
    /// Transactions that touched the token but were not kept because of `max_txs`.
    pub txs_truncated: u32,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TokenObs {
    pub format: String,
    pub format_version: String,
    pub token: PopToken,
    pub provenance: Provenance,
    pub executable: Executable,
    pub decimals: SimResult,
    pub name: SimResult,
    pub symbol: SimResult,
    /// `getEvents` sample over the RPC retention window (shape coverage).
    pub rpc_events: Vec<RawEvent>,
    /// Data-lake transactions that touched the token (reconciliation input).
    pub txs: Vec<TxObs>,
    pub tip: Vec<TipObs>,
}
