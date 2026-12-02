// SPDX-License-Identifier: Apache-2.0
//! The invariant packs against the OpenZeppelin-built subjects (OZ 0.7.1):
//! `sep41-core` on the fungible base (INV-018), `oz-allowlist` (INV-016),
//! `oz-blocklist` (INV-017) and `sep57-trex` on the RWA token (INV-019..021).
//! With any `bug-oz-*` feature on, the `planted` feature switches this file off.

#![cfg(not(feature = "planted"))]

mod common;

use proptest::prelude::*;
use sik_token_invariants_harness::{
    listed::{self, ListAction},
    run_actions, run_with,
    runner::strategies as s41,
    rwa::{self, RwaAction},
    Action, Step, Sut,
};

use Action::*;
use ListAction::*;
use RwaAction as R;

/// 24 cases per property by default (each deploys contracts); `PROPTEST_CASES=n` overrides.
fn cases() -> u32 {
    std::env::var("PROPTEST_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(24)
}

fn t(a: Action) -> Step<ListAction> {
    Step::Token(a)
}

fn r(a: Action) -> Step<RwaAction> {
    Step::Token(a)
}

fn x(a: RwaAction) -> Step<RwaAction> {
    Step::Ext(a)
}

// ---------- INV-018: sep41-core on the OZ fungible base ----------

proptest! {
    #![proptest_config(ProptestConfig { cases: cases(), ..ProptestConfig::default() })]
    #[test]
    fn oz_fungible_sep41_core_holds(actions in s41::sequence()) {
        let sut = common::fungible();
        run_actions(&sut, &actions).map_err(|v| TestCaseError::fail(v.to_string()))?;
    }
}

#[test]
fn oz_fungible_fixed_sequence() {
    let sut = common::fungible();
    run_actions(
        &sut,
        &[
            Mint { to: 0, amount: 100 },
            Transfer { from: 0, to: 1, amount: 101 },
            Approve { from: 0, spender: 3, amount: 50, expires_in: 100 },
            TransferFrom { spender: 3, from: 0, to: 2, amount: 50 },
            BurnFrom { spender: 3, from: 0, amount: 1 },
            Burn { from: 2, amount: 20 },
            TransferMuxed { from: 1, to: 2, id: 7, amount: 0 },
            TransferMuxed { from: 0, to: 2, id: u64::MAX, amount: 10 },
            Approve { from: 0, spender: 3, amount: 5, expires_in: 10 },
            Advance { ledgers: 11 },
            TransferFrom { spender: 3, from: 0, to: 1, amount: 1 },
            Approve { from: 0, spender: 3, amount: 1, expires_in: -1 },
            Mint { to: 0, amount: -1 },
        ],
    )
    .unwrap();
}

#[test]
fn oz_fungible_self_and_zero_transfers() {
    // INV-009 / IV-S41-02, IV-S41-06 on OZ: self-transfer and zero amounts change nothing.
    let sut = common::fungible();
    run_actions(
        &sut,
        &[
            Mint { to: 0, amount: 50 },
            Transfer { from: 0, to: 0, amount: 30 },
            Transfer { from: 0, to: 0, amount: 51 },
            Transfer { from: 0, to: 1, amount: 0 },
            Transfer { from: 3, to: 1, amount: 0 },
            Burn { from: 0, amount: 0 },
            Approve { from: 0, spender: 3, amount: 0, expires_in: 5 },
            TransferFrom { spender: 3, from: 0, to: 0, amount: 0 },
        ],
    )
    .unwrap();
    let c = sut.client();
    assert_eq!(c.balance(&sut.actors[0]), 50);
}

// ---------- INV-016: OZ allowlist ----------

fn allow_run(steps: &[Step<ListAction>]) -> Result<(), sik_token_invariants_harness::Violation> {
    let (sut, ext) = common::allowlist();
    run_with(&sut, &ext, steps)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: cases(), ..ProptestConfig::default() })]
    #[test]
    fn oz_allowlist_pack_holds(steps in listed::strategies::sequence()) {
        allow_run(&steps).map_err(|v| TestCaseError::fail(v.to_string()))?;
    }

    #[test]
    fn oz_blocklist_pack_holds(steps in listed::strategies::sequence()) {
        let (sut, ext) = common::blocklist();
        run_with(&sut, &ext, &steps).map_err(|v| TestCaseError::fail(v.to_string()))?;
    }
}

