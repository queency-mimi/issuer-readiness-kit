// SPDX-License-Identifier: Apache-2.0
//! Both contracts together: the listing's answer follows the certificate.
use sik_demo_listing::{DemoListing, DemoListingClient, Refused, Rules};
use sik_readiness_certificate::{Error, ReadinessCertificate, ReadinessCertificateClient, MAX_VALID_SECS};
use soroban_sdk::testutils::{Address as _, Ledger as _, MockAuth, MockAuthInvoke};
use soroban_sdk::{Address, BytesN, Env, IntoVal};

const DAY: u64 = 86_400;

struct World {
    e: Env,
    certificates: Address,
    reviewer: Address,
    token: Address,
}

impl World {
    fn new() -> Self {
        let e = Env::default();
        e.mock_all_auths();
        e.ledger().set_timestamp(1_800_000_000);
        let certificates = e.register(ReadinessCertificate, ());
        let (reviewer, token) = (Address::generate(&e), Address::generate(&e));
        World { e, certificates, reviewer, token }
    }
    fn certificates(&self) -> ReadinessCertificateClient<'_> {
        ReadinessCertificateClient::new(&self.e, &self.certificates)
    }
    fn market(&self, max_failed: u32) -> DemoListingClient<'_> {
        let rules = Rules { certificates: self.certificates.clone(), reviewer: self.reviewer.clone(), max_failed };
        DemoListingClient::new(&self.e, &self.e.register(DemoListing, (rules,)))
    }
    fn certify(&self, failed: u32, valid_secs: u64) {
        self.certificates().certify(&self.reviewer, &self.token, &self.report(7), &failed, &52, &valid_secs);
    }
    fn report(&self, byte: u8) -> BytesN<32> {
        BytesN::from_array(&self.e, &[byte; 32])
    }
}

#[test]
fn a_token_without_a_certificate_is_refused() {
    let w = World::new();
    let market = w.market(0);
    assert_eq!(market.try_list(&w.token), Err(Ok(Refused::NotCertified)));
    assert!(!market.is_listed(&w.token));
}

#[test]
fn a_certified_token_is_listed_until_the_certificate_expires() {
    let w = World::new();
    let market = w.market(0);
    w.certify(0, DAY);
    market.list(&w.token);
    let expiry = w.e.ledger().timestamp() + DAY;
    w.e.ledger().set_timestamp(expiry - 1);
    assert!(market.is_listed(&w.token));
    w.e.ledger().set_timestamp(expiry);
    assert!(!market.is_listed(&w.token));
    assert_eq!(market.try_list(&w.token), Err(Ok(Refused::Expired)));
}

#[test]
fn revoking_takes_the_token_off_at_once_and_a_new_certificate_puts_it_back() {
    let w = World::new();
    let market = w.market(0);
    w.certify(0, DAY);
    market.list(&w.token);
    w.certificates().revoke(&w.reviewer, &w.token);
    assert!(!market.is_listed(&w.token));
    assert_eq!(market.try_list(&w.token), Err(Ok(Refused::Revoked)));
    w.certify(0, DAY);
    assert!(market.is_listed(&w.token));
}

#[test]
fn the_market_sets_how_many_failures_it_accepts() {
    let w = World::new();
    w.certify(6, DAY);
    assert_eq!(w.market(5).try_list(&w.token), Err(Ok(Refused::TooManyFailures)));
    w.market(6).list(&w.token);
}

#[test]
fn another_reviewers_certificate_does_not_count() {
    let w = World::new();
    let stranger = Address::generate(&w.e);
    w.certificates().certify(&stranger, &w.token, &w.report(7), &0, &0, &DAY);
    assert_eq!(w.market(0).try_list(&w.token), Err(Ok(Refused::NotCertified)));
}

#[test]
fn a_certificate_for_one_token_does_not_cover_another() {
    let w = World::new();
    w.certify(0, DAY);
    assert_eq!(w.market(0).try_list(&Address::generate(&w.e)), Err(Ok(Refused::NotCertified)));
}

#[test]
fn only_the_reviewer_can_sign_or_revoke() {
    let w = World::new();
    w.certify(0, DAY);
    let mallory = Address::generate(&w.e);
    let signed_by_mallory = |fn_name: &'static str, args: soroban_sdk::Vec<soroban_sdk::Val>| {
        w.e.mock_auths(&[MockAuth {
            address: &mallory,
            invoke: &MockAuthInvoke { contract: &w.certificates, fn_name, args, sub_invokes: &[] },
        }]);
    };
    signed_by_mallory("revoke", (&w.reviewer, &w.token).into_val(&w.e));
    assert!(w.certificates().try_revoke(&w.reviewer, &w.token).is_err());
    let args = (&w.reviewer, &w.token, w.report(9), 0u32, 0u32, DAY);
    signed_by_mallory("certify", args.clone().into_val(&w.e));
    assert!(w.certificates().try_certify(&w.reviewer, &w.token, &args.2, &0, &0, &DAY).is_err());
    let kept = w.certificates().get(&w.reviewer, &w.token).unwrap();
    assert_eq!((kept.report, kept.revoked), (w.report(7), false));
}

#[test]
fn validity_must_be_between_one_second_and_the_maximum() {
    let w = World::new();
    let certify = |secs: u64| w.certificates().try_certify(&w.reviewer, &w.token, &w.report(7), &0, &0, &secs);
    assert_eq!(certify(0), Err(Ok(Error::InvalidValidity)));
    assert_eq!(certify(MAX_VALID_SECS + 1), Err(Ok(Error::InvalidValidity)));
    assert!(certify(MAX_VALID_SECS).is_ok());
}

#[test]
fn revoking_what_was_never_certified_fails() {
    let w = World::new();
    assert_eq!(w.certificates().try_revoke(&w.reviewer, &w.token), Err(Ok(Error::NotCertified)));
}
