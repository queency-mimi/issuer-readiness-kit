// SPDX-License-Identifier: Apache-2.0
//! The Stellar side of a burn-and-mint rail for one classic asset. TESTNET ONLY, NOT AUDITED.
//!
//! Stellar is the home chain: the issuer creates supply here, and the rail tracks how much of it has
//! left for each remote chain. Tokens can only come back up to that amount, so even a full set of
//! stolen signer keys cannot mint more on Stellar than previously left it.
//!
//! The contract must be the admin of the asset's Stellar Asset Contract. It has no upgrade function.
#![no_std]

pub mod message;

use message::{Message, KIND_EVM};
use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, token::StellarAssetClient, Address, Bytes,
    BytesN, Env, Vec,
};

const DAY: u32 = 17_280;
const TTL_THRESHOLD: u32 = 30 * DAY;
const TTL_EXTEND: u32 = 120 * DAY;
const MIN_THRESHOLD: u32 = 2;
const MAX_SIGNERS: u32 = 16;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    Paused = 1,
    BadAmount = 2,
    BadRecipient = 3,
    UnknownNetwork = 4,
    PeerAlreadySet = 5,
    BadPeer = 6,
    BadMessage = 7,
    WrongDestination = 8,
    UntrustedSource = 9,
    WrongToken = 10,
    AlreadyMinted = 11,
    BadSignatures = 12,
    CapExceeded = 13,
    MoreThanLeft = 14,
    BadConfig = 15,
    NothingPending = 16,
    TooEarly = 17,
    NotAllowed = 18,
}

