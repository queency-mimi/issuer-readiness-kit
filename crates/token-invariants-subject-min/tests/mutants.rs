// SPDX-License-Identifier: Apache-2.0
//! Planted-bug matrix (INV-006). Each `bug-*` feature plants one defect in the
//! subject; the matching test asserts that the harness reports the **named**
//! invariant. Run all of them with `bash scripts/token-invariants/mutants.sh` (one build per
//! feature). With no bug feature on, this file contains no tests.

#![cfg(feature = "planted")]

use sik_token_invariants_harness::{run_actions, Action, Sut};
use sik_token_invariants_subject_min::{Token, TokenClient};
use soroban_sdk::{
    testutils::{Address as _, EnvTestConfig},
    Address, Env, String,
};

#[allow(dead_code)]
fn deploy() -> Sut {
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

#[allow(dead_code)]
fn expect(invariants: &[&str], actions: &[Action]) {
    let sut = deploy();
    let err = run_actions(&sut, actions).expect_err("planted bug was not detected");
    assert!(invariants.contains(&err.invariant), "expected {invariants:?}, got {err}");
    eprintln!("caught: {err}");
}

use Action::*;

#[cfg(feature = "bug-transfer-burns-one")]
#[test]
fn mutant_transfer_burns_one() {
    expect(&["IV-S41-01"], &[Mint { to: 0, amount: 100 }, Transfer { from: 0, to: 1, amount: 10 }]);
}

#[cfg(feature = "bug-approve-adds")]
#[test]
fn mutant_approve_adds() {
    // The event carries the summed amount, so the event check fires first.
    expect(
        &["IV-EVT-02", "IV-S41-07"],
        &[Approve { from: 0, spender: 3, amount: 500, expires_in: 100 }, Approve { from: 0, spender: 3, amount: 200, expires_in: 100 }],
    );
}

#[cfg(feature = "bug-transfer-from-keeps-allowance")]
#[test]
fn mutant_transfer_from_keeps_allowance() {
    expect(
        &["IV-S41-09"],
        &[
            Mint { to: 0, amount: 100 },
            Approve { from: 0, spender: 3, amount: 50, expires_in: 100 },
            TransferFrom { spender: 3, from: 0, to: 1, amount: 20 },
        ],
    );
}

#[cfg(feature = "bug-burn-from-keeps-allowance")]
#[test]
fn mutant_burn_from_keeps_allowance() {
    expect(
        &["IV-S41-14"],
        &[
            Mint { to: 0, amount: 100 },
            Approve { from: 0, spender: 3, amount: 50, expires_in: 100 },
            BurnFrom { spender: 3, from: 0, amount: 20 },
        ],
    );
}

#[cfg(feature = "bug-burn-keeps-supply")]
#[test]
fn mutant_burn_keeps_supply() {
    expect(&["IV-S41-20"], &[Mint { to: 0, amount: 100 }, Burn { from: 0, amount: 10 }]);
}

#[cfg(feature = "bug-mint-no-event")]
#[test]
fn mutant_mint_no_event() {
    expect(&["IV-EVT-03"], &[Mint { to: 0, amount: 10 }]);
}

#[cfg(feature = "bug-transfer-event-wrong-amount")]
#[test]
fn mutant_transfer_event_wrong_amount() {
    expect(&["IV-EVT-01"], &[Mint { to: 0, amount: 10 }, Transfer { from: 0, to: 1, amount: 5 }]);
}

#[cfg(feature = "bug-allows-overdraft")]
#[test]
fn mutant_allows_overdraft() {
    expect(&["IV-S41-04"], &[Mint { to: 0, amount: 10 }, Transfer { from: 0, to: 1, amount: 50 }]);
}

#[cfg(feature = "bug-negative-amount-accepted")]
#[test]
fn mutant_negative_amount_accepted() {
    expect(&["IV-S41-05"], &[Mint { to: 0, amount: 10 }, Transfer { from: 0, to: 1, amount: -5 }]);
}

#[cfg(feature = "bug-transfer-no-auth")]
#[test]
fn mutant_transfer_no_auth() {
    expect(&["IV-S41-17"], &[Mint { to: 0, amount: 10 }, Transfer { from: 0, to: 1, amount: 5 }]);
}

#[cfg(feature = "bug-transfer-from-auths-owner")]
#[test]
fn mutant_transfer_from_auths_owner() {
    expect(
        &["IV-S41-17"],
        &[
            Mint { to: 0, amount: 10 },
            Approve { from: 0, spender: 3, amount: 5, expires_in: 100 },
            TransferFrom { spender: 3, from: 0, to: 1, amount: 5 },
        ],
    );
}

#[cfg(feature = "bug-approve-reserves")]
#[test]
fn mutant_approve_reserves() {
    expect(&["IV-S41-08"], &[Mint { to: 0, amount: 100 }, Approve { from: 0, spender: 3, amount: 30, expires_in: 100 }]);
}

#[cfg(feature = "bug-metadata-mutates")]
#[test]
fn mutant_metadata_mutates() {
    expect(&["IV-S41-19"], &[Mint { to: 0, amount: 1 }]);
}

#[cfg(feature = "bug-balance-emits")]
#[test]
fn mutant_balance_emits() {
    expect(&["IV-S41-22"], &[Mint { to: 0, amount: 1 }]);
}

#[cfg(feature = "bug-clawback-emits-burn")]
#[test]
fn mutant_clawback_emits_burn() {
    expect(&["IV-EVT-05"], &[Mint { to: 0, amount: 10 }, Clawback { from: 0, amount: 5 }]);
}

#[cfg(feature = "bug-allowance-ignores-expiry")]
#[test]
fn mutant_allowance_ignores_expiry() {
    expect(
        &["IV-S41-11"],
        &[Mint { to: 0, amount: 10 }, Approve { from: 0, spender: 3, amount: 5, expires_in: 10 }, Advance { ledgers: 20 }],
    );
}

#[cfg(feature = "bug-muxed-drops-id")]
#[test]
fn mutant_muxed_drops_id() {
    expect(&["IV-S41-21"], &[Mint { to: 0, amount: 10 }, TransferMuxed { from: 0, to: 1, id: 7, amount: 5 }]);
}

#[cfg(feature = "bug-self-transfer-stale-read")]
#[test]
fn mutant_self_transfer_stale_read() {
    expect(&["IV-S41-02"], &[Mint { to: 0, amount: 10 }, Transfer { from: 0, to: 0, amount: 4 }]);
}

#[cfg(feature = "bug-zero-spend-clears-allowance")]
#[test]
fn mutant_zero_spend_clears_allowance() {
    expect(
        &["IV-S41-06"],
        &[
            Mint { to: 0, amount: 10 },
            Approve { from: 0, spender: 3, amount: 5, expires_in: 100 },
            TransferFrom { spender: 3, from: 0, to: 1, amount: 0 },
        ],
    );
}

#[cfg(feature = "bug-approve-past-expiry")]
#[test]
fn mutant_approve_past_expiry() {
    expect(&["IV-S41-12"], &[Mint { to: 0, amount: 10 }, Approve { from: 0, spender: 3, amount: 5, expires_in: -1 }]);
}

#[cfg(feature = "bug-mint-inexact")]
#[test]
fn mutant_mint_inexact() {
    expect(&["IV-S41-15"], &[Mint { to: 0, amount: 10 }]);
}

#[cfg(feature = "bug-burn-inexact")]
#[test]
fn mutant_burn_inexact() {
    expect(&["IV-S41-13"], &[Mint { to: 0, amount: 100 }, Burn { from: 0, amount: 10 }]);
}

#[cfg(feature = "bug-clawback-inexact")]
#[test]
fn mutant_clawback_inexact() {
    expect(&["IV-S41-16"], &[Mint { to: 0, amount: 100 }, Clawback { from: 0, amount: 10 }]);
}

#[cfg(feature = "bug-transfer-from-overdraft")]
#[test]
fn mutant_transfer_from_overdraft() {
    // The allowance (50) covers the spend but the owner's balance (10) does not.
    expect(
        &["IV-S41-10"],
        &[
            Mint { to: 0, amount: 10 },
            Approve { from: 0, spender: 3, amount: 50, expires_in: 100 },
            TransferFrom { spender: 3, from: 0, to: 1, amount: 40 },
        ],
    );
}

#[cfg(feature = "bug-transfer-from-no-event")]
#[test]
fn mutant_transfer_from_no_event() {
    expect(
        &["IV-EVT-09"],
        &[
            Mint { to: 0, amount: 10 },
            Approve { from: 0, spender: 3, amount: 5, expires_in: 100 },
            TransferFrom { spender: 3, from: 0, to: 1, amount: 5 },
        ],
    );
}

#[cfg(feature = "bug-burn-event-wrong-amount")]
#[test]
fn mutant_burn_event_wrong_amount() {
    expect(&["IV-EVT-04"], &[Mint { to: 0, amount: 100 }, Burn { from: 0, amount: 10 }]);
}

#[cfg(feature = "bug-balance-negative-unknown")]
#[test]
fn mutant_balance_negative_unknown() {
    // Actor 0 never held tokens; the planted balance() reports -1 for it.
    expect(&["IV-S41-03"], &[Mint { to: 1, amount: 10 }]);
}
