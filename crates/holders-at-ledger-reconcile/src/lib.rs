// SPDX-License-Identifier: Apache-2.0
//! Snapshot assembly and supply reconciliation (SPEC sections 3.6 and 10).

use hal_core::amount::Amount;
use hal_core::asset::AssetId;
use hal_core::error::{ErrorCode, HalError, Result};
use hal_core::lake::LakeNetwork;
use hal_core::snapshot::*;
use hal_core::timefmt;
use hal_core::SCHEMA_VERSION;

/// Sort holders by address and reject duplicates.
pub fn sort_and_validate(mut holders: Vec<Holder>) -> Result<Vec<Holder>> {
    holders.sort_by(|a, b| a.address.cmp(&b.address));
    for w in holders.windows(2) {
        if w[0].address == w[1].address {
            return Err(HalError::new(ErrorCode::DuplicateHolder, format!("duplicate holder {}", w[0].address)));
        }
    }
    Ok(holders)
}

/// Classes the caller deliberately did not resolve, with the reason recorded.
pub type Exclusions = Vec<(HolderType, String)>;

pub fn build_coverage(holders: &[Holder], excluded: &Exclusions) -> Result<Coverage> {
    let cov = |t: HolderType| -> Result<ClassCoverage> {
        let mut sum = Amount::ZERO;
        let mut count = 0u64;
        for h in holders.iter().filter(|h| h.holder_type == t) {
            sum = sum.checked_add(h.balance)?;
            count += 1;
        }
        let reason = excluded.iter().find(|(c, _)| *c == t).map(|(_, r)| r.clone());
        Ok(ClassCoverage { included: reason.is_none(), count, sum, reason })
    };
    Ok(Coverage {
        account: cov(HolderType::Account)?,
        contract: cov(HolderType::Contract)?,
        claimable_balance: cov(HolderType::ClaimableBalance)?,
        liquidity_pool: cov(HolderType::LiquidityPool)?,
    })
}

/// A reference total supply and how it was obtained (`referenceMethod` enum in the schema).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupplyReference {
    pub value: Amount,
    pub method: String,
}

/// Decide the reconciliation status. Rules (SPEC 3.6):
/// * any excluded class => `unreconciled`, never `exact`;
/// * no reference supply => `unreconciled`;
/// * reference present: `exact` iff delta == 0 and no check failed, else `mismatch`.
pub fn reconcile(holders_sum: Amount, reference: Option<SupplyReference>, checks: Vec<Check>, coverage: &Coverage) -> Reconciliation {
    let all_included =
        coverage.account.included && coverage.contract.included && coverage.claimable_balance.included && coverage.liquidity_pool.included;
    let any_fail = checks.iter().any(|c| c.status == CheckStatus::Fail);
    let (status, delta, reference_supply, reference_method) = match reference {
        None => (ReconStatus::Unreconciled, None, None, None),
        Some(r) => {
            let delta = holders_sum.0 as i128 - r.value.0 as i128;
            let status = if !all_included {
                ReconStatus::Unreconciled
            } else if delta == 0 && !any_fail {
                ReconStatus::Exact
            } else {
                ReconStatus::Mismatch
            };
            (status, Some(delta.to_string()), Some(r.value), Some(r.method))
        }
    };
    let status = if !all_included && status == ReconStatus::Exact { ReconStatus::Unreconciled } else { status };
    Reconciliation { status, holders_sum, reference_supply, reference_method, delta, checks }
}

pub struct AssembleInput {
    pub network: LakeNetwork,
    pub asset: AssetId,
    pub decimals: u32,
    pub ledger_sequence: u32,
    pub closed_at_unix: u64,
    pub holders: Vec<Holder>,
    pub excluded: Exclusions,
    pub reference: Option<SupplyReference>,
    pub checks: Vec<Check>,
    pub provenance: Option<serde_json::Value>,
}

