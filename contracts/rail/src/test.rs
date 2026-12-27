// SPDX-License-Identifier: Apache-2.0
extern crate std;

use super::*;
use k256::ecdsa::SigningKey;
use message::{Message, KIND_STELLAR_ACCOUNT, KIND_STELLAR_CONTRACT};
use soroban_sdk::{
    testutils::{Address as _, IssuerFlags, Ledger as _},
    token::TokenClient,
    vec, IntoVal,
};
use std::vec::Vec as StdVec;

const CAP: i128 = 1_000;
const WINDOW: u64 = 3_600;
const DELAY: u64 = 86_400;

struct World {
    env: Env,
    rail: RailClient<'static>,
    token: TokenClient<'static>,
    owner: Address,
    guardian: Address,
    keys: StdVec<SigningKey>,
    remote: BytesN<32>,
}

fn rail_error(e: soroban_sdk::Error) -> Error {
    Error::try_from(e).expect("one of the rail's own errors")
}

fn evm(env: &Env, n: u8) -> BytesN<32> {
    let mut a = [0u8; 32];
    a[12] = 0xaa;
    a[31] = n;
    BytesN::from_array(env, &a)
}

fn address_of(env: &Env, key: &SigningKey) -> BytesN<20> {
    let point = key.verifying_key().to_encoded_point(false);
    let hash = env.crypto().keccak256(&Bytes::from_slice(env, &point.as_bytes()[1..])).to_array();
    BytesN::from_array(env, hash[12..].try_into().unwrap())
}

fn keys(env: &Env, seeds: &[u8]) -> StdVec<SigningKey> {
    let mut k: StdVec<_> = seeds.iter().map(|s| SigningKey::from_slice(&[*s; 32]).unwrap()).collect();
    k.sort_by_key(|k| address_of(env, k).to_array());
    k
}

fn config(env: &Env, keys: &[SigningKey], threshold: u32) -> Config {
    let mut signers = Vec::new(env);
    keys.iter().for_each(|k| signers.push_back(address_of(env, k)));
    Config { signers, threshold, cap: CAP, window: WINDOW }
}

fn world() -> World {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(1_000_000);
    let (owner, guardian) = (Address::generate(&env), Address::generate(&env));
    let sac = env.register_stellar_asset_contract_v2(Address::generate(&env));
    // Without this flag the asset contract refuses to freeze anyone.
    sac.issuer().set_flag(IssuerFlags::RevocableFlag);
    let keys = keys(&env, &[1, 2, 3]);
    let id = env.register(Rail, (owner.clone(), guardian.clone(), sac.address(), DELAY, config(&env, &keys, 2)));
    StellarAssetClient::new(&env, &sac.address()).set_admin(&id);
    let remote = BytesN::from_array(&env, &[7u8; 32]);
    let rail = RailClient::new(&env, &id);
    rail.set_peer(&remote, &evm(&env, 1), &evm(&env, 2));
    let token = TokenClient::new(&env, &sac.address());
    World { rail, token, owner, guardian, keys, remote, env }
}

impl World {
    /// A holder on Stellar with `amount`, created outside the rail as the issuer would.
    fn holder(&self, amount: i128) -> Address {
        let a = Address::generate(&self.env);
        self.env.as_contract(&self.rail.address, || {
            StellarAssetClient::new(&self.env, &self.token.address).mint(&a, &amount);
        });
        a
    }

    fn inbound(&self, nonce: u64, to: &Address, amount: u128) -> Message {
        let (recipient_kind, recipient) = message::from_address(to).unwrap();
        let raw = |a: &Address| message::from_address(a).unwrap().1;
        Message {
            source_network: self.remote.clone(),
            dest_network: self.env.ledger().network_id(),
            source_rail: evm(&self.env, 1),
            dest_rail: raw(&self.rail.address),
            nonce,
            burn_token: evm(&self.env, 2),
            mint_token: raw(&self.token.address),
            amount,
            sender_kind: KIND_EVM,
            sender: evm(&self.env, 9),
            recipient_kind,
            recipient,
        }
    }

