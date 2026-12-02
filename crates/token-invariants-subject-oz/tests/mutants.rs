// SPDX-License-Identifier: Apache-2.0
//! Planted-bug matrix for the OZ subjects. Each `bug-oz-*` feature plants one
//! defect in a wrapper (never in OZ code); the matching test asserts that the
//! harness reports the **named** invariant. `bash scripts/token-invariants/mutants.sh` runs them.

#![cfg(feature = "planted")]

mod common;

use sik_token_invariants_harness::{listed::ListAction, run_with, rwa::RwaAction, Action, Step};

#[allow(unused_imports)]
use {Action::*, ListAction::*, RwaAction as R};

#[allow(dead_code)]
fn t<X>(a: Action) -> Step<X> {
    Step::Token(a)
}

#[allow(dead_code)]
fn expect_allow(inv: &str, steps: &[Step<ListAction>]) {
    let (sut, ext) = common::allowlist();
    let err = run_with(&sut, &ext, steps).expect_err("planted bug was not detected");
    assert_eq!(err.invariant, inv, "{err}");
    eprintln!("caught: {err}");
}

#[allow(dead_code)]
fn expect_block(inv: &str, steps: &[Step<ListAction>]) {
    let (sut, ext) = common::blocklist();
    let err = run_with(&sut, &ext, steps).expect_err("planted bug was not detected");
    assert_eq!(err.invariant, inv, "{err}");
    eprintln!("caught: {err}");
}

#[allow(dead_code)]
fn expect_rwa(inv: &str, steps: &[Step<RwaAction>]) {
    let (sut, ext) = common::rwa([true, true, true, false], false);
    let err = run_with(&sut, &ext, steps).expect_err("planted bug was not detected");
    assert_eq!(err.invariant, inv, "{err}");
    eprintln!("caught: {err}");
}

#[cfg(feature = "bug-oz-allow-skips-to")]
#[test]
fn mutant_allow_skips_to() {
    expect_allow(
        "IV-OZA-01",
        &[Step::Ext(Set { user: 0, on: true }), t(Mint { to: 0, amount: 100 }), t(Transfer { from: 0, to: 1, amount: 10 })],
    );
}

#[cfg(feature = "bug-oz-allow-approve-ungated")]
#[test]
fn mutant_allow_approve_ungated() {
    expect_allow("IV-OZA-02", &[t(Approve { from: 2, spender: 3, amount: 5, expires_in: 10 })]);
}

#[cfg(feature = "bug-oz-allow-no-operator")]
#[test]
fn mutant_allow_no_operator() {
    expect_allow("IV-OZA-06", &[Step::Ext(SetByStranger { user: 1, on: true })]);
}

#[cfg(feature = "bug-oz-allow-repeat-event")]
#[test]
fn mutant_allow_repeat_event() {
    expect_allow("IV-OZA-04", &[Step::Ext(Set { user: 0, on: true }), Step::Ext(Set { user: 0, on: true })]);
}

#[cfg(feature = "bug-oz-allow-list-mints")]
#[test]
fn mutant_allow_list_mints() {
    expect_allow("IV-OZA-03", &[Step::Ext(Set { user: 0, on: true })]);
}

#[cfg(feature = "bug-oz-block-ignores-to")]
#[test]
fn mutant_block_ignores_to() {
    expect_block(
        "IV-OZB-01",
        &[Step::Ext(Set { user: 1, on: true }), t(Mint { to: 0, amount: 100 }), t(Transfer { from: 0, to: 1, amount: 10 })],
    );
}

#[cfg(feature = "bug-oz-block-wrong-code")]
#[test]
fn mutant_block_wrong_code() {
    expect_block(
        "IV-OZB-07",
        &[Step::Ext(Set { user: 1, on: true }), t(Mint { to: 0, amount: 100 }), t(Transfer { from: 0, to: 1, amount: 10 })],
    );
}

#[cfg(feature = "bug-oz-block-burn-ungated")]
#[test]
fn mutant_block_burn_ungated() {
    expect_block("IV-OZB-02", &[t(Mint { to: 1, amount: 10 }), Step::Ext(Set { user: 1, on: true }), t(Burn { from: 1, amount: 1 })]);
}

#[cfg(feature = "bug-oz-rwa-frozen-can-receive")]
#[test]
fn mutant_rwa_frozen_can_receive() {
    expect_rwa(
        "IV-T57-06",
        &[Step::Ext(R::SetFrozen { user: 1, freeze: true }), t(Mint { to: 0, amount: 10 }), t(Transfer { from: 0, to: 1, amount: 5 })],
    );
}

#[cfg(feature = "bug-oz-rwa-pause-ignored")]
#[test]
fn mutant_rwa_pause_ignored() {
    expect_rwa("IV-T57-09", &[t(Mint { to: 0, amount: 10 }), Step::Ext(R::Pause), t(Transfer { from: 0, to: 1, amount: 5 })]);
}

#[cfg(feature = "bug-oz-rwa-forced-keeps-frozen")]
#[test]
fn mutant_rwa_forced_keeps_frozen() {
    expect_rwa(
        "IV-T57-05",
        &[
            t(Mint { to: 0, amount: 100 }),
            Step::Ext(R::FreezePartial { user: 0, amount: 80 }),
            Step::Ext(R::Forced { from: 0, to: 1, amount: 50 }),
        ],
    );
}