/// Build a sealed snapshot from resolved holders.
pub fn assemble(input: AssembleInput) -> Result<HoldersSnapshot> {
    let holders = sort_and_validate(input.holders)?;
    let coverage = build_coverage(&holders, &input.excluded)?;
    let holders_sum = holders.iter().try_fold(Amount::ZERO, |a, h| a.checked_add(h.balance))?;
    let reconciliation = reconcile(holders_sum, input.reference, input.checks, &coverage);
    let (code, issuer, contract_id) = match &input.asset {
        AssetId::Native => (None, None, None),
        AssetId::Classic { code, issuer } => (Some(code.clone()), Some(issuer.clone()), None),
        AssetId::Contract { contract_id } => (None, None, Some(contract_id.clone())),
    };
    let mut snap = HoldersSnapshot {
        schema_version: SCHEMA_VERSION.to_string(),
        kind: "HoldersSnapshot".to_string(),
        network: Network { name: input.network.name.to_string(), passphrase: input.network.passphrase.to_string() },
        asset: SnapshotAsset {
            kind: input.asset.type_str().to_string(),
            canonical: input.asset.canonical(),
            code,
            issuer,
            contract_id,
            decimals: input.decimals,
        },
        at: At {
            ledger_sequence: input.ledger_sequence,
            closed_at: timefmt::unix_to_rfc3339(input.closed_at_unix),
            closed_at_unix: input.closed_at_unix,
        },
        holders,
        look_through: None,
        coverage,
        reconciliation,
        provenance: input.provenance,
        holders_hash: None,
        snapshot_hash: None,
    };
    snap.seal()?;
    snap.check_consistency()?;
    Ok(snap)
}

#[cfg(test)]
mod tests {
    use super::*;

    const G1: &str = "GAAACAQDAQCQMBYIBEFAWDANBYHRAEISCMKBKFQXDAMRUGY4DUPB7JZX";
    const G0: &str = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
    const ISSUER: &str = "GD7777777777777777777777777777777777777777777777777773DB";

    fn acct(a: &str, n: u128) -> Holder {
        Holder {
            address: a.into(),
            holder_type: HolderType::Account,
            balance: Amount(n),
            trustline_flags: Some(1),
            claimants: None,
            pool_total_shares: None,
        }
    }

    fn input(holders: Vec<Holder>, reference: Option<SupplyReference>) -> AssembleInput {
        AssembleInput {
            network: hal_core::lake::PUBNET,
            asset: AssetId::parse(&format!("TEST:{ISSUER}")).unwrap(),
            decimals: 7,
            ledger_sequence: 100,
            closed_at_unix: 1_767_225_596,
            holders,
            excluded: vec![],
            reference,
            checks: vec![],
            provenance: None,
        }
    }

    #[test]
    fn exact_when_reference_matches_and_all_classes_included() {
        let s = assemble(input(vec![acct(G1, 5), acct(G0, 7)], Some(SupplyReference { value: Amount(12), method: "event_delta".into() })))
            .unwrap();
        assert_eq!(s.reconciliation.status, ReconStatus::Exact);
        assert_eq!(s.holders[0].address, G0); // sorted
        assert!(s.snapshot_hash.is_some());
        s.verify_hashes().unwrap();
    }

    #[test]
    fn mismatch_reports_signed_delta() {
        let s = assemble(input(vec![acct(G0, 7)], Some(SupplyReference { value: Amount(9), method: "event_delta".into() }))).unwrap();
        assert_eq!(s.reconciliation.status, ReconStatus::Mismatch);
        assert_eq!(s.reconciliation.delta.as_deref(), Some("-2"));
    }

    #[test]
    fn excluded_class_can_never_be_exact() {
        let mut i = input(vec![acct(G0, 7)], Some(SupplyReference { value: Amount(7), method: "event_delta".into() }));
        i.excluded = vec![(HolderType::ClaimableBalance, "not resolved in this run".into())];
        let s = assemble(i).unwrap();
        assert_eq!(s.reconciliation.status, ReconStatus::Unreconciled);
    }

    #[test]
    fn no_reference_is_unreconciled_and_duplicates_fail() {
        let s = assemble(input(vec![acct(G0, 7)], None)).unwrap();
        assert_eq!(s.reconciliation.status, ReconStatus::Unreconciled);
        assert_eq!(assemble(input(vec![acct(G0, 1), acct(G0, 2)], None)).unwrap_err().code, ErrorCode::DuplicateHolder);
    }

    #[test]
    fn hash_changes_when_a_balance_changes() {
        let a = assemble(input(vec![acct(G0, 7)], None)).unwrap();
        let b = assemble(input(vec![acct(G0, 8)], None)).unwrap();
        assert_ne!(a.snapshot_hash, b.snapshot_hash);
        assert_ne!(a.holders_hash, b.holders_hash);
    }
}
