// SPDX-License-Identifier: Apache-2.0
//! Non-negative integer amounts in the asset's base unit (stroops for classic
//! assets and SACs). Serialised as decimal strings; never as JSON numbers,
//! because i128 does not survive IEEE-754 (and Hubble's `balance` column is a
//! FLOAT, see RISKS HAL-R04).

use crate::error::{ErrorCode, HalError, Result};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Amount(pub u128);

impl Amount {
    pub const ZERO: Amount = Amount(0);

    /// Strict parse: `^(0|[1-9][0-9]*)$`, at most 38 digits, fits in i128::MAX.
    pub fn parse(s: &str) -> Result<Amount> {
        let bad = || HalError::new(ErrorCode::InvalidAmount, format!("not a canonical non-negative integer: {s:?}"));
        if s.is_empty() || s.len() > 39 || !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(bad());
        }
        if s.len() > 1 && s.starts_with('0') {
            return Err(bad());
        }
        let v: u128 = s.parse().map_err(|_| bad())?;
        if v > i128::MAX as u128 {
            return Err(bad());
        }
        Ok(Amount(v))
    }

    pub fn checked_add(self, other: Amount) -> Result<Amount> {
        let v = self.0.checked_add(other.0).filter(|v| *v <= i128::MAX as u128);
        v.map(Amount).ok_or_else(|| HalError::new(ErrorCode::InvalidAmount, "amount overflow"))
    }
}

impl std::fmt::Display for Amount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl Serialize for Amount {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(&self.0.to_string())
    }
}

impl<'de> Deserialize<'de> for Amount {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Amount::parse(&s).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_canonical_only() {
        assert_eq!(Amount::parse("0").unwrap(), Amount(0));
        assert_eq!(Amount::parse("9223372036854775807").unwrap().0, i64::MAX as u128);
        for bad in ["", "-1", "01", "1.0", "1e3", " 1", "+1", "0x10"] {
            assert!(Amount::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn overflow_is_an_error() {
        let max = Amount(i128::MAX as u128);
        assert!(max.checked_add(Amount(1)).is_err());
    }
}
