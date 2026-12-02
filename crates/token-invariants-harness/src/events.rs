// SPDX-License-Identifier: Apache-2.0
//! Decoding of contract events (XDR) into a small comparable form, and the
//! SEP-41 event-shape checks (IV-EVT-*).
//!
//! Tolerance rules (SEP-41 v0.5.2): data may be a single value / vec or a map
//! that "may contain additional keys" (IV-EVT-08); implementers may emit
//! additional topics after the defined ones (IV-EVT-10). [`matches`] applies
//! both; the leading symbol and the defined address topics must still match.

use soroban_sdk::{
    testutils::Events as _,
    xdr::{ContractEventBody, ScAddress, ScVal},
    Address, Env,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Data {
    /// Single `i128` (SEP-41 single-value format) or a map whose `amount` key is that value.
    Amount(i128),
    /// `[amount, live_until_ledger]` (vec format) or the equivalent map.
    AmountAndLedger(i128, u32),
    /// No data: void, an empty vec or an empty map (events such as `user_allowed`, `recovery_success`).
    Empty,
    Other(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    /// First topic as text (`transfer`, `mint`, ...); `?` if it is not a symbol.
    pub name: String,
    /// Remaining topics that are addresses, in order.
    pub addrs: Vec<ScAddress>,
    pub data: Data,
    /// Topics beyond the leading symbol that were not addresses (IV-EVT-10 tolerance).
    pub extra_topics: usize,
    /// `to_muxed_id` from map data, as `u64:<n>`, `str:<s>`, `bytes:<len>` or `void`.
    pub to_muxed_id: Option<String>,
    /// `true` when data was in map form.
    pub map_form: bool,
    /// Boolean topics, in order (SEP-57 `address_frozen` carries `is_frozen` as a topic).
    pub flags: Vec<bool>,
}

fn i128_of(v: &ScVal) -> Option<i128> {
    match v {
        ScVal::I128(p) => Some(((p.hi as i128) << 64) | p.lo as i128),
        _ => None,
    }
}

fn muxed_id_of(v: &ScVal) -> String {
    match v {
        ScVal::U64(x) => format!("u64:{x}"),
        ScVal::String(s) => format!("str:{}", s.to_utf8_string_lossy()),
        ScVal::Bytes(b) => format!("bytes:{}", b.len()),
        ScVal::Void => "void".into(),
        other => format!("other:{other:?}"),
    }
}

fn data_of(v: &ScVal) -> (Data, Option<String>, bool) {
    if let Some(a) = i128_of(v) {
        return (Data::Amount(a), None, false);
    }
    match v {
        ScVal::Void => (Data::Empty, None, false),
        ScVal::Vec(Some(items)) if items.is_empty() => (Data::Empty, None, false),
        ScVal::Map(Some(m)) if m.is_empty() => (Data::Empty, None, true),
        ScVal::Vec(Some(items)) => {
            let items: Vec<&ScVal> = items.iter().collect();
            let d = match (items.first().and_then(|x| i128_of(x)), items.get(1)) {
                (Some(a), Some(ScVal::U32(l))) if items.len() == 2 => Data::AmountAndLedger(a, *l),
                _ => Data::Other(format!("{v:?}")),
            };
            (d, None, false)
        }
        ScVal::Map(Some(m)) => {
            let get = |k: &str| m.iter().find(|e| matches!(&e.key, ScVal::Symbol(s) if s.to_utf8_string_lossy() == k)).map(|e| &e.val);
            let mux = get("to_muxed_id").map(muxed_id_of);
            let d = match (get("amount").and_then(i128_of), get("live_until_ledger")) {
                (Some(a), Some(ScVal::U32(l))) => Data::AmountAndLedger(a, *l),
                (Some(a), None) => Data::Amount(a),
                _ => Data::Other(format!("{v:?}")),
            };
            (d, mux, true)
        }
        other => (Data::Other(format!("{other:?}")), None, false),
    }
}

/// Decode an event body (pure; used by [`decode_last`] and the unit tests).
pub fn decode_body(topics: &[ScVal], data: &ScVal) -> Decoded {
    let mut it = topics.iter();
    let name = match it.next() {
        Some(ScVal::Symbol(s)) => s.to_utf8_string_lossy(),
        _ => "?".to_string(),
    };
    let mut addrs = vec![];
    let mut extra = 0;
    let mut flags = vec![];
    for t in it {
        match t {
            ScVal::Address(a) => addrs.push(a.clone()),
            ScVal::Bool(b) => {
                flags.push(*b);
                extra += 1;
            }
            _ => extra += 1,
        }
    }
    let (data, to_muxed_id, map_form) = data_of(data);
    Decoded { name, addrs, data, extra_topics: extra, to_muxed_id, map_form, flags }
}

/// Events emitted by `contract` during the last invocation, decoded.
pub fn decode_last(env: &Env, contract: &Address) -> Vec<Decoded> {
    env.events()
        .all()
        .filter_by_contract(contract)
        .events()
        .iter()
        .map(|e| {
            let ContractEventBody::V0(b) = &e.body;
            let topics: Vec<ScVal> = b.topics.iter().cloned().collect();
            decode_body(&topics, &b.data)
        })
        .collect()
}

pub fn sc(a: &Address) -> ScAddress {
    ScAddress::from(a)
}

/// Expected event for an action (used by IV-EVT-01..05 and 09).
pub fn expected(name: &str, addrs: &[&Address], data: Data) -> Decoded {
    Decoded {
        name: name.to_string(),
        addrs: addrs.iter().map(|a| sc(a)).collect(),
        data,
        extra_topics: 0,
        to_muxed_id: None,
        map_form: false,
        flags: vec![],
    }
}

/// Does `observed` satisfy `want` under the SEP-41 tolerance rules? Same name, the defined
/// address topics first and equal (extra trailing topics allowed, IV-EVT-10), same amount
/// (single, vec or map form, IV-EVT-08), same `to_muxed_id` when one is expected.
pub fn matches(observed: &Decoded, want: &Decoded) -> bool {
    observed.name == want.name
        && observed.addrs.len() >= want.addrs.len()
        && observed.addrs[..want.addrs.len()] == want.addrs[..]
        && observed.data == want.data
        && (want.to_muxed_id.is_none() || observed.to_muxed_id == want.to_muxed_id)
}

/// `observed` is exactly one event matching `want`.
pub fn exactly_one(observed: &[Decoded], want: &Decoded) -> bool {
    observed.len() == 1 && matches(&observed[0], want)
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::xdr::{ContractId, Hash, Int128Parts, ScMapEntry, ScString, ScSymbol};

    fn sym(s: &str) -> ScVal {
        ScVal::Symbol(ScSymbol(s.try_into().unwrap()))
    }
    fn i(x: i128) -> ScVal {
        ScVal::I128(Int128Parts { hi: (x >> 64) as i64, lo: x as u64 })
    }
    fn addr(n: u8) -> ScAddress {
        ScAddress::Contract(ContractId(Hash([n; 32])))
    }
    fn map(entries: Vec<(&str, ScVal)>) -> ScVal {
        ScVal::Map(Some(entries.into_iter().map(|(k, v)| ScMapEntry { key: sym(k), val: v }).collect::<Vec<_>>().try_into().unwrap()))
    }
    fn want(name: &str, addrs: Vec<ScAddress>, data: Data) -> Decoded {
        Decoded { name: name.into(), addrs, data, extra_topics: 0, to_muxed_id: None, map_form: false, flags: vec![] }
    }

    #[test]
    fn decodes_negative_and_large_i128() {
        let big = (1i128 << 100) + 5;
        let p = Int128Parts { hi: (big >> 64) as i64, lo: big as u64 };
        assert_eq!(i128_of(&ScVal::I128(p)), Some(big));
        let neg = -42i128;
        let p = Int128Parts { hi: (neg >> 64) as i64, lo: neg as u64 };
        assert_eq!(i128_of(&ScVal::I128(p)), Some(neg));
    }

    #[test]
    fn events_both_formats_and_extra_keys_accepted() {
        // IV-EVT-08: single value and map (with an unknown extra key) decode to the same amount.
        let w = want("transfer", vec![addr(1), addr(2)], Data::Amount(7));
        let single = decode_body(&[sym("transfer"), ScVal::Address(addr(1)), ScVal::Address(addr(2))], &i(7));
        let m = decode_body(
            &[sym("transfer"), ScVal::Address(addr(1)), ScVal::Address(addr(2))],
            &map(vec![("amount", i(7)), ("to_muxed_id", ScVal::Void), ("memo_extra", ScVal::U32(1))]),
        );
        assert!(matches(&single, &w) && matches(&m, &w));
        assert!(m.map_form && !single.map_form);
        assert_eq!(m.to_muxed_id.as_deref(), Some("void"));
        // approve: vec and map forms.
        let wa = want("approve", vec![addr(1), addr(2)], Data::AmountAndLedger(3, 9));
        let v = decode_body(
            &[sym("approve"), ScVal::Address(addr(1)), ScVal::Address(addr(2))],
            &ScVal::Vec(Some(vec![i(3), ScVal::U32(9)].try_into().unwrap())),
        );
        let mm = decode_body(
            &[sym("approve"), ScVal::Address(addr(1)), ScVal::Address(addr(2))],
            &map(vec![("amount", i(3)), ("live_until_ledger", ScVal::U32(9))]),
        );
        assert!(matches(&v, &wa) && matches(&mm, &wa));
    }

    #[test]
    fn events_extra_trailing_topics_accepted() {
        // IV-EVT-10: the SAC appends the SEP-11 asset string after the defined topics.
        let w = want("mint", vec![addr(1)], Data::Amount(5));
        let asset = ScVal::String(ScString("native".try_into().unwrap()));
        let o = decode_body(&[sym("mint"), ScVal::Address(addr(1)), asset], &i(5));
        assert_eq!(o.extra_topics, 1);
        assert!(matches(&o, &w));
        let o2 = decode_body(&[sym("mint"), ScVal::Address(addr(1)), ScVal::Address(addr(9))], &i(5));
        assert!(matches(&o2, &w), "an extra trailing address topic is also allowed");
    }

    #[test]
    fn events_wrong_leading_topics_rejected() {
        let w = want("transfer", vec![addr(1), addr(2)], Data::Amount(7));
        let wrong_name = decode_body(&[sym("xfer"), ScVal::Address(addr(1)), ScVal::Address(addr(2))], &i(7));
        let swapped = decode_body(&[sym("transfer"), ScVal::Address(addr(2)), ScVal::Address(addr(1))], &i(7));
        let missing_to = decode_body(&[sym("transfer"), ScVal::Address(addr(1))], &i(7));
        let not_symbol = decode_body(&[ScVal::String(ScString("transfer".try_into().unwrap())), ScVal::Address(addr(1))], &i(7));
        for o in [wrong_name, swapped, missing_to, not_symbol] {
            assert!(!matches(&o, &w), "{o:?}");
        }
        // An expected muxed id must be present and equal.
        let mut wm = w.clone();
        wm.to_muxed_id = Some("u64:5".into());
        let plain = decode_body(&[sym("transfer"), ScVal::Address(addr(1)), ScVal::Address(addr(2))], &i(7));
        assert!(!matches(&plain, &wm));
        let with = decode_body(
            &[sym("transfer"), ScVal::Address(addr(1)), ScVal::Address(addr(2))],
            &map(vec![("amount", i(7)), ("to_muxed_id", ScVal::U64(5))]),
        );
        assert!(matches(&with, &wm));
    }
}
