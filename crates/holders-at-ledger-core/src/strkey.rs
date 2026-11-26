// SPDX-License-Identifier: Apache-2.0
//! Minimal StrKey validation (SEP-23): base32 (RFC 4648, no padding), version
//! byte, CRC16-XModem little-endian. Only what a holder list needs.

use crate::error::{ErrorCode, HalError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrKeyKind {
    /// `G...` ed25519 public key (classic account).
    Account,
    /// `C...` contract.
    Contract,
    /// `M...` muxed account (not a valid holder address; rejected by callers).
    Muxed,
    /// `B...` claimable balance id (SEP-23).
    ClaimableBalance,
    /// `L...` liquidity pool id (SEP-23).
    LiquidityPool,
}

fn version_byte(k: StrKeyKind) -> u8 {
    match k {
        StrKeyKind::Account => 6 << 3,
        StrKeyKind::Contract => 2 << 3,
        StrKeyKind::Muxed => 12 << 3,
        StrKeyKind::ClaimableBalance => 1 << 3,
        StrKeyKind::LiquidityPool => 11 << 3,
    }
}

fn payload_len(k: StrKeyKind) -> usize {
    match k {
        StrKeyKind::Account | StrKeyKind::Contract | StrKeyKind::LiquidityPool => 32,
        StrKeyKind::Muxed => 40,
        StrKeyKind::ClaimableBalance => 33,
    }
}

pub fn crc16_xmodem(data: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x1021 } else { crc << 1 };
        }
    }
    crc
}

fn base32_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 5 / 8);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'2'..=b'7' => c - b'2' + 26,
            _ => return None,
        } as u32;
        acc = (acc << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    // Remaining bits must be zero padding (canonical encoding).
    if acc != 0 {
        return None;
    }
    Some(out)
}

/// Decode and validate `s` as `kind`; returns the raw payload (without version/CRC).
pub fn decode(kind: StrKeyKind, s: &str) -> Result<Vec<u8>> {
    let bad = |why: &str| HalError::new(ErrorCode::InvalidAddress, format!("{why}: {s:?}"));
    let raw = base32_decode(s).ok_or_else(|| bad("not base32"))?;
    if raw.len() != 1 + payload_len(kind) + 2 {
        return Err(bad("wrong length"));
    }
    if raw[0] != version_byte(kind) {
        return Err(bad("wrong version byte"));
    }
    let (body, crc) = raw.split_at(raw.len() - 2);
    if crc16_xmodem(body).to_le_bytes() != [crc[0], crc[1]] {
        return Err(bad("bad checksum"));
    }
    Ok(body[1..].to_vec())
}

/// Classify `s` by decoding it as each kind.
pub fn classify(s: &str) -> Result<StrKeyKind> {
    for k in [StrKeyKind::Account, StrKeyKind::Contract, StrKeyKind::ClaimableBalance, StrKeyKind::LiquidityPool, StrKeyKind::Muxed] {
        if decode(k, s).is_ok() {
            return Ok(k);
        }
    }
    Err(HalError::new(ErrorCode::InvalidAddress, format!("not a valid StrKey: {s:?}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Vectors produced by an independent encoder (python, scripts/gen-strkey-vectors.py in TESTING.md).
    const G0: &str = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
    const C0: &str = "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAABSC4";
    const GFF: &str = "GD7777777777777777777777777777777777777777777777777773DB";
    const L: &str = "LAAACAQDAQCQMBYIBEFAWDANBYHRAEISCMKBKFQXDAMRUGY4DUPB6UWD";
    const B: &str = "BAAAAAICAMCAKBQHBAEQUCYMBUHA6EARCIJRIFIWC4MBSGQ3DQOR4H2TOM";
    const M: &str = "MAAACAQDAQCQMBYIBEFAWDANBYHRAEISCMKBKFQXDAMRUGY4DUPB6IBBEIRSIJJGE7KQE";

    #[test]
    fn classifies_known_vectors() {
        assert_eq!(classify(G0).unwrap(), StrKeyKind::Account);
        assert_eq!(classify(C0).unwrap(), StrKeyKind::Contract);
        assert_eq!(classify(GFF).unwrap(), StrKeyKind::Account);
        assert_eq!(classify(L).unwrap(), StrKeyKind::LiquidityPool);
        assert_eq!(classify(B).unwrap(), StrKeyKind::ClaimableBalance);
        assert_eq!(classify(M).unwrap(), StrKeyKind::Muxed);
    }

    #[test]
    fn rejects_corruption() {
        let mut s = G0.to_string();
        s.replace_range(10..11, "B");
        assert!(classify(&s).is_err());
        assert!(classify("").is_err());
        assert!(classify(&G0[..55]).is_err());
        assert!(decode(StrKeyKind::Contract, G0).is_err());
    }
}
