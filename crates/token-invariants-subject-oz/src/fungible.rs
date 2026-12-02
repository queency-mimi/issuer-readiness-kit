// SPDX-License-Identifier: Apache-2.0
//! OZ fungible base + burnable + built-in total supply (OZ 0.7.1), with an
//! admin-only `mint`. The second SEP-41 subject (INV-018). DEMO-ONLY.

use soroban_sdk::{contract, contractimpl, Address, Env, MuxedAddress, String};
use stellar_tokens::fungible::{burnable::FungibleBurnable, Base, FungibleToken};

#[contract]
pub struct OzFungible;

#[contractimpl]
impl OzFungible {
    pub fn __constructor(e: &Env, admin: Address, decimals: u32, name: String, symbol: String) {
        crate::set_admin(e, &admin);
        Base::set_metadata(e, decimals, name, symbol);
    }

    /// Admin-only mint (not part of SEP-41).
    pub fn mint(e: &Env, to: Address, amount: i128) {
        crate::admin(e).require_auth();
        Base::mint(e, &to, amount);
    }
}

#[contractimpl(contracttrait)]
impl FungibleToken for OzFungible {
    type ContractType = Base;
}

#[contractimpl(contracttrait)]
impl FungibleBurnable for OzFungible {}
