// SPDX-License-Identifier: Apache-2.0
//! Minimal identity-verifier and compliance contracts for the SEP-57 subject
//! (INV-019). Written for tests: anyone can flip the switches, nothing is
//! checked cryptographically. They exist only so the OZ `RWA` storage helpers
//! have the two contracts SEP-57 requires. DEMO-ONLY.

use soroban_sdk::{contract, contractimpl, contracttype, panic_with_error, symbol_short, Address, Env, Symbol};
use stellar_tokens::rwa::{IdentityVerifier, RWAError};

#[contracttype]
enum IdKey {
    Verified(Address),
    Recovery(Address),
}

/// Identity verifier: an address is verified only after `set_verified(a, true)`.
#[contract]
pub struct StubIdentity;

#[contractimpl]
impl StubIdentity {
    pub fn set_verified(e: Env, account: Address, ok: bool) {
        e.storage().persistent().set(&IdKey::Verified(account), &ok);
    }

    pub fn set_recovery(e: Env, old_account: Address, new_account: Address) {
        e.storage().persistent().set(&IdKey::Recovery(old_account), &new_account);
    }
}

#[contractimpl]
impl IdentityVerifier for StubIdentity {
    fn verify_identity(e: &Env, account: &Address) {
        let ok: bool = e.storage().persistent().get(&IdKey::Verified(account.clone())).unwrap_or(false);
        if !ok {
            panic_with_error!(e, RWAError::IdentityVerificationFailed);
        }
    }

    fn recovery_target(e: &Env, old_account: &Address) -> Option<Address> {
        e.storage().persistent().get(&IdKey::Recovery(old_account.clone()))
    }

    fn set_claim_topics_and_issuers(_e: &Env, _claim_topics_and_issuers: Address, _operator: Address) {}
}

const TX_OK: Symbol = symbol_short!("tx_ok");
const MINT_OK: Symbol = symbol_short!("mint_ok");
const HOOK_PANIC: Symbol = symbol_short!("hookpanic");

/// Compliance: `can_transfer`/`can_create` return the stored switches (default
/// true); with `set_hooks_panic(true)` the post-change hooks panic, which must
/// revert the whole token operation (IV-T57-10).
#[contract]
pub struct StubCompliance;

#[contractimpl]
impl StubCompliance {
    pub fn set_transfer_ok(e: Env, ok: bool) {
        e.storage().instance().set(&TX_OK, &ok);
    }

    pub fn set_mint_ok(e: Env, ok: bool) {
        e.storage().instance().set(&MINT_OK, &ok);
    }

    pub fn set_hooks_panic(e: Env, on: bool) {
        e.storage().instance().set(&HOOK_PANIC, &on);
    }

    pub fn can_transfer(e: Env, _from: Address, _to: Address, _amount: i128, _token: Address) -> bool {
        e.storage().instance().get(&TX_OK).unwrap_or(true)
    }

    pub fn can_create(e: Env, _to: Address, _amount: i128, _token: Address) -> bool {
        e.storage().instance().get(&MINT_OK).unwrap_or(true)
    }

    pub fn transferred(e: Env, _from: Address, _to: Address, _amount: i128, _token: Address) {
        hook(&e);
    }

    pub fn created(e: Env, _to: Address, _amount: i128, _token: Address) {
        hook(&e);
    }

    pub fn destroyed(e: Env, _from: Address, _amount: i128, _token: Address) {
        hook(&e);
    }
}

fn hook(e: &Env) {
    if e.storage().instance().get(&HOOK_PANIC).unwrap_or(false) {
        panic!("compliance hook rejects");
    }
}
