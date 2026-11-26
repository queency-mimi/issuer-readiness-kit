// SPDX-License-Identifier: Apache-2.0
//! Asset identifiers and their canonical string form (SPEC section 3.3).

use crate::error::{ErrorCode, HalError, Result};
use crate::strkey::{self, StrKeyKind};

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AssetId {
    /// XLM. Holders are accounts; balances are stroops.
    Native,
    /// Classic credit asset `CODE:ISSUER` (also covers its SAC; see SPEC 5.2).
    Classic { code: String, issuer: String },
    /// A contract token addressed by `C...` (SAC or SEP-41/SEP-57 contract).
    Contract { contract_id: String },
}

impl AssetId {
    /// Parse `native`, `CODE:G...` or `C...`.
    pub fn parse(s: &str) -> Result<AssetId> {
        if s == "native" {
            return Ok(AssetId::Native);
        }
        if let Some((code, issuer)) = s.split_once(':') {
            let ok_code = (1..=12).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_alphanumeric());
            if !ok_code {
                return Err(HalError::new(ErrorCode::InvalidAsset, format!("asset code must be 1-12 alphanumerics: {code:?}")));
            }
            strkey::decode(StrKeyKind::Account, issuer)?;
            return Ok(AssetId::Classic { code: code.to_string(), issuer: issuer.to_string() });
        }
        strkey::decode(StrKeyKind::Contract, s)
            .map(|_| AssetId::Contract { contract_id: s.to_string() })
            .map_err(|_| HalError::new(ErrorCode::InvalidAsset, format!("expected native, CODE:ISSUER or a C address: {s:?}")))
    }

    /// The canonical string; `parse(canonical()) == self`.
    pub fn canonical(&self) -> String {
        match self {
            AssetId::Native => "native".to_string(),
            AssetId::Classic { code, issuer } => format!("{code}:{issuer}"),
            AssetId::Contract { contract_id } => contract_id.clone(),
        }
    }

    /// Value of `asset.type` in the schema.
    pub fn type_str(&self) -> &'static str {
        match self {
            AssetId::Native => "native",
            AssetId::Classic { .. } => "classic",
            AssetId::Contract { .. } => "contract",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const G0: &str = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
    const C0: &str = "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAABSC4";

    #[test]
    fn round_trips() {
        for s in ["native".to_string(), format!("USDC:{G0}"), C0.to_string()] {
            let a = AssetId::parse(&s).unwrap();
            assert_eq!(a.canonical(), s);
        }
    }

    #[test]
    fn rejects_bad_input() {
        assert!(AssetId::parse("").is_err());
        assert!(AssetId::parse(&format!("TOOLONGASSETCODE:{G0}")).is_err());
        assert!(AssetId::parse("USDC:GBAD").is_err());
        assert!(AssetId::parse(G0).is_err()); // a bare G address is not an asset
    }
}
