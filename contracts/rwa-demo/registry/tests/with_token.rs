// SPDX-License-Identifier: Apache-2.0
//! The unchanged demo token, wired to the registry through its own operator setters, can mint,
//! transfer, freeze and force a transfer.

use sik_demo_registry::{DemoRegistry, DemoRegistryClient};
use sik_maker_checker_rwa_demo::{RwaDemo, RwaDemoClient};
use soroban_sdk::{testutils::Address as _, Address, Env, String};

struct World {
    token: RwaDemoClient<'static>,
    registry: DemoRegistryClient<'static>,
    operator: Address,
    alice: Address,
    bob: Address,
    outsider: Address,
}

fn world() -> World {
    let e = Env::default();
    e.mock_all_auths();
    let operator = Address::generate(&e);
    let token_id = e.register(RwaDemo, (operator.clone(), 0u32, String::from_str(&e, "Demo"), String::from_str(&e, "DEMO")));
    let registry_id = e.register(DemoRegistry, (operator.clone(),));
    let token = RwaDemoClient::new(&e, &token_id);
    token.set_identity_verifier(&registry_id, &operator);
    token.set_compliance(&registry_id, &operator);
    let registry = DemoRegistryClient::new(&e, &registry_id);
    let (alice, bob, outsider) = (Address::generate(&e), Address::generate(&e), Address::generate(&e));
    registry.set_verified(&alice, &true);
    registry.set_verified(&bob, &true);
    World { token, registry, operator, alice, bob, outsider }
}

#[test]
fn mint_transfer_and_forced_transfer_work_for_verified_holders() {
    let w = world();
    w.token.mint(&w.alice, &100, &w.operator);
    w.token.transfer(&w.alice, &w.bob, &30);
    w.token.forced_transfer(&w.bob, &w.alice, &10, &w.operator);
    assert_eq!((w.token.balance(&w.alice), w.token.balance(&w.bob), w.token.total_supply()), (80, 20, 100));
}

#[test]
fn an_unverified_address_cannot_receive_or_be_minted_to() {
    let w = world();
    w.token.mint(&w.alice, &100, &w.operator);
    assert!(w.token.try_transfer(&w.alice, &w.outsider, &1).is_err());
    assert!(w.token.try_mint(&w.outsider, &1, &w.operator).is_err());
    w.registry.set_verified(&w.outsider, &true);
    w.token.transfer(&w.alice, &w.outsider, &1);
    assert_eq!(w.token.balance(&w.outsider), 1);
}

#[test]
fn a_frozen_holder_cannot_send_but_can_be_forced() {
    let w = world();
    w.token.mint(&w.alice, &100, &w.operator);
    w.token.set_address_frozen(&w.alice, &true, &w.operator);
    assert!(w.token.try_transfer(&w.alice, &w.bob, &1).is_err());
    w.token.forced_transfer(&w.alice, &w.bob, &40, &w.operator);
    assert_eq!(w.token.balance(&w.bob), 40);
}

#[test]
fn only_the_operator_changes_the_list() {
    let w = world();
    w.registry.env.set_auths(&[]);
    assert!(w.registry.try_set_verified(&w.outsider, &true).is_err());
    assert!(!w.registry.is_verified(&w.outsider));
}
