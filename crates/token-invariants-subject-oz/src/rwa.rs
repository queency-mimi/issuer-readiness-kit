// SPDX-License-Identifier: Apache-2.0
//! SEP-57 subject: OZ `RWAToken` + `Pausable` (OZ 0.7.1) with the admin as the
//! only operator, wired to [`crate::stubs`] (INV-019..021). DEMO-ONLY.
//!
//! OZ 0.7.1 has no `batch_*` functions (added in 0.8.0) and no holder `burn`:
//! SEP-57 `burn(user, amount, operator)` replaces SEP-41 `burn(from, amount)`.
//! Planted bugs (`bug-oz-rwa-*`) replace one OZ call with a wrong one.

use soroban_sdk::{contract, contractimpl, Address, Env, MuxedAddress, String};
use stellar_contract_utils::pausable::{self, Pausable};
use stellar_tokens::{
    fungible::{Base, FungibleToken},
    rwa::{RWAStorageKey, RWAToken, RWA},
};

#[contract]
pub struct OzRwa;

#[contractimpl]
impl OzRwa {
    #[allow(clippy::too_many_arguments)]
    pub fn __constructor(
        e: &Env,
        admin: Address,
        decimals: u32,
        name: String,
        symbol: String,
        identity_verifier: Address,
        compliance: Address,
    ) {
        crate::set_admin(e, &admin);
        Base::set_metadata(e, decimals, name, symbol);
        RWA::set_identity_verifier(e, &identity_verifier);
        RWA::set_compliance(e, &compliance);
        RWA::set_onchain_id(e, &admin);
        e.storage().instance().set(&RWAStorageKey::Version, &String::from_str(e, "sik-demo-0.0.0"));
    }
}

#[contractimpl(contracttrait)]
impl FungibleToken for OzRwa {
    type ContractType = RWA;

    fn transfer(e: &Env, from: Address, to: MuxedAddress, amount: i128) {
        #[cfg(any(
            feature = "bug-oz-rwa-frozen-can-receive",
            feature = "bug-oz-rwa-pause-ignored",
            feature = "bug-oz-rwa-ignores-compliance",
            feature = "bug-oz-rwa-skips-identity"
        ))]
        planted_transfer(e, &from, &to.address(), amount);
        #[cfg(not(any(
            feature = "bug-oz-rwa-frozen-can-receive",
            feature = "bug-oz-rwa-pause-ignored",
            feature = "bug-oz-rwa-ignores-compliance",
            feature = "bug-oz-rwa-skips-identity"
        )))]
        RWA::transfer(e, &from, &to.address(), amount);
    }

    fn transfer_from(e: &Env, spender: Address, from: Address, to: Address, amount: i128) {
        #[cfg(feature = "bug-oz-rwa-transfer-from-keeps-allowance")]
        {
            // Planted: validates and moves, but never spends the allowance.
            spender.require_auth();
            RWA::validate_transfer(e, &from, &to, amount);
            Base::update(e, Some(&from), Some(&to), amount);
            stellar_tokens::rwa::compliance::ComplianceClient::new(e, &RWA::compliance(e)).transferred(
                &from,
                &to,
                &amount,
                &e.current_contract_address(),
            );
            stellar_tokens::fungible::emit_transfer(e, &from, &to, None, amount);
        }
        #[cfg(not(feature = "bug-oz-rwa-transfer-from-keeps-allowance"))]
        RWA::transfer_from(e, &spender, &from, &to, amount);
    }

    fn total_supply(e: &Env) -> i128 {
        // Planted `bug-oz-rwa-supply-off`: reports one more unit than exists.
        Base::total_supply(e) + if cfg!(feature = "bug-oz-rwa-supply-off") { 1 } else { 0 }
    }
}

/// A re-implementation of `RWA::transfer` with one check removed (planted bugs only).
#[cfg(any(
    feature = "bug-oz-rwa-frozen-can-receive",
    feature = "bug-oz-rwa-pause-ignored",
    feature = "bug-oz-rwa-ignores-compliance",
    feature = "bug-oz-rwa-skips-identity"
))]
fn planted_transfer(e: &Env, from: &Address, to: &Address, amount: i128) {
    use soroban_sdk::panic_with_error;
    use stellar_tokens::rwa::{compliance::ComplianceClient, IdentityVerifierClient, RWAError};
    from.require_auth();
    #[cfg(not(feature = "bug-oz-rwa-pause-ignored"))]
    if pausable::paused(e) {
        panic_with_error!(e, pausable::PausableError::EnforcedPause);
    }
    let frozen = RWA::is_frozen(e, from);
    #[cfg(not(feature = "bug-oz-rwa-frozen-can-receive"))]
    let frozen = frozen || RWA::is_frozen(e, to);
    if frozen {
        panic_with_error!(e, RWAError::AddressFrozen);
    }
    if RWA::get_free_tokens(e, from) < amount {
        panic_with_error!(e, RWAError::InsufficientFreeTokens);
    }
    let iv = IdentityVerifierClient::new(e, &RWA::identity_verifier(e));
    iv.verify_identity(from);
    #[cfg(not(feature = "bug-oz-rwa-skips-identity"))]
    iv.verify_identity(to);
    let c = ComplianceClient::new(e, &RWA::compliance(e));
    #[cfg(not(feature = "bug-oz-rwa-ignores-compliance"))]
    if !c.can_transfer(from, to, &amount, &e.current_contract_address()) {
        panic_with_error!(e, RWAError::TransferNotCompliant);
    }
    Base::update(e, Some(from), Some(to), amount);
    c.transferred(from, to, &amount, &e.current_contract_address());
    stellar_tokens::fungible::emit_transfer(e, from, to, None, amount);
}