#[cfg(feature = "bug-oz-rwa-mint-unverified")]
#[test]
fn mutant_rwa_mint_unverified() {
    expect_rwa("IV-T57-02", &[t(Mint { to: 3, amount: 10 })]);
}

#[cfg(feature = "bug-oz-rwa-recover-silent")]
#[test]
fn mutant_rwa_recover_silent() {
    expect_rwa("IV-T57-08", &[t(Mint { to: 0, amount: 10 }), Step::Ext(R::Recover { old: 0, new: 1, mapped: true })]);
}

#[cfg(feature = "bug-oz-rwa-no-operator")]
#[test]
fn mutant_rwa_no_operator() {
    expect_rwa("IV-T57-12", &[Step::Ext(R::Unauthorised(Box::new(R::SetFrozen { user: 0, freeze: true })))]);
}

#[cfg(feature = "bug-oz-rwa-setter-silent")]
#[test]
fn mutant_rwa_setter_silent() {
    expect_rwa("IV-T57-13", &[Step::Ext(R::ResetCompliance)]);
}

#[cfg(feature = "bug-oz-allow-wrong-code")]
#[test]
fn mutant_allow_wrong_code() {
    expect_allow(
        "IV-OZA-08",
        &[Step::Ext(Set { user: 0, on: true }), t(Mint { to: 0, amount: 100 }), t(Transfer { from: 0, to: 1, amount: 10 })],
    );
}

#[cfg(feature = "bug-oz-allow-default-allowed")]
#[test]
fn mutant_allow_default_allowed() {
    expect_allow("IV-OZA-05", &[t(Mint { to: 0, amount: 1 })]);
}

#[cfg(feature = "bug-oz-allow-mint-gated")]
#[test]
fn mutant_allow_mint_gated() {
    // The subject declares an ungated mint (as OZ); a wrapper that gates it is reported.
    expect_allow("IV-OZA-07", &[t(Mint { to: 2, amount: 5 })]);
}

#[cfg(feature = "bug-oz-block-list-burns")]
#[test]
fn mutant_block_list_burns() {
    expect_block("IV-OZB-03", &[t(Mint { to: 1, amount: 10 }), Step::Ext(Set { user: 1, on: true })]);
}

#[cfg(feature = "bug-oz-block-unblock-silent")]
#[test]
fn mutant_block_unblock_silent() {
    expect_block("IV-OZB-04", &[Step::Ext(Set { user: 1, on: true }), Step::Ext(Set { user: 1, on: false })]);
}

#[cfg(feature = "bug-oz-block-default-blocked")]
#[test]
fn mutant_block_default_blocked() {
    expect_block("IV-OZB-05", &[t(Mint { to: 0, amount: 1 })]);
}

#[cfg(feature = "bug-oz-block-no-operator")]
#[test]
fn mutant_block_no_operator() {
    expect_block("IV-OZB-06", &[Step::Ext(SetByStranger { user: 1, on: true })]);
}

#[cfg(feature = "bug-oz-rwa-supply-off")]
#[test]
fn mutant_rwa_supply_off() {
    expect_rwa("IV-T57-01", &[t(Mint { to: 0, amount: 10 })]);
}

#[cfg(feature = "bug-oz-rwa-burn-silent")]
#[test]
fn mutant_rwa_burn_silent() {
    expect_rwa("IV-T57-03", &[t(Mint { to: 0, amount: 10 }), Step::Ext(R::Burn { user: 0, amount: 4 })]);
}

#[cfg(feature = "bug-oz-rwa-forced-mints")]
#[test]
fn mutant_rwa_forced_mints() {
    expect_rwa("IV-T57-04", &[t(Mint { to: 0, amount: 10 }), Step::Ext(R::Forced { from: 0, to: 1, amount: 4 })]);
}

#[cfg(feature = "bug-oz-rwa-freeze-unbounded")]
#[test]
fn mutant_rwa_freeze_unbounded() {
    expect_rwa("IV-T57-07", &[t(Mint { to: 0, amount: 10 }), Step::Ext(R::FreezePartial { user: 0, amount: 11 })]);
}

#[cfg(feature = "bug-oz-rwa-ignores-compliance")]
#[test]
fn mutant_rwa_ignores_compliance() {
    expect_rwa(
        "IV-T57-10",
        &[t(Mint { to: 0, amount: 10 }), Step::Ext(R::SetTransferOk(false)), t(Transfer { from: 0, to: 1, amount: 4 })],
    );
}

#[cfg(feature = "bug-oz-rwa-skips-identity")]
#[test]
fn mutant_rwa_skips_identity() {
    expect_rwa("IV-T57-11", &[t(Mint { to: 0, amount: 10 }), t(Transfer { from: 0, to: 3, amount: 4 })]);
}

#[cfg(feature = "bug-oz-rwa-transfer-from-keeps-allowance")]
#[test]
fn mutant_rwa_transfer_from_keeps_allowance() {
    // IV-T57-14: a SEP-41 invariant (IV-S41-09) fires on the SEP-57 token's transfer_from path.
    expect_rwa(
        "IV-S41-09",
        &[
            t(Mint { to: 0, amount: 10 }),
            t(Approve { from: 0, spender: 1, amount: 5, expires_in: 50 }),
            t(TransferFrom { spender: 1, from: 0, to: 2, amount: 3 }),
        ],
    );
}
