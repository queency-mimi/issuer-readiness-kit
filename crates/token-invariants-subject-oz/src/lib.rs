// SPDX-License-Identifier: Apache-2.0
//! Test subjects built from OpenZeppelin `stellar-tokens` 0.7.1 (MIT), used as a
//! dependency by exact version, never copied (G-LICENCE). Each contract here is a
//! thin wrapper written for this project: an admin acts as the operator, and the
//! OZ building blocks do the token logic. **DEMO-ONLY: not audited, not for value.**
//!
//! * [`fungible::OzFungible`]: `FungibleToken` + `FungibleBurnable` (INV-018).
//! * [`allowlist::OzAllowList`]: + `FungibleAllowList` (INV-016).
//! * [`blocklist::OzBlockList`]: + `FungibleBlockList` (INV-017).
//! * [`rwa::OzRwa`]: SEP-57 `RWAToken` + `Pausable`, with the stub identity
//!   verifier and compliance contracts in [`stubs`] (INV-019..021).
//!
//! Planted bugs (`bug-oz-*` features) live in the wrappers only, never in OZ
//! code; `scripts/token-invariants/mutants.sh` checks that each one trips its named invariant.

#![no_std]

pub mod allowlist;
pub mod blocklist;
pub mod fungible;
pub mod rwa;
pub mod stubs;

use soroban_sdk::{contracterror, panic_with_error, symbol_short, Address, Env, Symbol};

/// Errors raised by the wrappers themselves (not by OZ).
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum WrapperError {
    /// `operator` is not the admin recorded at construction.
    NotOperator = 900,
}

const ADMIN: Symbol = symbol_short!("admin");

pub(crate) fn set_admin(e: &Env, admin: &Address) {
    e.storage().instance().set(&ADMIN, admin);
}

pub(crate) fn admin(e: &Env) -> Address {
    e.storage().instance().get(&ADMIN).expect("admin set in constructor")
}

/// The operator must be the admin and must authorise the call.
pub(crate) fn only_operator(e: &Env, operator: &Address) {
    operator.require_auth();
    if *operator != admin(e) {
        panic_with_error!(e, WrapperError::NotOperator);
    }
}
