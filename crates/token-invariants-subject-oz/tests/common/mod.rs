// SPDX-License-Identifier: Apache-2.0
//! Deployment of the OZ subjects in testutils and their `ListCalls` / `RwaCalls`
//! adapters for the harness. Shared by `tests/oz.rs` and `tests/mutants.rs`.
#![allow(dead_code)]

use sik_token_invariants_harness::{
    listed::{ListCalls, ListExt, Mode},
    outcome,
    rwa::{RwaCalls, RwaExt},
    Outcome, Sut, ACTORS,
};
use sik_token_invariants_subject_oz::{
    allowlist::{OzAllowList, OzAllowListClient},
    blocklist::{OzBlockList, OzBlockListClient},
    fungible::{OzFungible, OzFungibleClient},
    rwa::{OzRwa, OzRwaClient},
    stubs::{StubCompliance, StubComplianceClient, StubIdentity, StubIdentityClient},
};
use soroban_sdk::{
    testutils::{Address as _, EnvTestConfig},
    Address, Env, String,
};

pub fn env() -> Env {
    // No ledger snapshot files: testutils would otherwise write one JSON per Env into test_snapshots/.
    let env = Env::new_with_config(EnvTestConfig { capture_snapshot_at_drop: false });
    env.mock_all_auths();
    env
}

fn meta(env: &Env) -> (u32, String, String) {
    (7, String::from_str(env, "OZ Subject"), String::from_str(env, "OZS"))
}

/// OZ fungible base + burnable + total supply (INV-018).
pub fn fungible() -> Sut {
    let env = env();
    let admin = Address::generate(&env);
    let (d, n, s) = meta(&env);
    let contract = env.register(OzFungible, (admin, d, n, s));
    Sut::new(
        env,
        contract,
        |env, c, to, amount| outcome(OzFungibleClient::new(env, c).try_mint(to, &amount)).ok,
        Some(Box::new(|env, c| OzFungibleClient::new(env, c).total_supply())),
    )
}

struct AllowCalls;
impl ListCalls for AllowCalls {
    fn set(&self, env: &Env, c: &Address, user: &Address, on: bool, op: &Address) -> Outcome {
        let k = OzAllowListClient::new(env, c);
        if on {
            outcome(k.try_allow_user(user, op))
        } else {
            outcome(k.try_disallow_user(user, op))
        }
    }
    fn listed(&self, env: &Env, c: &Address, user: &Address) -> bool {
        OzAllowListClient::new(env, c).allowed(user)
    }
}

struct BlockCalls;
impl ListCalls for BlockCalls {
    fn set(&self, env: &Env, c: &Address, user: &Address, on: bool, op: &Address) -> Outcome {
        let k = OzBlockListClient::new(env, c);
        if on {
            outcome(k.try_block_user(user, op))
        } else {
            outcome(k.try_unblock_user(user, op))
        }
    }
    fn listed(&self, env: &Env, c: &Address, user: &Address) -> bool {
        OzBlockListClient::new(env, c).blocked(user)
    }
}

/// OZ allowlist subject and its list extension (INV-016).
pub fn allowlist() -> (Sut, ListExt) {
    let env = env();
    let admin = Address::generate(&env);
    let (d, n, s) = meta(&env);
    let contract = env.register(OzAllowList, (admin.clone(), d, n, s));
    let sut = Sut::new(
        env,
        contract,
        |env, c, to, amount| outcome(OzAllowListClient::new(env, c).try_mint(to, &amount)).ok,
        Some(Box::new(|env, c| OzAllowListClient::new(env, c).total_supply())),
    );
    (sut, ListExt { mode: Mode::Allow, operator: admin, calls: Box::new(AllowCalls), mint_gated: false })
}

/// OZ blocklist subject and its list extension (INV-017).
pub fn blocklist() -> (Sut, ListExt) {
    let env = env();
    let admin = Address::generate(&env);
    let (d, n, s) = meta(&env);
    let contract = env.register(OzBlockList, (admin.clone(), d, n, s));
    let sut = Sut::new(
        env,
        contract,
        |env, c, to, amount| outcome(OzBlockListClient::new(env, c).try_mint(to, &amount)).ok,
        Some(Box::new(|env, c| OzBlockListClient::new(env, c).total_supply())),
    );
    (sut, ListExt { mode: Mode::Block, operator: admin, calls: Box::new(BlockCalls), mint_gated: false })
}

struct RwaAdapter {
    identity: Address,
    compliance: Address,
}