#[test]
fn allowlist_default_deny_and_both_ends() {
    // IV-OZA-05, IV-OZA-01, IV-OZA-08: nobody is allowed at first; a transfer needs both ends.
    allow_run(&[
        t(Mint { to: 0, amount: 100 }), // IV-OZA-07: mint to a non-allowed address succeeds on OZ
        t(Transfer { from: 0, to: 1, amount: 10 }),
        Step::Ext(Set { user: 0, on: true }),
        t(Transfer { from: 0, to: 1, amount: 10 }),
        Step::Ext(Set { user: 1, on: true }),
        t(Transfer { from: 0, to: 1, amount: 10 }),
        t(Approve { from: 0, spender: 3, amount: 20, expires_in: 50 }),
        // The spender need not be allowed; `to` must be.
        t(TransferFrom { spender: 3, from: 0, to: 1, amount: 5 }),
        t(TransferFrom { spender: 3, from: 0, to: 2, amount: 5 }),
    ])
    .unwrap();
}

#[test]
fn allowlist_owner_gates_approve_and_burn() {
    // IV-OZA-02.
    allow_run(&[
        t(Mint { to: 2, amount: 30 }),
        t(Approve { from: 2, spender: 3, amount: 10, expires_in: 50 }),
        t(Burn { from: 2, amount: 1 }),
        Step::Ext(Set { user: 2, on: true }),
        t(Approve { from: 2, spender: 3, amount: 10, expires_in: 50 }),
        t(BurnFrom { spender: 3, from: 2, amount: 4 }),
        t(Burn { from: 2, amount: 1 }),
        Step::Ext(Set { user: 2, on: false }),
        t(BurnFrom { spender: 3, from: 2, amount: 1 }),
        t(Burn { from: 2, amount: 1 }),
    ])
    .unwrap();
}

#[test]
fn allowlist_idempotent_changes_emit_nothing_and_need_operator() {
    // IV-OZA-03, IV-OZA-04, IV-OZA-06.
    allow_run(&[
        t(Mint { to: 0, amount: 5 }),
        Step::Ext(Set { user: 0, on: true }),
        Step::Ext(Set { user: 0, on: true }),
        Step::Ext(Set { user: 1, on: false }),
        Step::Ext(SetByStranger { user: 1, on: true }),
        Step::Ext(SetWithoutAuth { user: 1, on: true }),
        Step::Ext(SetByStranger { user: 0, on: false }),
        Step::Ext(Set { user: 0, on: false }),
        Step::Ext(Set { user: 0, on: false }),
    ])
    .unwrap();
}

#[test]
fn blocklist_default_allow_and_either_end() {
    // IV-OZB-01, 02, 04, 05, 06, 07.
    let (sut, ext) = common::blocklist();
    run_with(
        &sut,
        &ext,
        &[
            t(Mint { to: 0, amount: 100 }),
            t(Transfer { from: 0, to: 1, amount: 10 }),
            Step::Ext(Set { user: 1, on: true }),
            Step::Ext(Set { user: 1, on: true }),
            t(Transfer { from: 0, to: 1, amount: 10 }),
            t(Transfer { from: 1, to: 0, amount: 1 }),
            t(Approve { from: 1, spender: 3, amount: 1, expires_in: 10 }),
            t(Burn { from: 1, amount: 1 }),
            Step::Ext(SetByStranger { user: 1, on: false }),
            Step::Ext(SetWithoutAuth { user: 1, on: false }),
            Step::Ext(Set { user: 1, on: false }),
            t(Transfer { from: 1, to: 0, amount: 1 }),
            t(Burn { from: 1, amount: 1 }),
        ],
    )
    .unwrap();
}