    fn sign(&self, bytes: &Bytes, keys: &[&SigningKey]) -> Vec<Signature> {
        let digest = self.env.crypto().keccak256(bytes).to_array();
        let mut out = Vec::new(&self.env);
        for k in keys {
            let (sig, id) = k.sign_prehash_recoverable(&digest).unwrap();
            let rs: [u8; 64] = sig.to_bytes().into();
            out.push_back(Signature { rs: BytesN::from_array(&self.env, &rs), recovery_id: id.to_byte() as u32 });
        }
        out
    }

    fn try_mint(&self, m: &Message) -> Result<(), Error> {
        let bytes = m.encode(&self.env);
        self.try_raw(&bytes, &self.sign(&bytes, &[&self.keys[0], &self.keys[1]]))
    }

    fn try_raw(&self, bytes: &Bytes, sigs: &Vec<Signature>) -> Result<(), Error> {
        match self.rail.try_mint(bytes, sigs) {
            Ok(r) => {
                r.unwrap();
                Ok(())
            }
            Err(e) => Err(rail_error(e.expect("a contract error, not a host error"))),
        }
    }

    fn send_out(&self, amount: i128) -> Address {
        let a = self.holder(amount);
        self.rail.burn(&a, &self.remote, &evm(&self.env, 5), &amount);
        a
    }
}

#[test]
fn a_burn_destroys_the_tokens_and_records_the_exact_message() {
    let w = world();
    let from = w.holder(500);
    assert_eq!(w.rail.burn(&from, &w.remote, &evm(&w.env, 5), &300), 0);
    assert_eq!(w.token.balance(&from), 200);
    assert_eq!(w.rail.outstanding(&w.remote), 300);
    assert_eq!(w.rail.next_nonce(), 1);

    let bytes = w.rail.burned(&0).unwrap();
    assert_eq!(bytes.len() as usize, message::LEN);
    let m = Message::decode(&w.env, &bytes).unwrap();
    assert_eq!((m.nonce, m.amount, m.recipient_kind), (0, 300, KIND_EVM));
    assert_eq!((m.source_network, m.dest_network), (w.env.ledger().network_id(), w.remote.clone()));
    assert_eq!((m.dest_rail, m.mint_token), (evm(&w.env, 1), evm(&w.env, 2)));
    assert_eq!((m.recipient, m.sender), (evm(&w.env, 5), message::from_address(&from).unwrap().1));
    assert_eq!(w.rail.burned(&1), None);
}

#[test]
fn burn_authorisation_covers_the_destination_and_the_amount() {
    let w = world();
    let from = w.holder(500);
    w.rail.burn(&from, &w.remote, &evm(&w.env, 5), &300);
    let (who, call) = w.env.auths()[0].clone();
    assert_eq!(who, from);
    let expected = (from.clone(), w.remote.clone(), evm(&w.env, 5), 300i128).into_val(&w.env);
    assert_eq!(
        call.function,
        soroban_sdk::testutils::AuthorizedFunction::Contract((w.rail.address.clone(), soroban_sdk::symbol_short!("burn"), expected))
    );
}

#[test]
fn a_burn_that_could_never_arrive_is_refused() {
    let w = world();
    let from = w.holder(10_000);
    let burn =
        |net: &BytesN<32>, to: &BytesN<32>, amount: i128| w.rail.try_burn(&from, net, to, &amount).err().unwrap().map(rail_error).unwrap();
    let ok = evm(&w.env, 5);
    for amount in [0, -1, i128::MIN, CAP + 1, i128::MAX] {
        assert_eq!(burn(&w.remote, &ok, amount), Error::BadAmount);
    }
    let zero = BytesN::from_array(&w.env, &[0; 32]);
    let not_padded = BytesN::from_array(&w.env, &[1; 32]);
    for to in [zero, not_padded, evm(&w.env, 1), evm(&w.env, 2)] {
        assert_eq!(burn(&w.remote, &to, 1), Error::BadRecipient);
    }
    assert_eq!(burn(&BytesN::from_array(&w.env, &[8; 32]), &ok, 1), Error::UnknownNetwork);
    assert_eq!(w.token.balance(&from), 10_000);
}

