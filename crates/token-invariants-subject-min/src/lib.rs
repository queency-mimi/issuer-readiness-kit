// SPDX-License-Identifier: Apache-2.0
//! Minimal SEP-41 token used as the smoke-test subject. Written for this
//! project from the SEP-41 text (stellar-protocol `ecosystem/sep-0041.md`,
//! v0.5.2); no third-party code. DEMO-ONLY: not audited, never deploy with value.
//!
//! Beyond `TokenInterface` it has: `__constructor`, admin `mint`, admin
//! `clawback` (emits only `clawback`, SEP-41 v0.4.1), `total_supply`.
//! Event shapes follow SEP-41: `transfer`/`burn`/`mint` carry a single `i128`
//! (or a map when a muxed id is present), `approve` carries
//! `[amount, live_until_ledger]`.
//!
//! Cargo features `bug-*` plant defects that the invariants must detect (INV-006).
#![no_std]

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, token::TokenInterface, Address, Env,
    MuxedAddress, String,
};

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    InsufficientBalance = 100,
    InsufficientAllowance = 101,
    InvalidLiveUntilLedger = 102,
    LessThanZero = 103,
    MathOverflow = 104,
    AlreadyInitialized = 105,
}

#[contracttype]
enum DataKey {
    Admin,
    Decimals,
    Name,
    Symbol,
    Supply,
    Balance(Address),
    Allowance(Address, Address),
}

#[contracttype]
#[derive(Clone)]
struct AllowanceValue {
    amount: i128,
    live_until_ledger: u32,
}

#[contractevent(data_format = "single-value")]
pub struct Transfer {
    #[topic]
    pub from: Address,
    #[topic]
    pub to: Address,
    pub amount: i128,
}

/// Map-format transfer, used when the destination carries a muxed id. Shares
/// the `transfer` topic symbol (SEP-41 "Transfer Event").
#[contractevent(topics = ["transfer"])]
pub struct MuxedTransfer {
    #[topic]
    pub from: Address,
    #[topic]
    pub to: Address,
    pub to_muxed_id: Option<u64>,
    pub amount: i128,
}

#[contractevent(data_format = "vec")]
pub struct Approve {
    #[topic]
    pub from: Address,
    #[topic]
    pub spender: Address,
    pub amount: i128,
    pub live_until_ledger: u32,
}

#[contractevent(data_format = "single-value")]
pub struct Burn {
    #[topic]
    pub from: Address,
    pub amount: i128,
}

#[contractevent(data_format = "single-value")]
pub struct Clawback {
    #[topic]
    pub from: Address,
    pub amount: i128,
}

/// Emitted only by the `bug-balance-emits` planted defect (a read-only function must not emit).
#[contractevent(data_format = "single-value")]
pub struct Peek {
    #[topic]
    pub id: Address,
    pub amount: i128,
}

#[contractevent(data_format = "single-value")]
pub struct Mint {
    #[topic]
    pub to: Address,
    pub amount: i128,
}

const DAY_IN_LEDGERS: u32 = 17_280;
const BUMP: u32 = 30 * DAY_IN_LEDGERS;
const THRESHOLD: u32 = BUMP - DAY_IN_LEDGERS;

fn bump_instance(e: &Env) {
    e.storage().instance().extend_ttl(THRESHOLD, BUMP);
}

fn non_negative(e: &Env, amount: i128) {
    #[cfg(feature = "bug-negative-amount-accepted")]
    let amount = amount.abs(); // planted defect: negative amounts slip through
    if amount < 0 {
        panic_with_error!(e, Error::LessThanZero);
    }
}

fn read_balance(e: &Env, a: &Address) -> i128 {
    let k = DataKey::Balance(a.clone());
    match e.storage().persistent().get::<_, i128>(&k) {
        Some(v) => {
            e.storage().persistent().extend_ttl(&k, THRESHOLD, BUMP);
            v
        }
        None => 0,
    }
}

fn write_balance(e: &Env, a: &Address, v: i128) {
    let k = DataKey::Balance(a.clone());
    e.storage().persistent().set(&k, &v);
    e.storage().persistent().extend_ttl(&k, THRESHOLD, BUMP);
}