#[test]
fn list_packs_report_a_list_violation() {
    // The list gate is real: a model that thinks bob is allowed predicts success; OZ refuses
    // with 113. We emulate a wrong model by running the plain SEP-41 runner on the allowlist
    // subject, which must then report the failed transfer.
    let (sut, _ext) = common::allowlist();
    let err = run_actions(&sut, &[Mint { to: 0, amount: 10 }, Transfer { from: 0, to: 1, amount: 5 }]).unwrap_err();
    assert_eq!(err.invariant, "IV-S41-01", "{err}");
    assert!(err.detail.contains("code Some(113)"), "{err}");
}

// ---------- INV-019..021: SEP-57 on OZ RWA ----------

const ALL: [bool; 4] = [true, true, true, false];

fn rwa_run(steps: &[Step<RwaAction>]) -> Result<(), sik_token_invariants_harness::Violation> {
    let (sut, ext) = common::rwa(ALL, false);
    run_with(&sut, &ext, steps)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: cases(), ..ProptestConfig::default() })]
    #[test]
    fn oz_rwa_sep57_pack_holds(steps in rwa::strategies::sequence()) {
        rwa_run(&steps).map_err(|v| TestCaseError::fail(v.to_string()))?;
    }

    #[test]
    fn oz_rwa_sep41_paths_hold_for_verified_participants(actions in s41::sequence()) {
        // IV-T57-14: every SEP-41 invariant on transfer/transfer_from/approve paths.
        let (sut, ext) = common::rwa([true; 4], false);
        let steps: Vec<Step<RwaAction>> = actions.into_iter().map(Step::Token).collect();
        run_with(&sut, &ext, &steps).map_err(|v| TestCaseError::fail(v.to_string()))?;
    }
}

#[test]
fn rwa_mint_supply_burn_forced() {
    // IV-T57-01, 02, 03, 04, 11.
    rwa_run(&[
        r(Mint { to: 3, amount: 10 }), // unverified recipient: rejected
        r(Mint { to: 0, amount: 100 }),
        r(Transfer { from: 0, to: 3, amount: 5 }), // unverified recipient
        x(R::Forced { from: 0, to: 1, amount: 40 }),
        x(R::Forced { from: 0, to: 1, amount: 61 }),
        x(R::Burn { user: 1, amount: 15 }),
        x(R::Burn { user: 1, amount: 26 }),
        x(R::SetVerified { user: 3, ok: true }),
        r(Transfer { from: 0, to: 3, amount: 5 }),
    ])
    .unwrap();
}

#[test]
fn rwa_freeze_rules() {
    // IV-T57-05, 06, 07.
    rwa_run(&[
        r(Mint { to: 0, amount: 100 }),
        x(R::FreezePartial { user: 0, amount: 70 }),
        x(R::FreezePartial { user: 0, amount: 31 }),
        r(Transfer { from: 0, to: 1, amount: 31 }), // free is 30
        r(Transfer { from: 0, to: 1, amount: 30 }),
        x(R::Forced { from: 0, to: 2, amount: 50 }), // unfreezes the 50 - 0 shortfall first
        x(R::UnfreezePartial { user: 0, amount: 21 }),
        x(R::Burn { user: 0, amount: 20 }),
        x(R::SetFrozen { user: 1, freeze: true }),
        r(Transfer { from: 1, to: 0, amount: 1 }),
        r(Transfer { from: 2, to: 1, amount: 1 }),
        r(Approve { from: 2, spender: 3, amount: 5, expires_in: 50 }),
        r(TransferFrom { spender: 3, from: 2, to: 1, amount: 1 }),
        x(R::Forced { from: 1, to: 0, amount: 5 }), // forced works on a frozen sender
        x(R::SetFrozen { user: 1, freeze: false }),
        r(Transfer { from: 1, to: 0, amount: 1 }),
    ])
    .unwrap();
}