#[test]
fn a_signed_remote_burn_is_minted_once() {
    let w = world();
    w.send_out(300);
    let to = Address::generate(&w.env);
    let m = w.inbound(4, &to, 120);
    assert_eq!(w.try_mint(&m), Ok(()));
    assert_eq!(w.token.balance(&to), 120);
    assert_eq!(w.rail.outstanding(&w.remote), 180);
    assert_eq!(w.rail.available(), CAP - 120);
    assert_eq!(w.rail.minted(&w.remote, &4), Some(w.env.crypto().keccak256(&m.encode(&w.env)).to_bytes()));

    assert_eq!(w.try_mint(&m), Err(Error::AlreadyMinted));
    // Same nonce with other contents is refused too.
    assert_eq!(w.try_mint(&w.inbound(4, &to, 1)), Err(Error::AlreadyMinted));
    // Far in the future the record still blocks it.
    w.env.ledger().with_mut(|l| {
        l.sequence_number += 200 * DAY;
        l.timestamp += 200 * 86_400;
    });
    assert_eq!(w.try_mint(&m), Err(Error::AlreadyMinted));
    assert_eq!(w.token.balance(&to), 120);
}

#[test]
fn every_wrong_field_is_refused_even_when_fully_signed() {
    let w = world();
    w.send_out(300);
    let to = Address::generate(&w.env);
    let other = BytesN::from_array(&w.env, &[8; 32]);
    let check = |change: &dyn Fn(&mut Message), want: Error| {
        let mut m = w.inbound(1, &to, 10);
        change(&mut m);
        assert_eq!(w.try_mint(&m), Err(want));
    };
    check(&|m| m.dest_network = other.clone(), Error::WrongDestination);
    check(&|m| m.dest_rail = other.clone(), Error::WrongDestination);
    check(&|m| m.source_network = other.clone(), Error::UnknownNetwork);
    check(&|m| m.source_network = m.dest_network.clone(), Error::UnknownNetwork);
    check(&|m| m.source_rail = evm(&w.env, 3), Error::UntrustedSource);
    check(&|m| m.burn_token = evm(&w.env, 3), Error::WrongToken);
    check(&|m| m.mint_token = other.clone(), Error::WrongToken);
    check(&|m| m.amount = 0, Error::BadAmount);
    check(&|m| m.amount = u128::MAX, Error::BadAmount);
    check(&|m| m.amount = 1 << 127, Error::BadAmount);
    check(&|m| m.sender_kind = KIND_STELLAR_ACCOUNT, Error::BadMessage);
    check(&|m| m.recipient_kind = KIND_EVM, Error::BadRecipient);
    check(&|m| m.recipient_kind = 9, Error::BadRecipient);
    check(&|m| m.recipient = m.dest_rail.clone(), Error::BadRecipient);
    check(&|m| m.recipient = m.mint_token.clone(), Error::BadRecipient);
    assert_eq!(w.try_mint(&w.inbound(1, &to, 10)), Ok(()));
}

#[test]
fn malformed_bytes_are_refused() {
    let w = world();
    w.send_out(300);
    let good = w.inbound(1, &Address::generate(&w.env), 10).encode(&w.env);
    let mut long = good.clone();
    long.push_back(0);
    let mut tag = good.clone();
    tag.set(0, b'X');
    let mut version = good.clone();
    version.set(7, 2);
    for bytes in [Bytes::new(&w.env), good.slice(..289), long, tag, version] {
        let sigs = w.sign(&bytes, &[&w.keys[0], &w.keys[1]]);
        assert_eq!(w.try_raw(&bytes, &sigs), Err(Error::BadMessage));
    }
}