/// The settings that can change, and only after the waiting period.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Config {
    /// EVM-style signer addresses, strictly increasing.
    pub signers: Vec<BytesN<20>>,
    pub threshold: u32,
    /// Largest single transfer, and the size of the inbound bucket.
    pub cap: i128,
    /// Seconds for a used-up bucket to refill completely.
    pub window: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Change {
    Config(Config),
    /// Hands the asset's mint right to another address, for example a replacement rail.
    TokenAdmin(Address),
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Pending {
    pub change: Change,
    pub ready_at: u64,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Peer {
    pub rail: BytesN<32>,
    pub token: BytesN<32>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Signature {
    pub rs: BytesN<64>,
    pub recovery_id: u32,
}

#[contracttype]
#[derive(Clone)]
struct Bucket {
    used: i128,
    at: u64,
}

#[contracttype]
#[derive(Clone)]
enum Key {
    Owner,
    Guardian,
    Token,
    Delay,
    Config,
    Pending,
    Paused,
    Nonce,
    Bucket,
    Peer(BytesN<32>),
    /// Amount that left for a network and has not come back.
    Outstanding(BytesN<32>),
    /// Full message of an outbound burn. Kept so a transfer can be completed however long signers were down.
    Burned(u64),
    /// Digest of the message minted for (source network, nonce). Persistent: a lost record would allow a replay.
    Minted(BytesN<32>, u64),
}

#[contractevent]
pub struct Burned {
    #[topic]
    pub nonce: u64,
    #[topic]
    pub from: Address,
    pub message: Bytes,
}

#[contractevent]
pub struct Minted {
    #[topic]
    pub source_network: BytesN<32>,
    #[topic]
    pub nonce: u64,
    #[topic]
    pub to: Address,
    pub amount: i128,
    pub digest: BytesN<32>,
}

#[contractevent]
pub struct PeerSet {
    #[topic]
    pub network: BytesN<32>,
    pub rail: BytesN<32>,
    pub token: BytesN<32>,
}

#[contractevent]
pub struct PausedSet {
    pub paused: bool,
}

#[contractevent]
pub struct Proposed {
    pub change: Change,
    pub ready_at: u64,
}

#[contractevent]
pub struct Applied {
    pub change: Change,
}

#[contractevent]
pub struct Cancelled {}

#[contract]
pub struct Rail;

#[contractimpl]
impl Rail {
    /// `owner` and `guardian` are fixed for the life of the contract, so use multisig accounts whose
    /// own signers can rotate. The guardian can only stop things: pause, and cancel a pending change.
    pub fn __constructor(env: Env, owner: Address, guardian: Address, token: Address, delay: u64, config: Config) {
        if owner == guardian {
            panic_with_error!(&env, Error::BadConfig);
        }
        check_config(&env, &config);
        let s = env.storage().instance();
        s.set(&Key::Owner, &owner);
        s.set(&Key::Guardian, &guardian);
        s.set(&Key::Token, &token);
        s.set(&Key::Delay, &delay);
        s.set(&Key::Config, &config);
        s.set(&Key::Paused, &false);
        s.set(&Key::Nonce, &0u64);
        s.set(&Key::Bucket, &Bucket { used: 0, at: env.ledger().timestamp() });
    }

    // --- users ---

    /// Burns `amount` from `from` and records a message for `dest_network`. Returns the nonce.
    pub fn burn(env: Env, from: Address, dest_network: BytesN<32>, recipient: BytesN<32>, amount: i128) -> u64 {
        from.require_auth();
        live(&env);
        let config: Config = get(&env, &Key::Config);
        // Above the cap a transfer could never be minted on the other side.
        if amount <= 0 || amount > config.cap {
            panic_with_error!(&env, Error::BadAmount);
        }
        let peer = peer(&env, &dest_network);
        if !message::is_evm_address(&recipient) || recipient == peer.rail || recipient == peer.token {
            panic_with_error!(&env, Error::BadRecipient);
        }
        let token: Address = get(&env, &Key::Token);
        let (sender_kind, sender) = parts(&env, &from);
        let nonce: u64 = get(&env, &Key::Nonce);

        let bytes = Message {
            source_network: env.ledger().network_id(),
            dest_network: dest_network.clone(),
            source_rail: parts(&env, &env.current_contract_address()).1,
            dest_rail: peer.rail,
            nonce,
            burn_token: parts(&env, &token).1,
            mint_token: peer.token,
            amount: amount as u128,
            sender_kind,
            sender,
            recipient_kind: KIND_EVM,
            recipient,
        }
        .encode(&env);

        env.storage().instance().set(&Key::Nonce, &(nonce + 1));
        put(&env, &Key::Burned(nonce), &bytes);
        put(&env, &Key::Outstanding(dest_network.clone()), &(outstanding(&env, &dest_network) + amount));
        StellarAssetClient::new(&env, &token).burn(&from, &amount);
        Burned { nonce, from, message: bytes }.publish(&env);
        nonce
    }

    /// Mints what a remote burn paid for. Anyone may submit it; only the signatures matter.
    /// `signatures` holds exactly `threshold` entries, ordered by signer address.
    pub fn mint(env: Env, message: Bytes, signatures: Vec<Signature>) {
        live(&env);
        let m = Message::decode(&env, &message).unwrap_or_else(|| panic_with_error!(&env, Error::BadMessage));
        let here = env.current_contract_address();
        let token: Address = get(&env, &Key::Token);
        if m.dest_network != env.ledger().network_id() || m.dest_rail != parts(&env, &here).1 {
            panic_with_error!(&env, Error::WrongDestination);
        }
        let peer = peer(&env, &m.source_network);
        if m.source_rail != peer.rail {
            panic_with_error!(&env, Error::UntrustedSource);
        }
        if m.burn_token != peer.token || m.mint_token != parts(&env, &token).1 {
            panic_with_error!(&env, Error::WrongToken);
        }
        if m.sender_kind != KIND_EVM || !message::is_evm_address(&m.sender) {
            panic_with_error!(&env, Error::BadMessage);
        }
        let to = message::to_address(&env, m.recipient_kind, &m.recipient)
            .filter(|to| *to != here && *to != token)
            .unwrap_or_else(|| panic_with_error!(&env, Error::BadRecipient));
        let amount = i128::try_from(m.amount).unwrap_or(0);
        if amount <= 0 {
            panic_with_error!(&env, Error::BadAmount);
        }

        let used = Key::Minted(m.source_network.clone(), m.nonce);
        if env.storage().persistent().has(&used) {
            panic_with_error!(&env, Error::AlreadyMinted);
        }
        let config: Config = get(&env, &Key::Config);
        let digest = env.crypto().keccak256(&message);
        check_signatures(&env, &config, &digest, &signatures);

        let left = outstanding(&env, &m.source_network) - amount;
        if left < 0 {
            panic_with_error!(&env, Error::MoreThanLeft);
        }
        take_from_bucket(&env, &config, amount);

        // Everything is recorded before the token is touched. A failed mint (no trustline, frozen
        // holder) reverts all of it, so the same message can be submitted again once that is fixed.
        let digest = digest.to_bytes();
        put(&env, &used, &digest);
        put(&env, &Key::Outstanding(m.source_network.clone()), &left);
        StellarAssetClient::new(&env, &token).mint(&to, &amount);
        Minted { source_network: m.source_network, nonce: m.nonce, to, amount, digest }.publish(&env);
    }

    // --- owner and guardian ---

    /// Links a remote rail and its token. Final: a linked contract can never be swapped for another.
    pub fn set_peer(env: Env, network: BytesN<32>, rail: BytesN<32>, token: BytesN<32>) {
        owner(&env).require_auth();
        if network == env.ledger().network_id() || rail == token || !message::is_evm_address(&rail) || !message::is_evm_address(&token) {
            panic_with_error!(&env, Error::BadPeer);
        }
        let key = Key::Peer(network.clone());
        if env.storage().persistent().has(&key) {
            panic_with_error!(&env, Error::PeerAlreadySet);
        }
        put(&env, &key, &Peer { rail: rail.clone(), token: token.clone() });
        PeerSet { network, rail, token }.publish(&env);
    }

    /// `caller` is the owner or the guardian. Takes effect at once.
    pub fn pause(env: Env, caller: Address) {
        owner_or_guardian(&env, &caller);
        env.storage().instance().set(&Key::Paused, &true);
        PausedSet { paused: true }.publish(&env);
    }

    pub fn unpause(env: Env) {
        owner(&env).require_auth();
        env.storage().instance().set(&Key::Paused, &false);
        PausedSet { paused: false }.publish(&env);
    }

    /// Starts the waiting period for a change. A second proposal replaces the first and restarts it.
    pub fn propose(env: Env, change: Change) {
        owner(&env).require_auth();
        if let Change::Config(config) = &change {
            check_config(&env, config);
        }
        let delay: u64 = get(&env, &Key::Delay);
        let ready_at = env.ledger().timestamp() + delay;
        env.storage().instance().set(&Key::Pending, &Pending { change: change.clone(), ready_at });
        Proposed { change, ready_at }.publish(&env);
    }

    pub fn cancel(env: Env, caller: Address) {
        owner_or_guardian(&env, &caller);
        env.storage().instance().remove(&Key::Pending);
        Cancelled {}.publish(&env);
    }

    pub fn apply(env: Env) {
        owner(&env).require_auth();
        let pending: Pending =
            env.storage().instance().get(&Key::Pending).unwrap_or_else(|| panic_with_error!(&env, Error::NothingPending));
        if env.ledger().timestamp() < pending.ready_at {
            panic_with_error!(&env, Error::TooEarly);
        }
        env.storage().instance().remove(&Key::Pending);
        match &pending.change {
            Change::Config(config) => {
                // Settle the bucket under the old settings so a new window does not refill it early.
                let old: Config = get(&env, &Key::Config);
                let used = bucket_level(&env, &old);
                env.storage().instance().set(&Key::Bucket, &Bucket { used, at: env.ledger().timestamp() });
                env.storage().instance().set(&Key::Config, config);
            }
            Change::TokenAdmin(admin) => {
                let token: Address = get(&env, &Key::Token);
                StellarAssetClient::new(&env, &token).set_admin(admin);
            }
        }
        Applied { change: pending.change }.publish(&env);
    }

    /// Freezes or unfreezes a holder. The rail is the token's admin, so the issuer's freeze goes through it.
    pub fn set_authorized(env: Env, holder: Address, authorized: bool) {
        owner(&env).require_auth();
        let token: Address = get(&env, &Key::Token);
        StellarAssetClient::new(&env, &token).set_authorized(&holder, &authorized);
    }

    // --- views ---

    pub fn owner(env: Env) -> Address {
        owner(&env)
    }

    pub fn guardian(env: Env) -> Address {
        get(&env, &Key::Guardian)
    }

    pub fn token(env: Env) -> Address {
        get(&env, &Key::Token)
    }

    pub fn delay(env: Env) -> u64 {
        get(&env, &Key::Delay)
    }

    pub fn config(env: Env) -> Config {
        get(&env, &Key::Config)
    }

    pub fn pending(env: Env) -> Option<Pending> {
        env.storage().instance().get(&Key::Pending)
    }

    pub fn paused(env: Env) -> bool {
        get(&env, &Key::Paused)
    }

    pub fn next_nonce(env: Env) -> u64 {
        get(&env, &Key::Nonce)
    }

    pub fn peer(env: Env, network: BytesN<32>) -> Option<Peer> {
        env.storage().persistent().get(&Key::Peer(network))
    }

    pub fn outstanding(env: Env, network: BytesN<32>) -> i128 {
        outstanding(&env, &network)
    }

    /// The message recorded for an outbound burn.
    pub fn burned(env: Env, nonce: u64) -> Option<Bytes> {
        env.storage().persistent().get(&Key::Burned(nonce))
    }

    /// The digest minted for an inbound message, if it was minted.
    pub fn minted(env: Env, source_network: BytesN<32>, nonce: u64) -> Option<BytesN<32>> {
        env.storage().persistent().get(&Key::Minted(source_network, nonce))
    }

    /// How much can be minted right now before the cap stops it.
    pub fn available(env: Env) -> i128 {
        let config: Config = get(&env, &Key::Config);
        (config.cap - bucket_level(&env, &config)).max(0)
    }
}

fn get<T: soroban_sdk::TryFromVal<Env, soroban_sdk::Val>>(env: &Env, key: &Key) -> T {
    env.storage().instance().get(key).unwrap()
}

fn put<T: soroban_sdk::IntoVal<Env, soroban_sdk::Val>>(env: &Env, key: &Key, value: &T) {
    let s = env.storage().persistent();
    s.set(key, value);
    s.extend_ttl(key, TTL_THRESHOLD, TTL_EXTEND);
}

fn owner(env: &Env) -> Address {
    get(env, &Key::Owner)
}

fn owner_or_guardian(env: &Env, caller: &Address) {
    caller.require_auth();
    let guardian: Address = get(env, &Key::Guardian);
    if *caller != guardian && *caller != owner(env) {
        panic_with_error!(env, Error::NotAllowed);
    }
}

/// Stops when paused, and keeps the contract itself from being archived while it is in use.
fn live(env: &Env) {
    if get(env, &Key::Paused) {
        panic_with_error!(env, Error::Paused);
    }
    env.storage().instance().extend_ttl(TTL_THRESHOLD, TTL_EXTEND);
}

fn peer(env: &Env, network: &BytesN<32>) -> Peer {
    let key = Key::Peer(network.clone());
    let peer = env.storage().persistent().get(&key).unwrap_or_else(|| panic_with_error!(env, Error::UnknownNetwork));
    env.storage().persistent().extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND);
    peer
}

fn parts(env: &Env, address: &Address) -> (u8, BytesN<32>) {
    message::from_address(address).unwrap_or_else(|| panic_with_error!(env, Error::BadRecipient))
}

fn outstanding(env: &Env, network: &BytesN<32>) -> i128 {
    env.storage().persistent().get(&Key::Outstanding(network.clone())).unwrap_or(0)
}

fn check_config(env: &Env, c: &Config) {
    let n = c.signers.len();
    let sizes_ok = n <= MAX_SIGNERS && c.threshold >= MIN_THRESHOLD && c.threshold <= n && c.threshold * 2 > n;
    // The asset contract holds balances as i64.
    let cap_ok = c.cap > 0 && c.cap <= i64::MAX as i128 && c.window > 0;
    // Strictly increasing from zero also rules out duplicates and the zero address.
    let mut last = BytesN::from_array(env, &[0u8; 20]);
    let mut sorted = true;
    for signer in c.signers.iter() {
        sorted &= signer > last;
        last = signer;
    }
    if !(sizes_ok && cap_ok && sorted) {
        panic_with_error!(env, Error::BadConfig);
    }
}

fn check_signatures(env: &Env, config: &Config, digest: &soroban_sdk::crypto::Hash<32>, signatures: &Vec<Signature>) {
    if signatures.len() != config.threshold {
        panic_with_error!(env, Error::BadSignatures);
    }
    let mut last = BytesN::from_array(env, &[0u8; 20]);
    for s in signatures.iter() {
        if s.recovery_id > 1 {
            panic_with_error!(env, Error::BadSignatures);
        }
        let public_key = env.crypto().secp256k1_recover(digest, &s.rs, s.recovery_id).to_array();
        let hash = env.crypto().keccak256(&Bytes::from_slice(env, &public_key[1..])).to_array();
        let mut raw = [0u8; 20];
        raw.copy_from_slice(&hash[12..]);
        let signer = BytesN::from_array(env, &raw);
        if signer <= last || !config.signers.contains(&signer) {
            panic_with_error!(env, Error::BadSignatures);
        }
        last = signer;
    }
}

/// What is still used of the inbound bucket after refilling at `cap / window` per second.
fn bucket_level(env: &Env, config: &Config) -> i128 {
    let b: Bucket = get(env, &Key::Bucket);
    let elapsed = env.ledger().timestamp().saturating_sub(b.at).min(config.window);
    (b.used - config.cap * elapsed as i128 / config.window as i128).max(0)
}

fn take_from_bucket(env: &Env, config: &Config, amount: i128) {
    let used = bucket_level(env, config) + amount;
    if used > config.cap {
        panic_with_error!(env, Error::CapExceeded);
    }
    env.storage().instance().set(&Key::Bucket, &Bucket { used, at: env.ledger().timestamp() });
}

#[cfg(test)]
mod test;
