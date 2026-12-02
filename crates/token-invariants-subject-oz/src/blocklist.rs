// SPDX-License-Identifier: Apache-2.0
//! OZ fungible + burnable + blocklist (OZ 0.7.1) with the admin as list operator
//! (INV-017). `mint` is admin-only and not blocklist-gated, as in OZ. DEMO-ONLY.
//!
//! Planted bugs (`bug-oz-block-*`) replace one OZ call with a wrong one.

use soroban_sdk::{contract, contractimpl, Address, Env, MuxedAddress, String};
use stellar_tokens::fungible::{
    blocklist::{BlockList, FungibleBlockList},
    burnable::FungibleBurnable,
    Base, FungibleToken,
};

#[contract]
pub struct OzBlockList;

#[contractimpl]
impl OzBlockList {
    pub fn __constructor(e: &Env, admin: Address, decimals: u32, name: String, symbol: String) {
        crate::set_admin(e, &admin);
        Base::set_metadata(e, decimals, name, symbol);
    }

    /// Admin-only mint (not part of SEP-41; not blocklist-gated, as in OZ).
    pub fn mint(e: &Env, to: Address, amount: i128) {
        crate::admin(e).require_auth();
        Base::mint(e, &to, amount);
    }
}

#[contractimpl(contracttrait)]
impl FungibleToken for OzBlockList {
    type ContractType = BlockList;

    fn transfer(e: &Env, from: Address, to: MuxedAddress, amount: i128) {
        #[cfg(feature = "bug-oz-block-ignores-to")]
        {
            // Planted: only the sender is checked.
            if BlockList::blocked(e, &from) {
                soroban_sdk::panic_with_error!(e, stellar_tokens::fungible::FungibleTokenError::UserBlocked);
            }
            Base::transfer(e, &from, &to, amount);
        }
        #[cfg(feature = "bug-oz-block-wrong-code")]
        {
            // Planted: reports the allowlist code (113) instead of 114.
            if BlockList::blocked(e, &from) || BlockList::blocked(e, &to.address()) {
                soroban_sdk::panic_with_error!(e, stellar_tokens::fungible::FungibleTokenError::UserNotAllowed);
            }
            Base::transfer(e, &from, &to, amount);
        }
        #[cfg(not(any(feature = "bug-oz-block-ignores-to", feature = "bug-oz-block-wrong-code")))]
        BlockList::transfer(e, &from, &to, amount);
    }
}

#[contractimpl(contracttrait)]
impl FungibleBurnable for OzBlockList {
    fn burn(e: &Env, from: Address, amount: i128) {
        #[cfg(feature = "bug-oz-block-burn-ungated")]
        Base::burn(e, &from, amount);
        #[cfg(not(feature = "bug-oz-block-burn-ungated"))]
        BlockList::burn(e, &from, amount);
    }
}

#[contractimpl(contracttrait)]
impl FungibleBlockList for OzBlockList {
    fn blocked(e: &Env, account: Address) -> bool {
        // Planted `bug-oz-block-default-blocked`: the view says every address is blocked.
        cfg!(feature = "bug-oz-block-default-blocked") || BlockList::blocked(e, &account)
    }

    fn block_user(e: &Env, user: Address, operator: Address) {
        #[cfg(feature = "bug-oz-block-no-operator")]
        let _ = operator;
        #[cfg(not(feature = "bug-oz-block-no-operator"))]
        crate::only_operator(e, &operator);
        BlockList::block_user(e, &user);
        #[cfg(feature = "bug-oz-block-list-burns")]
        if Base::balance(e, &user) > 0 {
            // Planted: blocking silently destroys one unit.
            Base::update(e, Some(&user), None, 1);
        }
    }

    fn unblock_user(e: &Env, user: Address, operator: Address) {
        crate::only_operator(e, &operator);
        #[cfg(feature = "bug-oz-block-unblock-silent")]
        e.storage().persistent().remove(&stellar_tokens::fungible::blocklist::storage::BlockListStorageKey::Blocked(user.clone()));
        #[cfg(not(feature = "bug-oz-block-unblock-silent"))]
        BlockList::unblock_user(e, &user);
    }
}