fn debit(e: &Env, a: &Address, amount: i128) {
    let b = read_balance(e, a);
    // planted defect `bug-allows-overdraft`: no balance check (balance can go negative)
    if b < amount && !cfg!(feature = "bug-allows-overdraft") {
        panic_with_error!(e, Error::InsufficientBalance);
    }
    write_balance(e, a, b - amount);
}

fn credit(e: &Env, a: &Address, amount: i128) {
    let b = read_balance(e, a);
    match b.checked_add(amount) {
        Some(v) => write_balance(e, a, v),
        None => panic_with_error!(e, Error::MathOverflow),
    }
}

fn read_allowance(e: &Env, from: &Address, spender: &Address) -> AllowanceValue {
    match e.storage().temporary().get::<_, AllowanceValue>(&DataKey::Allowance(from.clone(), spender.clone())) {
        Some(v) => v,
        None => AllowanceValue { amount: 0, live_until_ledger: 0 },
    }
}

fn spendable_allowance(e: &Env, from: &Address, spender: &Address) -> AllowanceValue {
    let a = read_allowance(e, from, spender);
    // planted defect `bug-allowance-ignores-expiry`: expiry not checked (and the entry lives longer, below)
    if a.live_until_ledger < e.ledger().sequence() && !cfg!(feature = "bug-allowance-ignores-expiry") {
        AllowanceValue { amount: 0, live_until_ledger: a.live_until_ledger }
    } else {
        a
    }
}

fn write_allowance(e: &Env, from: &Address, spender: &Address, v: AllowanceValue) {
    let k = DataKey::Allowance(from.clone(), spender.clone());
    e.storage().temporary().set(&k, &v);
    if v.amount > 0 {
        let live_for = v.live_until_ledger.saturating_sub(e.ledger().sequence());
        #[cfg(feature = "bug-allowance-ignores-expiry")]
        let live_for = live_for + 1_000;
        e.storage().temporary().extend_ttl(&k, live_for, live_for);
    }
}

fn spend_allowance(e: &Env, from: &Address, spender: &Address, amount: i128) {
    let a = spendable_allowance(e, from, spender);
    if a.amount < amount {
        panic_with_error!(e, Error::InsufficientAllowance);
    }
    #[cfg(feature = "bug-zero-spend-clears-allowance")]
    if amount == 0 {
        // planted defect: a zero-amount transfer_from/burn_from wipes the allowance
        write_allowance(e, from, spender, AllowanceValue { amount: 0, live_until_ledger: a.live_until_ledger });
        return;
    }
    #[cfg(feature = "bug-transfer-from-keeps-allowance")]
    let amount = 0; // planted defect: allowance not consumed
    write_allowance(e, from, spender, AllowanceValue { amount: a.amount - amount, live_until_ledger: a.live_until_ledger });
}

fn move_tokens(e: &Env, from: &Address, to: &Address, amount: i128) {
    // planted defect `bug-self-transfer-stale-read`: both balances read before either write,
    // so transfer(a, a, x) credits x on top of the stale balance (mints x).
    #[cfg(feature = "bug-self-transfer-stale-read")]
    let stale_to = read_balance(e, to);
    debit(e, from, amount);
    #[cfg(feature = "bug-self-transfer-stale-read")]
    write_balance(e, to, stale_to + amount);
    #[cfg(not(feature = "bug-self-transfer-stale-read"))]
    credit(e, to, amount);
    #[cfg(feature = "bug-transfer-burns-one")]
    {
        // Planted defect: silently destroys one unit from the sender on every non-zero transfer.
        if amount > 0 {
            let b = read_balance(e, from);
            if b > 0 {
                write_balance(e, from, b - 1);
            }
        }
    }
}

fn supply(e: &Env) -> i128 {
    e.storage().instance().get(&DataKey::Supply).unwrap_or(0)
}

#[contract]
pub struct Token;