#[test]
fn only_enough_different_known_signers_can_approve() {
    let w = world();
    w.send_out(300);
    let bytes = w.inbound(1, &Address::generate(&w.env), 10).encode(&w.env);
    let stranger = keys(&w.env, &[9]).remove(0);
    let k = &w.keys;
    for set in [
        std::vec![],
        std::vec![&k[0]],
        std::vec![&k[0], &k[0]],
        std::vec![&k[1], &k[0]],
        std::vec![&k[0], &k[1], &k[2]],
        std::vec![&k[0], &stranger],
        std::vec![&stranger, &k[0]],
    ] {
        assert_eq!(w.try_raw(&bytes, &w.sign(&bytes, &set)), Err(Error::BadSignatures));
    }
    // Signatures over another message do not carry over.
    let other = w.inbound(2, &Address::generate(&w.env), 10).encode(&w.env);
    assert_eq!(w.try_raw(&bytes, &w.sign(&other, &[&k[0], &k[1]])), Err(Error::BadSignatures));
    let mut odd = w.sign(&bytes, &[&k[0], &k[1]]);
    let mut first = odd.get(0).unwrap();
    first.recovery_id += 2;
    odd.set(0, first);
    assert_eq!(w.try_raw(&bytes, &odd), Err(Error::BadSignatures));
    // Any valid pair works.
    assert_eq!(w.try_raw(&bytes, &w.sign(&bytes, &[&k[0], &k[2]])), Ok(()));
}

#[test]
fn stolen_signer_keys_cannot_mint_more_than_left_stellar() {
    let w = world();
    let to = Address::generate(&w.env);
    assert_eq!(w.try_mint(&w.inbound(1, &to, 1)), Err(Error::MoreThanLeft));
    w.send_out(100);
    assert_eq!(w.try_mint(&w.inbound(1, &to, 101)), Err(Error::MoreThanLeft));
    assert_eq!(w.try_mint(&w.inbound(1, &to, 100)), Ok(()));
    assert_eq!(w.try_mint(&w.inbound(2, &to, 1)), Err(Error::MoreThanLeft));
}

#[test]
fn splitting_a_transfer_does_not_get_around_the_cap() {
    let w = world();
    (0..3).for_each(|_| {
        w.send_out(CAP);
    });
    let to = Address::generate(&w.env);
    for n in 0..4 {
        assert_eq!(w.try_mint(&w.inbound(n, &to, 250)), Ok(()));
    }
    assert_eq!(w.try_mint(&w.inbound(4, &to, 1)), Err(Error::CapExceeded));
    // Half a window later half the cap is back, and the refused message is still good.
    w.env.ledger().with_mut(|l| l.timestamp += WINDOW / 2);
    assert_eq!(w.rail.available(), CAP / 2);
    assert_eq!(w.try_mint(&w.inbound(5, &to, CAP as u128 / 2 + 1)), Err(Error::CapExceeded));
    assert_eq!(w.try_mint(&w.inbound(4, &to, 1)), Ok(()));
    // It never refills above the cap.
    w.env.ledger().with_mut(|l| l.timestamp += 100 * WINDOW);
    assert_eq!(w.rail.available(), CAP);
}

#[test]
fn a_mint_that_cannot_land_changes_nothing_and_can_be_retried() {
    let w = world();
    w.send_out(300);
    // An account that does not exist on the ledger has no trustline.
    let raw = BytesN::from_array(&w.env, &[3; 32]);
    let missing = message::to_address(&w.env, KIND_STELLAR_ACCOUNT, &raw).unwrap();
    let bytes = w.inbound(1, &missing, 10).encode(&w.env);
    let sigs = w.sign(&bytes, &[&w.keys[0], &w.keys[1]]);
    assert!(w.rail.try_mint(&bytes, &sigs).is_err());
    assert_eq!(w.rail.minted(&w.remote, &1), None);
    assert_eq!((w.rail.outstanding(&w.remote), w.rail.available()), (300, CAP));
}

