// SPDX-License-Identifier: Apache-2.0
//! The SEP-41 core invariants hold on the in-project minimal token, and the
//! exported scenarios execute against it. Planted-bug detection lives in
//! `tests/mutants.rs` (run by `scripts/token-invariants/mutants.sh`); with any `bug-*` feature
//! on, the `planted` feature switches this file off.

#![cfg(not(feature = "planted"))]

use proptest::prelude::*;
use sik_token_invariants_harness::{run_actions, runner::strategies, scenario, Action, Sut};
use sik_token_invariants_subject_min::{Token, TokenClient};
use soroban_sdk::{
    testutils::{Address as _, EnvTestConfig},
    Address, Env, String,
};

fn deploy() -> Sut {
    // No ledger snapshot files: testutils would otherwise write one JSON per Env into test_snapshots/.
    let env = Env::new_with_config(EnvTestConfig { capture_snapshot_at_drop: false });
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let contract = env.register(Token, (admin, 7u32, String::from_str(&env, "Smoke"), String::from_str(&env, "SMK")));
    Sut::new(
        env,
        contract,
        |env, contract, to, amount| TokenClient::new(env, contract).try_mint(to, &amount).is_ok_and(|r| r.is_ok()),
        Some(Box::new(|env, contract| TokenClient::new(env, contract).total_supply())),
    )
    .with_clawback(|env, contract, from, amount| TokenClient::new(env, contract).try_clawback(from, &amount).is_ok_and(|r| r.is_ok()))
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, ..ProptestConfig::default() })]
    #[test]
    fn sep41_core_invariants_hold(actions in strategies::sequence()) {
        let sut = deploy();
        run_actions(&sut, &actions).map_err(|v| TestCaseError::fail(v.to_string()))?;
    }
}

#[test]
fn exported_scenarios_execute_against_the_subject() {
    let scenarios = sik_token_invariants_spec::pack::scenarios("sep41-core").unwrap();
    assert!(scenarios.len() >= 7);
    for s in scenarios {
        let sut = deploy();
        scenario::run(&sut, &s).unwrap_or_else(|v| panic!("{v}"));
    }
}

#[test]
fn model_rejects_what_the_token_rejects() {
    // Fixed sequence covering mint, failing transfer, approve, transfer_from, burn.
    let sut = deploy();
    let seq = [
        Action::Mint { to: 0, amount: 100 },
        Action::Transfer { from: 0, to: 1, amount: 101 },
        Action::Approve { from: 0, spender: 3, amount: 50, expires_in: 100 },
        Action::TransferFrom { spender: 3, from: 0, to: 2, amount: 51 },
        Action::TransferFrom { spender: 3, from: 0, to: 2, amount: 50 },
        Action::Burn { from: 2, amount: 20 },
    ];
    run_actions(&sut, &seq).unwrap();
}

#[test]
fn negative_amounts_rejected() {
    // IV-S41-05: every operation with a negative amount fails and changes nothing.
    let sut = deploy();
    run_actions(
        &sut,
        &[
            Action::Mint { to: 0, amount: 100 },
            Action::Mint { to: 0, amount: -1 },
            Action::Transfer { from: 0, to: 1, amount: -5 },
            Action::Approve { from: 0, spender: 3, amount: -5, expires_in: 10 },
            Action::Burn { from: 0, amount: -1 },
            Action::Clawback { from: 0, amount: -1 },
        ],
    )
    .unwrap();
}

#[test]
fn allowance_is_not_a_reservation() {
    // IV-S41-08: the owner can spend tokens covered by an allowance; transfer_from then fails on balance.
    let sut = deploy();
    run_actions(
        &sut,
        &[
            Action::Mint { to: 0, amount: 100 },
            Action::Approve { from: 0, spender: 3, amount: 80, expires_in: 50 },
            Action::Transfer { from: 0, to: 1, amount: 100 },
            Action::TransferFrom { spender: 3, from: 0, to: 2, amount: 1 },
        ],
    )
    .unwrap();
}

#[test]
fn expiry_allowance_reads_zero_after_live_until() {
    // IV-S41-11 and IV-S41-12.
    let sut = deploy();
    run_actions(
        &sut,
        &[
            Action::Mint { to: 0, amount: 100 },
            Action::Approve { from: 0, spender: 3, amount: 40, expires_in: 10 },
            Action::Advance { ledgers: 10 },
            Action::TransferFrom { spender: 3, from: 0, to: 1, amount: 5 },
            Action::Advance { ledgers: 1 },
            Action::TransferFrom { spender: 3, from: 0, to: 1, amount: 5 },
            Action::Approve { from: 0, spender: 3, amount: 1, expires_in: -1 },
            Action::Approve { from: 0, spender: 3, amount: 0, expires_in: -1 },
        ],
    )
    .unwrap();
}

#[test]
fn auth_required_signers_checked() {
    // IV-S41-17: `from` signs transfer/approve/burn, the spender (not `from`) signs the `_from` variants.
    let sut = deploy();
    assert!(sut.check_auth);
    run_actions(
        &sut,
        &[
            Action::Mint { to: 0, amount: 100 },
            Action::Transfer { from: 0, to: 1, amount: 10 },
            Action::Approve { from: 0, spender: 3, amount: 50, expires_in: 100 },
            Action::TransferFrom { spender: 3, from: 0, to: 2, amount: 10 },
            Action::BurnFrom { spender: 3, from: 0, amount: 10 },
            Action::Burn { from: 1, amount: 5 },
        ],
    )
    .unwrap();
}

#[test]
fn muxed_transfer_credits_base_and_carries_id() {
    // IV-S41-21: balance goes to the base address; the event is the map form with `to_muxed_id`.
    let sut = deploy();
    run_actions(
        &sut,
        &[
            Action::Mint { to: 0, amount: 100 },
            Action::TransferMuxed { from: 0, to: 1, id: 0, amount: 10 },
            Action::TransferMuxed { from: 0, to: 2, id: u64::MAX, amount: 15 },
            Action::TransferMuxed { from: 0, to: 2, id: 9, amount: 1_000 },
        ],
    )
    .unwrap();
}

#[test]
fn clawback_emits_only_clawback() {
    // IV-S41-16 and IV-EVT-05.
    let sut = deploy();
    run_actions(
        &sut,
        &[Action::Mint { to: 2, amount: 50 }, Action::Clawback { from: 2, amount: 20 }, Action::Clawback { from: 2, amount: 31 }],
    )
    .unwrap();
}