#[contractimpl]
impl Token {
    pub fn __constructor(e: Env, admin: Address, decimals: u32, name: String, symbol: String) {
        bump_instance(&e);
        let i = e.storage().instance();
        if i.has(&DataKey::Admin) {
            panic_with_error!(&e, Error::AlreadyInitialized);
        }
        i.set(&DataKey::Admin, &admin);
        i.set(&DataKey::Decimals, &decimals);
        i.set(&DataKey::Name, &name);
        i.set(&DataKey::Symbol, &symbol);
        i.set(&DataKey::Supply, &0i128);
    }

    /// Admin mint. Not part of SEP-41; emits the SEP-41 `mint` event.
    pub fn mint(e: Env, to: Address, amount: i128) {
        let admin: Address = e.storage().instance().get(&DataKey::Admin).unwrap();
        admin.require_auth();
        bump_instance(&e);
        non_negative(&e, amount);
        credit(&e, &to, amount);
        #[cfg(feature = "bug-mint-inexact")]
        credit(&e, &to, 1); // planted defect: balance rises by one more than the amount (supply and event say `amount`)
        let s = supply(&e).checked_add(amount).unwrap_or_else(|| panic_with_error!(&e, Error::MathOverflow));
        e.storage().instance().set(&DataKey::Supply, &s);
        #[cfg(feature = "bug-metadata-mutates")]
        e.storage().instance().set(&DataKey::Symbol, &String::from_str(&e, "MUT")); // planted defect
        #[cfg(not(feature = "bug-mint-no-event"))] // planted defect: mint without event
        Mint { to, amount }.publish(&e);
    }

    /// Admin clawback. Not part of SEP-41 (like `mint`); emits only the SEP-41 `clawback` event.
    pub fn clawback(e: Env, from: Address, amount: i128) {
        let admin: Address = e.storage().instance().get(&DataKey::Admin).unwrap();
        admin.require_auth();
        bump_instance(&e);
        non_negative(&e, amount);
        debit(&e, &from, amount);
        #[cfg(feature = "bug-clawback-inexact")]
        {
            // planted defect: also takes one more unit from the holder when it has any left
            if read_balance(&e, &from) > 0 {
                debit(&e, &from, 1);
            }
        }
        let s = supply(&e) - amount;
        e.storage().instance().set(&DataKey::Supply, &s);
        #[cfg(feature = "bug-clawback-emits-burn")]
        Burn { from: from.clone(), amount }.publish(&e); // planted defect: extra burn event
        Clawback { from, amount }.publish(&e);
    }

    /// Not part of SEP-41 (OZ opt-in extension name). Used by invariants as the supply oracle.
    pub fn total_supply(e: Env) -> i128 {
        supply(&e)
    }
}

#[contractimpl(contracttrait)]
impl TokenInterface for Token {
    fn allowance(env: Env, from: Address, spender: Address) -> i128 {
        spendable_allowance(&env, &from, &spender).amount
    }

    fn approve(env: Env, from: Address, spender: Address, amount: i128, live_until_ledger: u32) {
        from.require_auth();
        bump_instance(&env);
        non_negative(&env, amount);
        // planted defect `bug-approve-past-expiry`: an expiry in the past is accepted
        if amount > 0 && live_until_ledger < env.ledger().sequence() && !cfg!(feature = "bug-approve-past-expiry") {
            panic_with_error!(&env, Error::InvalidLiveUntilLedger);
        }
        #[cfg(feature = "bug-approve-adds")]
        let amount = amount + spendable_allowance(&env, &from, &spender).amount; // planted defect: approve adds
        write_allowance(&env, &from, &spender, AllowanceValue { amount, live_until_ledger });
        #[cfg(feature = "bug-approve-reserves")]
        debit(&env, &from, amount.min(read_balance(&env, &from))); // planted defect: approve reserves (moves) balance
        Approve { from, spender, amount, live_until_ledger }.publish(&env);
    }