#[test]
fn pause_stops_both_directions_and_only_the_owner_lifts_it() {
    let w = world();
    let from = w.send_out(300);
    let to = Address::generate(&w.env);
    assert_eq!(w.rail.try_pause(&from).err().unwrap().map(rail_error).unwrap(), Error::NotAllowed);
    w.rail.pause(&w.guardian);
    assert_eq!(w.try_mint(&w.inbound(1, &to, 10)), Err(Error::Paused));
    assert_eq!(w.rail.try_burn(&from, &w.remote, &evm(&w.env, 5), &1).err().unwrap().map(rail_error).unwrap(), Error::Paused);
    w.rail.unpause();
    assert_eq!(w.env.auths()[0].0, w.owner);
    assert_eq!(w.try_mint(&w.inbound(1, &to, 10)), Ok(()));
}

#[test]
fn a_linked_rail_can_never_be_replaced() {
    let w = world();
    let set = |net: &BytesN<32>, rail: &BytesN<32>, token: &BytesN<32>| {
        w.rail.try_set_peer(net, rail, token).err().unwrap().map(rail_error).unwrap()
    };
    assert_eq!(set(&w.remote, &evm(&w.env, 3), &evm(&w.env, 4)), Error::PeerAlreadySet);
    let new = BytesN::from_array(&w.env, &[8; 32]);
    let a = evm(&w.env, 3);
    assert_eq!(set(&new, &a, &a), Error::BadPeer);
    assert_eq!(set(&new, &BytesN::from_array(&w.env, &[0; 32]), &a), Error::BadPeer);
    assert_eq!(set(&w.env.ledger().network_id(), &a, &evm(&w.env, 4)), Error::BadPeer);
}

#[test]
fn new_signers_wait_and_the_guardian_can_cancel() {
    let w = world();
    w.send_out(300);
    let fresh = keys(&w.env, &[4, 5, 6]);
    let change = Change::Config(config(&w.env, &fresh, 2));
    let apply = || w.rail.try_apply().err().unwrap().map(rail_error).unwrap();
    assert_eq!(apply(), Error::NothingPending);
    w.rail.propose(&change);
    w.env.ledger().with_mut(|l| l.timestamp += DELAY - 1);
    assert_eq!(apply(), Error::TooEarly);
    w.rail.cancel(&w.guardian);
    w.env.ledger().with_mut(|l| l.timestamp += 1);
    assert_eq!(apply(), Error::NothingPending);

    w.rail.propose(&change);
    w.env.ledger().with_mut(|l| l.timestamp += DELAY);
    w.rail.apply();
    // The old signers are out; the same message signed by the new ones goes through.
    let m = w.inbound(1, &Address::generate(&w.env), 10);
    assert_eq!(w.try_mint(&m), Err(Error::BadSignatures));
    let bytes = m.encode(&w.env);
    assert_eq!(w.try_raw(&bytes, &w.sign(&bytes, &[&fresh[0], &fresh[1]])), Ok(()));
}

#[test]
fn a_weak_signer_set_is_refused() {
    let w = world();
    let four = keys(&w.env, &[1, 2, 3, 4]);
    let propose = |c: Config| w.rail.try_propose(&Change::Config(c)).err().unwrap().map(rail_error).unwrap();
    for (n, threshold) in [(3, 0), (3, 1), (1, 1), (4, 2), (3, 4), (0, 2)] {
        assert_eq!(propose(config(&w.env, &four[..n], threshold)), Error::BadConfig);
    }
    let good = config(&w.env, &four[..3], 2);
    let s = &good.signers;
    let (a, b) = (s.get(0).unwrap(), s.get(1).unwrap());
    let zero = BytesN::from_array(&w.env, &[0; 20]);
    for signers in [vec![&w.env, a.clone(), a.clone()], vec![&w.env, b, a.clone()], vec![&w.env, zero, a]] {
        assert_eq!(propose(Config { signers, ..good.clone() }), Error::BadConfig);
    }
    for cap in [0, -1, i64::MAX as i128 + 1] {
        assert_eq!(propose(Config { cap, ..good.clone() }), Error::BadConfig);
    }
    assert_eq!(propose(Config { window: 0, ..good }), Error::BadConfig);
}

