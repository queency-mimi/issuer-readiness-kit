// SPDX-License-Identifier: Apache-2.0
//! Data sources (SPEC section 7): the day-before baseline and the ledger lake.
//! `http` (HAL-008) reads the public Galexie lake or a local mirror; `decode`
//! (HAL-009) turns objects into ordered ledger-entry changes; `csv_baseline`
//! (HAL-007) reads the SPEC 7.1 baseline. BigQuery stays a stub (HAL-010).

pub mod csv_baseline;
pub mod decode;
pub mod http;

pub use csv_baseline::CsvBaseline;
pub use hal_core::lake;
pub use http::HttpLake;

use hal_core::amount::Amount;
use hal_core::error::{ErrorCode, HalError, Result};

/// Class of a baseline row (mirrors the Hubble silver tables).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaselineClass {
    /// `trustlines_snapshot` with `liquidity_pool_id = ''`.
    Trustline,
    /// `accounts_snapshot` (native XLM balance).
    NativeAccount,
    /// `trustlines_snapshot` with `asset_type = 'pool_share'`.
    PoolShare,
    /// `liquidity_pools_snapshot` (reserves).
    PoolReserve,
    /// `contract_data_snapshot` rows holding SAC / token balances.
    ContractBalance,
    /// `claimable_balances_current` only (no snapshot table exists): usable
    /// as a baseline only if the date is today; otherwise HAL-012 derives it.
    ClaimableBalance,
}

impl BaselineClass {
    pub fn parse(s: &str) -> Result<BaselineClass> {
        Ok(match s {
            "trustline" => BaselineClass::Trustline,
            "native_account" => BaselineClass::NativeAccount,
            "pool_share" => BaselineClass::PoolShare,
            "pool_reserve" => BaselineClass::PoolReserve,
            "contract_balance" => BaselineClass::ContractBalance,
            "claimable_balance" => BaselineClass::ClaimableBalance,
            other => return Err(HalError::new(ErrorCode::BaselineSchema, format!("unknown baseline class {other:?}"))),
        })
    }
}

/// One baseline row; the CSV/Parquet column set is SPEC section 7.1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaselineRow {
    pub class: BaselineClass,
    /// Holder address (`G`, `C`, `B` or `L` form) or pool id.
    pub address: String,
    /// Canonical asset string the row is about.
    pub asset: String,
    pub balance: Amount,
    pub flags: Option<u32>,
    pub last_modified_ledger: u32,
}

/// What a baseline covers. The replay must start at `as_of_ledger + 1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaselineMeta {
    /// Last ledger included in the baseline state.
    pub as_of_ledger: u32,
    /// `hubble-csv`, `hubble-parquet`, `hubble-bigquery`, `none`.
    pub source: String,
}

pub trait BaselineSource {
    fn meta(&self) -> &BaselineMeta;
    /// Rows for one asset, in any order.
    fn rows(&self, asset: &str) -> Result<Vec<BaselineRow>>;
}

/// Optional BigQuery path (SPEC 7.3). Needs a GCP login, so it is never used in
/// tests. Behind a cargo feature in HAL-010; this stub only documents the seam.
#[derive(Debug, Clone)]
pub struct BigQueryBaseline {
    pub project: String,
    pub meta: BaselineMeta,
}

impl BaselineSource for BigQueryBaseline {
    fn meta(&self) -> &BaselineMeta {
        &self.meta
    }
    fn rows(&self, _asset: &str) -> Result<Vec<BaselineRow>> {
        Err(HalError::new(ErrorCode::NotImplemented, "BigQuery baseline not built yet (HAL-010); use a CSV baseline"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Created,
    Updated,
    Removed,
    /// Entry state at the start of the ledger (meta `STATE`); informative only.
    State,
}

/// Decoded ledger entry, restricted to what holder resolution needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Account {
        account_id: String,
        balance: Amount,
    },
    Trustline {
        account_id: String,
        asset: String,
        balance: Amount,
        flags: u32,
    },
    ClaimableBalance {
        balance_id: String,
        asset: String,
        amount: Amount,
        claimants: Vec<(String, String)>,
    },
    LiquidityPool {
        pool_id: String,
        asset_a: String,
        asset_b: String,
        reserve_a: Amount,
        reserve_b: Amount,
        total_shares: Amount,
    },
    /// Raw contract data; `key_xdr`/`val_xdr` are base64 `ScVal`s.
    ContractData {
        contract_id: String,
        key_xdr: String,
        val_xdr: String,
        persistent: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryChange {
    pub ledger_sequence: u32,
    /// Order within the ledger (transaction apply order, then operation index).
    pub ordinal: u32,
    pub kind: ChangeKind,
    pub entry: Entry,
}

/// Reader for the ledger lake (or any other `LedgerCloseMeta` source).
pub trait LedgerLake {
    /// Newest ledger available.
    fn head(&self) -> Result<u32>;
    /// Decoded entry changes of one ledger, in apply order (HAL-009).
    fn changes(&self, sequence: u32) -> Result<Vec<EntryChange>>;
}

impl LedgerLake for HttpLake {
    fn head(&self) -> Result<u32> {
        HttpLake::head(self)
    }
    fn changes(&self, sequence: u32) -> Result<Vec<EntryChange>> {
        let ledgers = decode::decode_ledgers(&self.fetch(sequence)?)?;
        let mut out = Vec::new();
        for l in ledgers.iter().filter(|l| l.info.sequence == sequence) {
            out.extend(decode::holder_changes(l)?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unbuilt_bigquery_baseline_returns_an_error_instead_of_panicking() {
        let baseline =
            BigQueryBaseline { project: String::new(), meta: BaselineMeta { as_of_ledger: 1, source: "hubble-bigquery".into() } };
        assert_eq!(baseline.rows("native").unwrap_err().code, ErrorCode::NotImplemented);
    }

    #[test]
    fn baseline_class_parses() {
        assert_eq!(BaselineClass::parse("trustline").unwrap(), BaselineClass::Trustline);
        assert_eq!(BaselineClass::parse("nope").unwrap_err().code, ErrorCode::BaselineSchema);
    }

    #[test]
    fn lake_layout_is_reexported() {
        assert!(lake::object_url(2).ends_with("/FFFFFFFD--2.xdr.zst"));
    }
}