#[contractimpl(contracttrait)]
impl Pausable for OzRwa {
    fn pause(e: &Env, caller: Address) {
        crate::only_operator(e, &caller);
        pausable::pause(e);
    }

    fn unpause(e: &Env, caller: Address) {
        crate::only_operator(e, &caller);
        pausable::unpause(e);
    }
}

#[contractimpl(contracttrait)]
impl RWAToken for OzRwa {
    fn forced_transfer(e: &Env, from: Address, to: Address, amount: i128, operator: Address) {
        crate::only_operator(e, &operator);
        #[cfg(feature = "bug-oz-rwa-forced-keeps-frozen")]
        {
            // Planted: moves tokens without unfreezing the shortfall first.
            Base::update(e, Some(&from), Some(&to), amount);
            stellar_tokens::fungible::emit_transfer(e, &from, &to, None, amount);
        }
        #[cfg(feature = "bug-oz-rwa-forced-mints")]
        {
            // Planted: credits `to` without debiting `from`.
            Base::update(e, None, Some(&to), amount);
            stellar_tokens::fungible::emit_transfer(e, &from, &to, None, amount);
        }
        #[cfg(not(any(feature = "bug-oz-rwa-forced-keeps-frozen", feature = "bug-oz-rwa-forced-mints")))]
        RWA::forced_transfer(e, &from, &to, amount);
    }

    fn mint(e: &Env, to: Address, amount: i128, operator: Address) {
        crate::only_operator(e, &operator);
        #[cfg(feature = "bug-oz-rwa-mint-unverified")]
        Base::mint(e, &to, amount);
        #[cfg(not(feature = "bug-oz-rwa-mint-unverified"))]
        RWA::mint(e, &to, amount);
    }

    fn burn(e: &Env, user_address: Address, amount: i128, operator: Address) {
        crate::only_operator(e, &operator);
        #[cfg(feature = "bug-oz-rwa-burn-silent")]
        Base::update(e, Some(&user_address), None, amount); // Planted: no burn event
        #[cfg(not(feature = "bug-oz-rwa-burn-silent"))]
        RWA::burn(e, &user_address, amount);
    }

    fn recover_balance(e: &Env, old_account: Address, new_account: Address, operator: Address) -> bool {
        crate::only_operator(e, &operator);
        #[cfg(feature = "bug-oz-rwa-recover-silent")]
        {
            // Planted: moves the balance but never signals recovery_success.
            let lost = Base::balance(e, &old_account);
            if lost == 0 {
                return false;
            }
            RWA::forced_transfer(e, &old_account, &new_account, lost);
            true
        }
        #[cfg(not(feature = "bug-oz-rwa-recover-silent"))]
        RWA::recover_balance(e, &old_account, &new_account)
    }

    fn set_address_frozen(e: &Env, user_address: Address, freeze: bool, operator: Address) {
        #[cfg(feature = "bug-oz-rwa-no-operator")]
        let _ = operator;
        #[cfg(not(feature = "bug-oz-rwa-no-operator"))]
        crate::only_operator(e, &operator);
        RWA::set_address_frozen(e, &user_address, freeze);
    }

    fn freeze_partial_tokens(e: &Env, user_address: Address, amount: i128, operator: Address) {
        crate::only_operator(e, &operator);
        #[cfg(feature = "bug-oz-rwa-freeze-unbounded")]
        {
            // Planted: no `frozen <= balance` bound.
            let f = RWA::get_frozen_tokens(e, &user_address) + amount;
            e.storage().persistent().set(&RWAStorageKey::FrozenTokens(user_address.clone()), &f);
            stellar_tokens::rwa::emit_tokens_frozen(e, &user_address, amount);
        }
        #[cfg(not(feature = "bug-oz-rwa-freeze-unbounded"))]
        RWA::freeze_partial_tokens(e, &user_address, amount);
    }

    fn unfreeze_partial_tokens(e: &Env, user_address: Address, amount: i128, operator: Address) {
        crate::only_operator(e, &operator);
        RWA::unfreeze_partial_tokens(e, &user_address, amount);
    }

    fn set_compliance(e: &Env, compliance: Address, operator: Address) {
        crate::only_operator(e, &operator);
        #[cfg(feature = "bug-oz-rwa-setter-silent")]
        e.storage().instance().set(&RWAStorageKey::Compliance, &compliance);
        #[cfg(not(feature = "bug-oz-rwa-setter-silent"))]
        RWA::set_compliance(e, &compliance);
    }

    fn set_identity_verifier(e: &Env, identity_verifier: Address, operator: Address) {
        crate::only_operator(e, &operator);
        RWA::set_identity_verifier(e, &identity_verifier);
    }
}