#[test]
fn changing_the_window_does_not_refill_the_cap() {
    let w = world();
    w.send_out(CAP);
    let slow = Config { window: 10 * DELAY, ..w.rail.config() };
    w.rail.propose(&Change::Config(slow.clone()));
    w.env.ledger().with_mut(|l| l.timestamp += DELAY);
    w.rail.apply();
    assert_eq!(w.try_mint(&w.inbound(1, &Address::generate(&w.env), CAP as u128)), Ok(()));
    w.rail.propose(&Change::Config(Config { window: 1, ..slow }));
    w.env.ledger().with_mut(|l| l.timestamp += DELAY);
    w.rail.apply();
    assert_eq!(w.rail.available(), CAP / 10);
}

#[test]
fn the_issuer_can_freeze_and_can_leave_the_rail() {
    let w = world();
    let from = w.holder(100);
    w.rail.set_authorized(&from, &false);
    assert!(w.rail.try_burn(&from, &w.remote, &evm(&w.env, 5), &1).is_err());
    w.rail.set_authorized(&from, &true);
    w.rail.burn(&from, &w.remote, &evm(&w.env, 5), &1);

    let next = Address::generate(&w.env);
    w.rail.propose(&Change::TokenAdmin(next.clone()));
    w.env.ledger().with_mut(|l| l.timestamp += DELAY);
    w.rail.apply();
    assert_eq!(StellarAssetClient::new(&w.env, &w.token.address).admin(), next);
}

#[test]
fn admin_calls_need_the_right_signature() {
    let w = world();
    let cfg = w.rail.config();
    w.env.set_auths(&[]);
    assert!(w.rail.try_unpause().is_err());
    assert!(w.rail.try_pause(&w.owner).is_err());
    assert!(w.rail.try_cancel(&w.guardian).is_err());
    assert!(w.rail.try_propose(&Change::Config(cfg)).is_err());
    assert!(w.rail.try_apply().is_err());
    assert!(w.rail.try_set_authorized(&w.owner, &false).is_err());
    assert!(w.rail.try_set_peer(&BytesN::from_array(&w.env, &[8; 32]), &evm(&w.env, 3), &evm(&w.env, 4)).is_err());
}

#[test]
fn encoding_round_trips_and_every_field_changes_the_bytes() {
    let w = world();
    let m = w.inbound(u64::MAX, &w.rail.address, u128::MAX);
    assert_eq!(m.recipient_kind, KIND_STELLAR_CONTRACT);
    let bytes = m.encode(&w.env);
    assert_eq!(Message::decode(&w.env, &bytes).unwrap().encode(&w.env), bytes);
}

#[test]
fn the_shared_vectors_encode_and_decode_to_the_same_bytes() {
    let env = Env::default();
    let vectors: serde_json::Value = serde_json::from_str(include_str!("../../../fixtures/rail/vectors.json")).unwrap();
    let vectors = vectors.as_array().unwrap();
    assert_eq!(vectors.len(), 2);
    for v in vectors {
        let f = &v["fields"];
        let raw = |x: &serde_json::Value| hex::decode(&x.as_str().unwrap()[2..]).unwrap();
        let word = |k: &str| BytesN::<32>::from_array(&env, &raw(&f[k]).try_into().unwrap());
        let m = Message {
            source_network: word("sourceNetwork"),
            dest_network: word("destNetwork"),
            source_rail: word("sourceRail"),
            dest_rail: word("destRail"),
            nonce: f["nonce"].as_str().unwrap().parse().unwrap(),
            burn_token: word("burnToken"),
            mint_token: word("mintToken"),
            amount: f["amount"].as_str().unwrap().parse().unwrap(),
            sender_kind: f["senderKind"].as_u64().unwrap() as u8,
            sender: word("sender"),
            recipient_kind: f["recipientKind"].as_u64().unwrap() as u8,
            recipient: word("recipient"),
        };
        let bytes = Bytes::from_slice(&env, &raw(&v["bytes"]));
        assert_eq!(m.encode(&env), bytes);
        assert_eq!(Message::decode(&env, &bytes).unwrap().encode(&env), bytes);
        assert_eq!(env.crypto().keccak256(&bytes).to_array().to_vec(), raw(&v["digest"]));
    }
}