    fn balance(env: Env, id: Address) -> i128 {
        let b = read_balance(&env, &id);
        // planted defect `bug-balance-negative-unknown`: an address with no stored balance reads as -1
        #[cfg(feature = "bug-balance-negative-unknown")]
        let b = if env.storage().persistent().has(&DataKey::Balance(id.clone())) { b } else { -1 };
        #[cfg(feature = "bug-balance-emits")]
        Peek { id, amount: b }.publish(&env); // planted defect: a read emits an event
        b
    }

    fn transfer(env: Env, from: Address, to: MuxedAddress, amount: i128) {
        #[cfg(not(feature = "bug-transfer-no-auth"))] // planted defect: no authorisation
        from.require_auth();
        bump_instance(&env);
        non_negative(&env, amount);
        let dest = to.address();
        move_tokens(&env, &from, &dest, amount);
        #[cfg(feature = "bug-transfer-event-wrong-amount")]
        let amount = amount + 1; // planted defect: event reports a different amount
        #[cfg(feature = "bug-muxed-drops-id")]
        let to = MuxedAddress::from(dest.clone()); // planted defect: muxed id dropped from the event
        match to.id() {
            Some(id) => MuxedTransfer { from, to: dest, to_muxed_id: Some(id), amount }.publish(&env),
            None => Transfer { from, to: dest, amount }.publish(&env),
        }
    }

    fn transfer_from(env: Env, spender: Address, from: Address, to: Address, amount: i128) {
        #[cfg(not(feature = "bug-transfer-from-auths-owner"))]
        spender.require_auth();
        #[cfg(feature = "bug-transfer-from-auths-owner")]
        from.require_auth(); // planted defect: asks the owner instead of the spender
        bump_instance(&env);
        non_negative(&env, amount);
        spend_allowance(&env, &from, &spender, amount);
        #[cfg(feature = "bug-transfer-from-overdraft")]
        {
            // planted defect: the balance check is skipped on this path (balance goes negative)
            let b = read_balance(&env, &from);
            write_balance(&env, &from, b - amount);
            credit(&env, &to, amount);
        }
        #[cfg(not(feature = "bug-transfer-from-overdraft"))]
        move_tokens(&env, &from, &to, amount);
        #[cfg(not(feature = "bug-transfer-from-no-event"))] // planted defect: transfer_from emits nothing
        Transfer { from, to, amount }.publish(&env);
    }

    fn burn(env: Env, from: Address, amount: i128) {
        from.require_auth();
        bump_instance(&env);
        non_negative(&env, amount);
        debit(&env, &from, amount);
        #[cfg(feature = "bug-burn-inexact")]
        {
            // planted defect: also takes one more unit from the holder when it has any left (supply and event say `amount`)
            if read_balance(&env, &from) > 0 {
                debit(&env, &from, 1);
            }
        }
        #[cfg(feature = "bug-burn-event-wrong-amount")]
        let event_amount = amount + 1; // planted defect: the burn event reports a different amount
        #[cfg(not(feature = "bug-burn-event-wrong-amount"))]
        let event_amount = amount;
        // planted defect `bug-burn-keeps-supply`: supply not reduced
        let s = supply(&env) - if cfg!(feature = "bug-burn-keeps-supply") { 0 } else { amount };
        env.storage().instance().set(&DataKey::Supply, &s);
        Burn { from, amount: event_amount }.publish(&env);
    }

    fn burn_from(env: Env, spender: Address, from: Address, amount: i128) {
        spender.require_auth();
        bump_instance(&env);
        non_negative(&env, amount);
        #[cfg(not(feature = "bug-burn-from-keeps-allowance"))] // planted defect: allowance not consumed
        spend_allowance(&env, &from, &spender, amount);
        debit(&env, &from, amount);
        let s = supply(&env) - amount;
        env.storage().instance().set(&DataKey::Supply, &s);
        Burn { from, amount }.publish(&env);
    }

    fn decimals(env: Env) -> u32 {
        env.storage().instance().get(&DataKey::Decimals).unwrap()
    }

    fn name(env: Env) -> String {
        env.storage().instance().get(&DataKey::Name).unwrap()
    }

    fn symbol(env: Env) -> String {
        env.storage().instance().get(&DataKey::Symbol).unwrap()
    }
}
