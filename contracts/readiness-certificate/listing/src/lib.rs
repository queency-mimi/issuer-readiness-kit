// SPDX-License-Identifier: Apache-2.0
//! DEMO-ONLY market listing. It accepts a token only while a reviewer it trusts has a valid
//! readiness certificate for it, with no more failures than the market allows. **Not audited.
//! Never for value.**
#![no_std]

use soroban_sdk::{contract, contractclient, contracterror, contractimpl, contracttype, symbol_short, Address, Env, Symbol};

const RULES: Symbol = symbol_short!("rules");
const TTL_THRESHOLD: u32 = 17_280 * 29;
const TTL_EXTEND_TO: u32 = 17_280 * 30;

/// Why a token was refused. The codes are the certificate contract's own.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Refused {
    NotCertified = 1,
    Revoked = 2,
    Expired = 3,
    TooManyFailures = 4,
    /// The certificate contract did not answer.
    Unavailable = 10,
}

#[contractclient(name = "CertificateClient")]
pub trait Certificates {
    fn check(e: Env, reviewer: Address, token: Address, max_failed: u32) -> Result<(), Refused>;
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Rules {
    pub certificates: Address,
    pub reviewer: Address,
    pub max_failed: u32,
}

#[contracttype]
enum Key {
    Listed(Address),
}

#[contract]
pub struct DemoListing;

#[contractimpl]
impl DemoListing {
    pub fn __constructor(e: &Env, rules: Rules) {
        e.storage().instance().set(&RULES, &rules);
    }

    pub fn rules(e: &Env) -> Rules {
        e.storage().instance().get(&RULES).expect("rules set in constructor")
    }

    /// Anyone may ask. The certificate decides.
    pub fn list(e: &Env, token: Address) -> Result<(), Refused> {
        certified(e, &token)?;
        let key = Key::Listed(token);
        e.storage().persistent().set(&key, &true);
        e.storage().persistent().extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
        e.storage().instance().extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
        Ok(())
    }

    /// Reads the certificate again, so a revoked or expired one takes the token off at once.
    pub fn is_listed(e: &Env, token: Address) -> bool {
        e.storage().persistent().get(&Key::Listed(token.clone())).unwrap_or(false) && certified(e, &token).is_ok()
    }
}

fn certified(e: &Env, token: &Address) -> Result<(), Refused> {
    let rules = DemoListing::rules(e);
    match CertificateClient::new(e, &rules.certificates).try_check(&rules.reviewer, token, &rules.max_failed) {
        Ok(Ok(())) => Ok(()),
        Err(Ok(refused)) => Err(refused),
        _ => Err(Refused::Unavailable),
    }
}