#[test]
fn rwa_recovery_pause_compliance_setters() {
    // IV-T57-08, 09, 10, 13.
    rwa_run(&[
        r(Mint { to: 0, amount: 60 }),
        x(R::FreezePartial { user: 0, amount: 10 }),
        x(R::SetFrozen { user: 0, freeze: true }),
        x(R::Recover { old: 0, new: 1, mapped: false }), // no recovery mapping: refused
        x(R::Recover { old: 0, new: 3, mapped: true }),  // new account unverified: refused
        x(R::Recover { old: 0, new: 1, mapped: true }),
        x(R::Recover { old: 0, new: 1, mapped: true }), // nothing left: returns false
        x(R::SetFrozen { user: 1, freeze: false }),
        x(R::Pause),
        x(R::Pause),
        r(Transfer { from: 1, to: 2, amount: 1 }),
        x(R::Unpause),
        r(Transfer { from: 1, to: 2, amount: 1 }),
        x(R::SetTransferOk(false)),
        r(Transfer { from: 1, to: 2, amount: 1 }),
        x(R::SetTransferOk(true)),
        x(R::HooksPanic(true)),
        r(Transfer { from: 1, to: 2, amount: 1 }),
        r(Mint { to: 2, amount: 1 }),
        x(R::Burn { user: 1, amount: 1 }),
        x(R::Forced { from: 1, to: 2, amount: 1 }),
        x(R::HooksPanic(false)),
        x(R::ResetCompliance),
        x(R::ResetIdentityVerifier),
    ])
    .unwrap();
}

#[test]
fn rwa_operator_authority() {
    // IV-T57-12: every control function fails for a non-operator and changes nothing.
    let u = |a: RwaAction| x(R::Unauthorised(Box::new(a)));
    rwa_run(&[
        r(Mint { to: 0, amount: 50 }),
        u(R::Forced { from: 0, to: 1, amount: 5 }),
        u(R::Burn { user: 0, amount: 5 }),
        u(R::Recover { old: 0, new: 1, mapped: true }),
        u(R::SetFrozen { user: 0, freeze: true }),
        u(R::FreezePartial { user: 0, amount: 5 }),
        u(R::UnfreezePartial { user: 0, amount: 0 }),
        u(R::Pause),
        u(R::ResetCompliance),
        u(R::ResetIdentityVerifier),
    ])
    .unwrap();
}

// ---------- Recorded OZ 0.7.1 differences (pinned so a version bump re-checks them) ----------

#[test]
fn oz_0_7_1_rwa_forced_transfer_accepts_unverified_recipient() {
    // SEP-57 v0.4.0: forced_transfer is "between two whitelisted wallets". OZ 0.7.1 does not
    // verify `to`; OZ 0.8.0 calls verify_identity(to) first (source read, not run here).
    let (sut, ext) = common::rwa(ALL, true);
    let err = run_with(&sut, &ext, &[r(Mint { to: 0, amount: 10 }), x(R::Forced { from: 0, to: 3, amount: 5 })]).unwrap_err();
    assert_eq!(err.invariant, "IV-T57-04", "{err}");
}

#[test]
fn oz_0_7_1_rwa_drops_to_muxed_id() {
    // SEP-57 v0.4.0 adds MuxedTransfer with to_muxed_id. OZ 0.7.1 RWA passes `to.address()`
    // and emits the plain transfer event; OZ 0.8.0 passes the MuxedAddress (source read).
    let (mut sut, ext) = common::rwa([true; 4], false);
    sut.muxed_ok = true;
    let err = run_with(&sut, &ext, &[r(Mint { to: 0, amount: 10 }), r(TransferMuxed { from: 0, to: 1, id: 9, amount: 5 })]).unwrap_err();
    assert_eq!(err.invariant, "IV-S41-21", "{err}");
}

#[allow(dead_code)]
fn _type_check(_: &Sut) {}
