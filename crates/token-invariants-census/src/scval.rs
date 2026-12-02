// SPDX-License-Identifier: Apache-2.0
//! Small helpers over `stellar_xdr` values: numbers, addresses, shape strings.

use stellar_xdr::{AccountId, Limits, PublicKey, ReadXdr, ScAddress, ScMap, ScVal, WriteXdr};

pub fn i128_of(v: &ScVal) -> Option<i128> {
    match v {
        ScVal::I128(p) => Some(((p.hi as i128) << 64) | p.lo as i128),
        ScVal::U128(p) => {
            let u = ((p.hi as u128) << 64) | p.lo as u128;
            i128::try_from(u).ok()
        }
        ScVal::I64(x) => Some(*x as i128),
        ScVal::U64(x) => Some(*x as i128),
        ScVal::U32(x) => Some(*x as i128),
        ScVal::I32(x) => Some(*x as i128),
        _ => None,
    }
}

pub fn symbol_of(v: &ScVal) -> Option<String> {
    match v {
        ScVal::Symbol(s) => Some(s.to_utf8_string_lossy()),
        _ => None,
    }
}

pub fn map_get<'a>(m: &'a ScMap, key: &str) -> Option<&'a ScVal> {
    m.iter().find(|e| symbol_of(&e.key).as_deref() == Some(key)).map(|e| &e.val)
}

/// Address as strkey. Muxed accounts are returned as `M...`; use [`base_holder`] to fold them.
pub fn addr_str(a: &ScAddress) -> String {
    a.to_string()
}

/// Holder identity for balance purposes: muxed accounts fold to their `G...` base.
pub fn base_holder(a: &ScAddress) -> String {
    match a {
        ScAddress::MuxedAccount(m) => AccountId(PublicKey::PublicKeyTypeEd25519(m.ed25519.clone())).to_string(),
        other => other.to_string(),
    }
}

/// One-letter kind of an address: G (account), C (contract), M (muxed), B (claimable balance), L (pool).
pub fn addr_kind(a: &ScAddress) -> &'static str {
    match a {
        ScAddress::Account(_) => "G",
        ScAddress::Contract(_) => "C",
        ScAddress::MuxedAccount(_) => "M",
        ScAddress::ClaimableBalance(_) => "B",
        ScAddress::LiquidityPool(_) => "L",
    }
}

/// Type-level shape of a value: `i128`, `str`, `addr:G`, `vec[i128,u32]`, `map{amount:i128,to_muxed_id:u64}`.
pub fn shape(v: &ScVal) -> String {
    match v {
        ScVal::Bool(_) => "bool".into(),
        ScVal::Void => "void".into(),
        ScVal::Error(_) => "error".into(),
        ScVal::U32(_) => "u32".into(),
        ScVal::I32(_) => "i32".into(),
        ScVal::U64(_) => "u64".into(),
        ScVal::I64(_) => "i64".into(),
        ScVal::Timepoint(_) => "timepoint".into(),
        ScVal::Duration(_) => "duration".into(),
        ScVal::U128(_) => "u128".into(),
        ScVal::I128(_) => "i128".into(),
        ScVal::U256(_) => "u256".into(),
        ScVal::I256(_) => "i256".into(),
        ScVal::Bytes(b) => format!("bytes{}", b.len()),
        ScVal::String(_) => "str".into(),
        ScVal::Symbol(_) => "sym".into(),
        ScVal::Vec(None) => "vec[]".into(),
        ScVal::Vec(Some(items)) => {
            let inner: Vec<String> = items.iter().map(shape).collect();
            format!("vec[{}]", inner.join(","))
        }
        ScVal::Map(None) => "map{}".into(),
        ScVal::Map(Some(m)) => {
            let mut inner: Vec<String> =
                m.iter().map(|e| format!("{}:{}", symbol_of(&e.key).unwrap_or_else(|| shape(&e.key)), shape(&e.val))).collect();
            inner.sort();
            format!("map{{{}}}", inner.join(","))
        }
        ScVal::Address(a) => format!("addr:{}", addr_kind(a)),
        ScVal::ContractInstance(_) => "instance".into(),
        ScVal::LedgerKeyContractInstance => "instance-key".into(),
        ScVal::LedgerKeyNonce(_) => "nonce-key".into(),
        ScVal::ExecutableTag(_) => "executable-tag".into(),
    }
}

pub fn b64<T: WriteXdr>(v: &T) -> String {
    v.to_xdr_base64(Limits::none()).expect("XDR encode")
}

pub fn from_b64<T: ReadXdr>(s: &str) -> Result<T, String> {
    T::from_xdr_base64(s, Limits::none()).map_err(|e| format!("XDR decode: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use stellar_xdr::{Int128Parts, ScMapEntry, ScSymbol};

    fn sym(s: &str) -> ScVal {
        ScVal::Symbol(ScSymbol(s.try_into().unwrap()))
    }

    #[test]
    fn numbers_and_shapes() {
        let big = (1i128 << 100) - 7;
        let v = ScVal::I128(Int128Parts { hi: (big >> 64) as i64, lo: big as u64 });
        assert_eq!(i128_of(&v), Some(big));
        let neg = -5i128;
        assert_eq!(i128_of(&ScVal::I128(Int128Parts { hi: (neg >> 64) as i64, lo: neg as u64 })), Some(-5));
        let m = ScVal::Map(Some(
            vec![ScMapEntry { key: sym("to_muxed_id"), val: ScVal::U64(7) }, ScMapEntry { key: sym("amount"), val: v.clone() }]
                .try_into()
                .unwrap(),
        ));
        assert_eq!(shape(&m), "map{amount:i128,to_muxed_id:u64}");
        let a: ScAddress = "GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN".parse().unwrap();
        assert_eq!(shape(&ScVal::Address(a.clone())), "addr:G");
        assert_eq!(base_holder(&a), "GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN");
    }

    #[test]
    fn muxed_folds_to_base_account() {
        let g = "GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN";
        let AccountId(PublicKey::PublicKeyTypeEd25519(k)) = g.parse::<AccountId>().unwrap();
        let m = ScAddress::MuxedAccount(stellar_xdr::MuxedEd25519Account { id: 42, ed25519: k });
        assert_eq!(addr_kind(&m), "M");
        assert!(addr_str(&m).starts_with('M'));
        // Round trip through the strkey form, then fold to the base account.
        let back: ScAddress = addr_str(&m).parse().unwrap();
        assert_eq!(base_holder(&back), g);
    }
}
