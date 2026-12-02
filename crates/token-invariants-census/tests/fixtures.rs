// SPDX-License-Identifier: Apache-2.0
//! Offline test over the committed census fixtures (`fixtures/token-invariants/census/`,
//! captured by `scripts/token-invariants/census.sh`). No network.

use sik_token_invariants_census::{analyze, load, report};
use std::path::Path;

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

#[test]
fn committed_census_is_reproducible_from_fixtures() {
    let fixtures = root().join("fixtures/token-invariants/census");
    let (pop, obs) = load(&fixtures).expect("fixtures load");
    assert!(pop.is_some(), "population.json missing");
    assert!(!obs.is_empty(), "no observation files");
    let mut rows: Vec<analyze::Row> = obs.iter().map(analyze::analyze).collect();
    report::sort_rows(&mut rows);
    let doc = report::census_json(pop.as_ref(), &obs, &rows);
    let got = serde_json::to_string_pretty(&doc).unwrap() + "\n";
    let committed = std::fs::read_to_string(root().join("fixtures/token-invariants/report/census.json"))
        .expect("fixtures/token-invariants/report/census.json");
    assert!(
        got == committed,
        "fixtures/token-invariants/report/census.json is stale: run `bash scripts/token-invariants/census.sh --offline`"
    );
    let md = std::fs::read_to_string(root().join("fixtures/token-invariants/report/census.md")).unwrap();
    assert_eq!(report::census_md(&doc, &rows), md, "fixtures/token-invariants/report/census.md is stale");
}

#[test]
fn every_observation_has_provenance_and_decodes() {
    let (pop, obs) = load(&root().join("fixtures/token-invariants/census")).unwrap();
    let min = pop.map(|p| p.min_holders).unwrap_or(100);
    for o in &obs {
        assert_eq!(o.format, sik_token_invariants_census::OBS_FORMAT);
        let p = &o.provenance;
        assert!(p.captured_at.starts_with("20"), "{}", o.token.contract);
        assert!(p.rpc_url.starts_with("https://") && p.datalake_url.starts_with("https://"));
        assert!(p.rpc_latest_ledger > p.rpc_oldest_ledger);
        for t in &o.txs {
            assert!(p.ledgers_read.contains(&t.ledger), "tx ledger {} not in provenance", t.ledger);
            for c in &t.changes {
                sik_token_invariants_census::scval::from_b64::<stellar_xdr::LedgerKey>(&c.key_xdr).unwrap();
            }
        }
        // Holder counts below the threshold are allowed only for seed controls and the SAC baseline.
        if o.token.origin == ["stellar-expert"] {
            assert!(o.token.holders_reported.unwrap_or(0) >= min);
        }
    }
}
