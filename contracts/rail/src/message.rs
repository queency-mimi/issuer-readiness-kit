// SPDX-License-Identifier: Apache-2.0
//! The one message both chains sign and check. Every field has a fixed width, so two different
//! messages can never share the same bytes. Layout is specified in docs/rail/README.md and must stay
//! byte-identical to `RailMessage.sol` and `packages/rail/src/message.ts` (shared vectors in fixtures/rail/).

use soroban_sdk::{address_payload::AddressPayload, Address, Bytes, BytesN, Env};

pub const LEN: usize = 290;
pub const TAG: [u8; 4] = *b"IRKM";
pub const VERSION: u32 = 1;

pub const KIND_STELLAR_ACCOUNT: u8 = 0;
pub const KIND_STELLAR_CONTRACT: u8 = 1;
pub const KIND_EVM: u8 = 2;

pub struct Message {
    pub source_network: BytesN<32>,
    pub dest_network: BytesN<32>,
    pub source_rail: BytesN<32>,
    pub dest_rail: BytesN<32>,
    pub nonce: u64,
    pub burn_token: BytesN<32>,
    pub mint_token: BytesN<32>,
    pub amount: u128,
    pub sender_kind: u8,
    pub sender: BytesN<32>,
    pub recipient_kind: u8,
    pub recipient: BytesN<32>,
}

impl Message {
    pub fn encode(&self, env: &Env) -> Bytes {
        let mut b = Bytes::new(env);
        b.extend_from_array(&TAG);
        b.extend_from_array(&VERSION.to_be_bytes());
        b.extend_from_array(&self.source_network.to_array());
        b.extend_from_array(&self.dest_network.to_array());
        b.extend_from_array(&self.source_rail.to_array());
        b.extend_from_array(&self.dest_rail.to_array());
        b.extend_from_array(&self.nonce.to_be_bytes());
        b.extend_from_array(&self.burn_token.to_array());
        b.extend_from_array(&self.mint_token.to_array());
        b.extend_from_array(&self.amount.to_be_bytes());
        b.push_back(self.sender_kind);
        b.extend_from_array(&self.sender.to_array());
        b.push_back(self.recipient_kind);
        b.extend_from_array(&self.recipient.to_array());
        b
    }

    /// `None` for a wrong length, tag or version. Field values are the caller's to check.
    pub fn decode(env: &Env, bytes: &Bytes) -> Option<Message> {
        if bytes.len() as usize != LEN {
            return None;
        }
        let mut raw = [0u8; LEN];
        bytes.copy_into_slice(&mut raw);
        if raw[0..4] != TAG || u32::from_be_bytes(take(&raw, 4)) != VERSION {
            return None;
        }
        let word = |at: usize| BytesN::from_array(env, &take::<32>(&raw, at));
        Some(Message {
            source_network: word(8),
            dest_network: word(40),
            source_rail: word(72),
            dest_rail: word(104),
            nonce: u64::from_be_bytes(take(&raw, 136)),
            burn_token: word(144),
            mint_token: word(176),
            amount: u128::from_be_bytes(take(&raw, 208)),
            sender_kind: raw[224],
            sender: word(225),
            recipient_kind: raw[257],
            recipient: word(258),
        })
    }
}

fn take<const N: usize>(raw: &[u8; LEN], at: usize) -> [u8; N] {
    let mut out = [0u8; N];
    out.copy_from_slice(&raw[at..at + N]);
    out
}

/// `None` for an address kind the message format does not carry.
pub fn from_address(address: &Address) -> Option<(u8, BytesN<32>)> {
    match AddressPayload::from_address(address)? {
        AddressPayload::AccountIdPublicKeyEd25519(key) => Some((KIND_STELLAR_ACCOUNT, key)),
        AddressPayload::ContractIdHash(hash) => Some((KIND_STELLAR_CONTRACT, hash)),
    }
}

/// `None` unless `kind` is one of the two Stellar kinds.
pub fn to_address(env: &Env, kind: u8, raw: &BytesN<32>) -> Option<Address> {
    let payload = match kind {
        KIND_STELLAR_ACCOUNT => AddressPayload::AccountIdPublicKeyEd25519(raw.clone()),
        KIND_STELLAR_CONTRACT => AddressPayload::ContractIdHash(raw.clone()),
        _ => return None,
    };
    Some(payload.to_address(env))
}

/// A non-zero 20-byte address, left-padded to 32 bytes.
pub fn is_evm_address(raw: &BytesN<32>) -> bool {
    let a = raw.to_array();
    a[..12].iter().all(|b| *b == 0) && a[12..].iter().any(|b| *b != 0)
}
