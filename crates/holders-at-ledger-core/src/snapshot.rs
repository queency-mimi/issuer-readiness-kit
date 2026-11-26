// SPDX-License-Identifier: Apache-2.0
//! The `HoldersSnapshot` document (SPEC section 3). Field names are the JSON
//! member names (camelCase). The JSON Schema in `schemas/` is authoritative;
//! these types must round-trip every schema-valid document.

use crate::amount::Amount;
use crate::canonical;
use crate::error::{ErrorCode, HalError, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Network {
    pub name: String,
    pub passphrase: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotAsset {
    #[serde(rename = "type")]
    pub kind: String,
    pub canonical: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issuer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract_id: Option<String>,
    pub decimals: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct At {
    pub ledger_sequence: u32,
    pub closed_at: String,
    pub closed_at_unix: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "snake_case")]
pub enum HolderType {
    Account,
    Contract,
    ClaimableBalance,
    LiquidityPool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Claimant {
    pub destination: String,
    /// Base64 XDR of the `ClaimPredicate`.
    pub predicate_xdr: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Holder {
    pub address: String,
    pub holder_type: HolderType,
    pub balance: Amount,
    /// Raw trustline flags (1 authorized, 2 authorized-to-maintain-liabilities, 4 clawback-enabled).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trustline_flags: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claimants: Option<Vec<Claimant>>,
    /// Total pool shares outstanding, for `liquidity_pool` holders.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pool_total_shares: Option<Amount>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ClassCoverage {
    pub included: bool,
    pub count: u64,
    pub sum: Amount,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    pub account: ClassCoverage,
    pub contract: ClassCoverage,
    pub claimable_balance: ClassCoverage,
    pub liquidity_pool: ClassCoverage,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReconStatus {
    Exact,
    Mismatch,
    Unreconciled,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Pass,
    Fail,
    Skipped,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Check {
    pub id: String,
    pub status: CheckStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Reconciliation {
    pub status: ReconStatus,
    pub holders_sum: Amount,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference_supply: Option<Amount>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference_method: Option<String>,
    /// Signed decimal string: `holdersSum - referenceSupply`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta: Option<String>,
    pub checks: Vec<Check>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HoldersSnapshot {
    pub schema_version: String,
    pub kind: String,
    pub network: Network,
    pub asset: SnapshotAsset,
    pub at: At,
    pub holders: Vec<Holder>,
    /// Optional derived view (SPEC 3.7). Present only when requested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub look_through: Option<Value>,
    pub coverage: Coverage,
    pub reconciliation: Reconciliation,
    /// Not hashed. Free-form generator metadata (SPEC 3.9).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provenance: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holders_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snapshot_hash: Option<String>,
}

impl HoldersSnapshot {
    pub fn to_value(&self) -> Result<Value> {
        serde_json::to_value(self).map_err(|e| HalError::new(ErrorCode::SchemaViolation, e.to_string()))
    }

    /// Fill `holdersHash` and `snapshotHash` (replacing any present).
    pub fn seal(&mut self) -> Result<()> {
        self.holders_hash = None;
        self.snapshot_hash = None;
        let v = self.to_value()?;
        self.holders_hash = Some(canonical::holders_hash(&v)?);
        self.snapshot_hash = Some(canonical::snapshot_hash(&v)?);
        Ok(())
    }

    /// Recompute both hashes and compare with the stored ones.
    pub fn verify_hashes(&self) -> Result<()> {
        let v = self.to_value()?;
        let want_h = canonical::holders_hash(&v)?;
        let want_s = canonical::snapshot_hash(&v)?;
        if self.holders_hash.as_deref() != Some(want_h.as_str()) {
            return Err(HalError::new(ErrorCode::HashMismatch, format!("holdersHash is {:?}, recomputed {want_h}", self.holders_hash)));
        }
        if self.snapshot_hash.as_deref() != Some(want_s.as_str()) {
            return Err(HalError::new(ErrorCode::HashMismatch, format!("snapshotHash is {:?}, recomputed {want_s}", self.snapshot_hash)));
        }
        Ok(())
    }

    /// Structural rules the schema cannot express (SPEC 3.5): holders sorted by
    /// address (byte order) with unique addresses, `coverage` matching `holders`,
    /// `reconciliation.holdersSum` equal to the sum of balances.
    pub fn check_consistency(&self) -> Result<()> {
        for w in self.holders.windows(2) {
            match w[0].address.cmp(&w[1].address) {
                std::cmp::Ordering::Less => {}
                std::cmp::Ordering::Equal => {
                    return Err(HalError::new(ErrorCode::DuplicateHolder, format!("duplicate holder {}", w[0].address)))
                }
                std::cmp::Ordering::Greater => {
                    return Err(HalError::new(ErrorCode::SchemaViolation, format!("holders not sorted at {}", w[1].address)))
                }
            }
        }
        let mut total = Amount::ZERO;
        let mut per = [(0u64, Amount::ZERO); 4];
        for h in &self.holders {
            total = total.checked_add(h.balance)?;
            let i = match h.holder_type {
                HolderType::Account => 0,
                HolderType::Contract => 1,
                HolderType::ClaimableBalance => 2,
                HolderType::LiquidityPool => 3,
            };
            per[i].0 += 1;
            per[i].1 = per[i].1.checked_add(h.balance)?;
        }
        if total != self.reconciliation.holders_sum {
            return Err(HalError::new(
                ErrorCode::SchemaViolation,
                format!("reconciliation.holdersSum {} != sum of holders {total}", self.reconciliation.holders_sum),
            ));
        }
        let cov = [&self.coverage.account, &self.coverage.contract, &self.coverage.claimable_balance, &self.coverage.liquidity_pool];
        for (c, (n, s)) in cov.iter().zip(per) {
            if c.count != n || c.sum != s {
                return Err(HalError::new(ErrorCode::SchemaViolation, "coverage counts/sums do not match holders"));
            }
        }
        Ok(())
    }
}