impl RwaCalls for RwaAdapter {
    fn forced_transfer(&self, env: &Env, c: &Address, from: &Address, to: &Address, amount: i128, op: &Address) -> Outcome {
        outcome(OzRwaClient::new(env, c).try_forced_transfer(from, to, &amount, op))
    }
    fn burn(&self, env: &Env, c: &Address, user: &Address, amount: i128, op: &Address) -> Outcome {
        outcome(OzRwaClient::new(env, c).try_burn(user, &amount, op))
    }
    fn recover_balance(&self, env: &Env, c: &Address, old: &Address, new: &Address, op: &Address) -> (Outcome, Option<bool>) {
        match OzRwaClient::new(env, c).try_recover_balance(old, new, op) {
            Ok(Ok(r)) => (Outcome::OK, Some(r)),
            other => (outcome(other), None),
        }
    }
    fn set_address_frozen(&self, env: &Env, c: &Address, user: &Address, freeze: bool, op: &Address) -> Outcome {
        outcome(OzRwaClient::new(env, c).try_set_address_frozen(user, &freeze, op))
    }
    fn freeze_partial(&self, env: &Env, c: &Address, user: &Address, amount: i128, op: &Address) -> Outcome {
        outcome(OzRwaClient::new(env, c).try_freeze_partial_tokens(user, &amount, op))
    }
    fn unfreeze_partial(&self, env: &Env, c: &Address, user: &Address, amount: i128, op: &Address) -> Outcome {
        outcome(OzRwaClient::new(env, c).try_unfreeze_partial_tokens(user, &amount, op))
    }
    fn pause(&self, env: &Env, c: &Address, op: &Address) -> Outcome {
        outcome(OzRwaClient::new(env, c).try_pause(op))
    }
    fn unpause(&self, env: &Env, c: &Address, op: &Address) -> Outcome {
        outcome(OzRwaClient::new(env, c).try_unpause(op))
    }
    fn set_compliance(&self, env: &Env, c: &Address, x: &Address, op: &Address) -> Outcome {
        outcome(OzRwaClient::new(env, c).try_set_compliance(x, op))
    }
    fn set_identity_verifier(&self, env: &Env, c: &Address, x: &Address, op: &Address) -> Outcome {
        outcome(OzRwaClient::new(env, c).try_set_identity_verifier(x, op))
    }
    fn is_frozen(&self, env: &Env, c: &Address, user: &Address) -> bool {
        OzRwaClient::new(env, c).is_frozen(user)
    }
    fn frozen_tokens(&self, env: &Env, c: &Address, user: &Address) -> i128 {
        OzRwaClient::new(env, c).get_frozen_tokens(user)
    }
    fn paused(&self, env: &Env, c: &Address) -> bool {
        OzRwaClient::new(env, c).paused()
    }
    fn compliance(&self) -> Address {
        self.compliance.clone()
    }
    fn identity_verifier(&self) -> Address {
        self.identity.clone()
    }
    fn set_verified(&self, env: &Env, user: &Address, ok: bool) {
        StubIdentityClient::new(env, &self.identity).set_verified(user, &ok);
    }
    fn set_recovery(&self, env: &Env, old: &Address, new: &Address) {
        StubIdentityClient::new(env, &self.identity).set_recovery(old, new);
    }
    fn set_transfer_ok(&self, env: &Env, ok: bool) {
        StubComplianceClient::new(env, &self.compliance).set_transfer_ok(&ok);
    }
    fn set_hooks_panic(&self, env: &Env, on: bool) {
        StubComplianceClient::new(env, &self.compliance).set_hooks_panic(&on);
    }
}

/// OZ RWA (SEP-57) subject with stub identity verifier and compliance (INV-019).
/// `verified`: actors verified at the start. Muxed transfers are off: OZ 0.7.1 RWA
/// drops `to_muxed_id` (pinned by `oz_0_7_1_rwa_drops_to_muxed_id`).
pub fn rwa(verified: [bool; ACTORS], forced_requires_verified_to: bool) -> (Sut, RwaExt) {
    let env = env();
    let admin = Address::generate(&env);
    let identity = env.register(StubIdentity, ());
    let compliance = env.register(StubCompliance, ());
    let (d, n, s) = meta(&env);
    let contract = env.register(OzRwa, (admin.clone(), d, n, s, identity.clone(), compliance.clone()));
    let op = admin.clone();
    let mut sut = Sut::new(
        env,
        contract,
        move |env, c, to, amount| outcome(OzRwaClient::new(env, c).try_mint(to, &amount, &op)).ok,
        Some(Box::new(|env, c| OzRwaClient::new(env, c).total_supply())),
    );
    sut.muxed_ok = false;
    let ext = RwaExt {
        operator: admin,
        calls: Box::new(RwaAdapter { identity, compliance }),
        initially_verified: verified,
        forced_requires_verified_to,
    };
    (sut, ext)
}
