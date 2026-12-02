// SPDX-License-Identifier: Apache-2.0
//! OZ fungible + burnable + allowlist (OZ 0.7.1) with the admin as list operator
//! (INV-016). `mint` is admin-only and, as in OZ, not gated by the allowlist
//! (IV-OZA-07 records this). DEMO-ONLY.
//!
//! Planted bugs (`bug-oz-allow-*`) replace one OZ call with a wrong one.

use soroban_sdk::{contract, contractimpl, Address, Env, MuxedAddress, String};
use stellar_tokens::fungible::{
    allowlist::{AllowList, FungibleAllowList},
    burnable::FungibleBurnable,
    Base, FungibleToken,
};

#[contract]
pub struct OzAllowList;

#[contractimpl]
impl OzAllowList {
    pub fn __constructor(e: &Env, admin: Address, decimals: u32, name: String, symbol: String) {
        crate::set_admin(e, &admin);
        Base::set_metadata(e, decimals, name, symbol);
    }

    /// Admin-only mint (not part of SEP-41; not allowlist-gated, as in OZ).
    pub fn mint(e: &Env, to: Address, amount: i128) {
        crate::admin(e).require_auth();
        #[cfg(feature = "bug-oz-allow-mint-gated")]
        if !AllowList::allowed(e, &to) {
            // Planted: gates mint although the subject declares it does not (IV-OZA-07 probe).
            soroban_sdk::panic_with_error!(e, stellar_tokens::fungible::FungibleTokenError::UserNotAllowed);
        }
        Base::mint(e, &to, amount);
    }
}

#[contractimpl(contracttrait)]
impl FungibleToken for OzAllowList {
    type ContractType = AllowList;

    fn transfer(e: &Env, from: Address, to: MuxedAddress, amount: i128) {
        #[cfg(feature = "bug-oz-allow-skips-to")]
        {
            // Planted: only the sender is checked.
            if !AllowList::allowed(e, &from) {
                soroban_sdk::panic_with_error!(e, stellar_tokens::fungible::FungibleTokenError::UserNotAllowed);
            }
            Base::transfer(e, &from, &to, amount);
        }
        #[cfg(feature = "bug-oz-allow-wrong-code")]
        {
            // Planted: reports the blocklist code (114) instead of 113.
            if !AllowList::allowed(e, &from) || !AllowList::allowed(e, &to.address()) {
                soroban_sdk::panic_with_error!(e, stellar_tokens::fungible::FungibleTokenError::UserBlocked);
            }
            Base::transfer(e, &from, &to, amount);
        }
        #[cfg(not(any(feature = "bug-oz-allow-skips-to", feature = "bug-oz-allow-wrong-code")))]
        AllowList::transfer(e, &from, &to, amount);
    }

    fn approve(e: &Env, owner: Address, spender: Address, amount: i128, live_until_ledger: u32) {
        #[cfg(feature = "bug-oz-allow-approve-ungated")]
        Base::approve(e, &owner, &spender, amount, live_until_ledger);
        #[cfg(not(feature = "bug-oz-allow-approve-ungated"))]
        AllowList::approve(e, &owner, &spender, amount, live_until_ledger);
    }
}

#[contractimpl(contracttrait)]
impl FungibleBurnable for OzAllowList {}

#[contractimpl(contracttrait)]
impl FungibleAllowList for OzAllowList {
    fn allowed(e: &Env, account: Address) -> bool {
        // Planted `bug-oz-allow-default-allowed`: the view says every address is allowed.
        cfg!(feature = "bug-oz-allow-default-allowed") || AllowList::allowed(e, &account)
    }

    fn allow_user(e: &Env, user: Address, operator: Address) {
        #[cfg(feature = "bug-oz-allow-no-operator")]
        let _ = operator;
        #[cfg(not(feature = "bug-oz-allow-no-operator"))]
        crate::only_operator(e, &operator);
        #[cfg(feature = "bug-oz-allow-repeat-event")]
        if AllowList::allowed(e, &user) {
            // Planted: emits again although nothing changes.
            stellar_tokens::fungible::allowlist::emit_user_allowed(e, &user);
        }
        AllowList::allow_user(e, &user);
        #[cfg(feature = "bug-oz-allow-list-mints")]
        Base::mint(e, &user, 1);
    }

    fn disallow_user(e: &Env, user: Address, operator: Address) {
        crate::only_operator(e, &operator);
        AllowList::disallow_user(e, &user);
    }
}
