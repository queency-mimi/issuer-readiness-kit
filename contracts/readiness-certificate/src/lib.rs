// SPDX-License-Identifier: Apache-2.0
//! Readiness certificates: a reviewer puts their name to one exact readiness report for a token,
//! until a date. Other contracts call `check` before they accept the token.
//!
//! A certificate says who signed which report. It does not say the report is right, and it is not
//! an audit or an approval by any regulator or depository. Whoever relies on it chooses the
//! reviewers they trust: anyone can issue one under their own address. **Not audited. Testnet only.**
#![no_std]

use soroban_sdk::{contract, contracterror, contractevent, contractimpl, contracttype, Address, BytesN, Env};

/// Longest validity: a report describes a token at one moment, so it must be renewed.
pub const MAX_VALID_SECS: u64 = 90 * 24 * 60 * 60;
// Kept in storage past the longest validity (ledgers of about 5 seconds), so an old
// certificate reads as expired rather than missing.
const TTL_EXTEND_TO: u32 = 17_280 * 120;
const TTL_THRESHOLD: u32 = 17_280 * 119;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    /// This reviewer has not certified this token.
    NotCertified = 1,
    Revoked = 2,
    Expired = 3,
    /// The report has more failures than the caller accepts.
    TooManyFailures = 4,
    /// Validity is zero or longer than `MAX_VALID_SECS`.
    InvalidValidity = 5,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Certificate {
    /// The report's own SHA-256 seal (`packHash`).
    pub report: BytesN<32>,
    /// Lines of the report that failed.
    pub failed: u32,
    /// Lines the report could not check.
    pub not_checked: u32,
    pub issued_at: u64,
    pub expires_at: u64,
    pub revoked: bool,
}

#[contracttype]
#[derive(Clone)]
pub enum Key {
    Certificate(Address, Address),
}

#[contractevent]
pub struct Certified {
    #[topic]
    pub token: Address,
    #[topic]
    pub reviewer: Address,
    pub report: BytesN<32>,
    pub expires_at: u64,
}

#[contractevent]
pub struct Revoked {
    #[topic]
    pub token: Address,
    #[topic]
    pub reviewer: Address,
}

#[contract]
pub struct ReadinessCertificate;

#[contractimpl]
impl ReadinessCertificate {
    /// The reviewer signs one exact report for a token. Replaces their earlier certificate for it.
    pub fn certify(
        e: &Env,
        reviewer: Address,
        token: Address,
        report: BytesN<32>,
        failed: u32,
        not_checked: u32,
        valid_secs: u64,
    ) -> Result<Certificate, Error> {
        reviewer.require_auth();
        if valid_secs == 0 || valid_secs > MAX_VALID_SECS {
            return Err(Error::InvalidValidity);
        }
        let issued_at = e.ledger().timestamp();
        let certificate =
            Certificate { report: report.clone(), failed, not_checked, issued_at, expires_at: issued_at + valid_secs, revoked: false };
        store(e, &reviewer, &token, &certificate);
        Certified { token, reviewer, report, expires_at: certificate.expires_at }.publish(e);
        Ok(certificate)
    }

    /// The reviewer takes back their certificate. Nobody else can.
    pub fn revoke(e: &Env, reviewer: Address, token: Address) -> Result<(), Error> {
        reviewer.require_auth();
        let mut certificate = Self::get(e, reviewer.clone(), token.clone()).ok_or(Error::NotCertified)?;
        certificate.revoked = true;
        store(e, &reviewer, &token, &certificate);
        Revoked { token, reviewer }.publish(e);
        Ok(())
    }

    pub fn get(e: &Env, reviewer: Address, token: Address) -> Option<Certificate> {
        e.storage().persistent().get(&Key::Certificate(reviewer, token))
    }

    /// Fails unless this reviewer's certificate for the token is in force and its report has at
    /// most `max_failed` failures.
    pub fn check(e: &Env, reviewer: Address, token: Address, max_failed: u32) -> Result<(), Error> {
        let certificate = Self::get(e, reviewer, token).ok_or(Error::NotCertified)?;
        if certificate.revoked {
            return Err(Error::Revoked);
        }
        if e.ledger().timestamp() >= certificate.expires_at {
            return Err(Error::Expired);
        }
        if certificate.failed > max_failed {
            return Err(Error::TooManyFailures);
        }
        Ok(())
    }
}

fn store(e: &Env, reviewer: &Address, token: &Address, certificate: &Certificate) {
    let key = Key::Certificate(reviewer.clone(), token.clone());
    e.storage().persistent().set(&key, certificate);
    e.storage().persistent().extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
    e.storage().instance().extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
}
