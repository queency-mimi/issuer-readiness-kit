// SPDX-License-Identifier: Apache-2.0
//! DEMO-ONLY identity verifier and compliance contract for the kit's shared testnet token.
//!
//! SEP-57 needs both before a token can mint, transfer or force a transfer. This one is the
//! smallest honest stand-in: an operator-managed list of verified addresses and recovery targets,
//! and compliance hooks that allow everything. There are no claims, claim issuers or modules, so
//! it says nothing about how a real identity stack behaves. **Not audited. Never for value.**
#![no_std]

use soroban_sdk::{contract, contractimpl, contracttype, panic_with_error, symbol_short, Address, Env, Symbol};
use stellar_tokens::rwa::RWAError;

const OPERATOR: Symbol = symbol_short!("operator");
const TTL_THRESHOLD: u32 = 17_280 * 29;
const TTL_EXTEND_TO: u32 = 17_280 * 30;

#[contracttype]
enum Key {
    Verified(Address),
    Recovery(Address),
}

#[contract]
pub struct DemoRegistry;

fn require_operator(e: &Env) {
    let operator: Address = e.storage().instance().get(&OPERATOR).expect("operator set in constructor");
    operator.require_auth();
    e.storage().instance().extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
}

#[contractimpl]
impl DemoRegistry {
    pub fn __constructor(e: &Env, operator: Address) {
        e.storage().instance().set(&OPERATOR, &operator);
    }

    pub fn set_verified(e: &Env, account: Address, verified: bool) {
        require_operator(e);
        let key = Key::Verified(account);
        e.storage().persistent().set(&key, &verified);
        e.storage().persistent().extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
    }

    pub fn set_recovery(e: &Env, old_account: Address, new_account: Address) {
        require_operator(e);
        let key = Key::Recovery(old_account);
        e.storage().persistent().set(&key, &new_account);
        e.storage().persistent().extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
    }

    pub fn is_verified(e: &Env, account: Address) -> bool {
        e.storage().persistent().get(&Key::Verified(account)).unwrap_or(false)
    }

    // SEP-57 identity verifier, as the token calls it.

    pub fn verify_identity(e: &Env, account: Address) {
        if !Self::is_verified(e, account) {
            panic_with_error!(e, RWAError::IdentityVerificationFailed);
        }
    }

    pub fn recovery_target(e: &Env, old_account: Address) -> Option<Address> {
        e.storage().persistent().get(&Key::Recovery(old_account))
    }

    // SEP-57 compliance, as the token calls it. The demo has no transfer rules.

    pub fn can_transfer(_e: &Env, _from: Address, _to: Address, _amount: i128, _token: Address) -> bool {
        true
    }

    pub fn can_create(_e: &Env, _to: Address, _amount: i128, _token: Address) -> bool {
        true
    }

    pub fn transferred(_e: &Env, _from: Address, _to: Address, _amount: i128, _token: Address) {}

    pub fn created(_e: &Env, _to: Address, _amount: i128, _token: Address) {}

    pub fn destroyed(_e: &Env, _from: Address, _amount: i128, _token: Address) {}
}
