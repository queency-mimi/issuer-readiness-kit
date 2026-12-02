// SPDX-License-Identifier: Apache-2.0
//! SEP-41 event decoding for mainnet events (CAP-67 aware).
//!
//! Rules (SEP-41 v0.5.2, SPEC section 5.1): `transfer [from, to]`, `mint [to]`,
//! `burn [from]`, `clawback [from]`, `approve [from, spender]`; data is a single
//! `i128` (or `[amount, live_until_ledger]` for approve) or a map with an
//! `amount` key and, for transfer/mint, an optional `to_muxed_id`
//! (`u64 | String | BytesN<32>`). Extra topics after the defined ones are
//! allowed (v0.5.2); the Stellar Asset Contract appends the SEP-11 asset string.
//!
//! Shapes that are not SEP-41 v0.5.2 but are seen on chain are classified, not
//! rejected: `mint [admin, to]` and `clawback [admin, from]` (an admin address
//! topic before the holder: the pre-CAP-67 SAC / early soroban-token-sdk shape
//! [I]) still yield a balance delta so the replay check stays meaningful.

use crate::scval::{addr_kind, base_holder, i128_of, map_get, shape, symbol_of};
use stellar_xdr::{ScAddress, ScVal};

/// The SEP-41 event names this module understands.
pub const SEP41_NAMES: [&str; 5] = ["transfer", "mint", "burn", "clawback", "approve"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decoded {
    pub name: String,
    /// `(holder, delta)` pairs, holder folded to its base account (muxed -> G).
    pub deltas: Vec<(String, i128)>,
    /// Counterparties that are not holders with storage (claimable balance `B`, pool `L`).
    pub non_holder_counterparties: Vec<String>,
    pub classification: Class,
    pub muxed: Muxed,
    /// `name [topic shapes] -> data shape`.
    pub shape: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Class {
    /// Matches SEP-41 v0.5.2 exactly (single value / vec / map form, defined topics only).
    Conforming,
    /// Conforming, with extra trailing topics (allowed since v0.5.2), e.g. the SAC asset string.
    ConformingExtraTopics,
    /// Admin address topic before the holder (pre-CAP-67 shape).
    LegacyAdminTopic,
    /// Not decodable as SEP-41: reason.
    Deviation(String),
    /// Not a SEP-41 event name (custom event of the contract).
    NotSep41,
}

impl Class {
    pub fn label(&self) -> String {
        match self {
            Class::Conforming => "conforming".into(),
            Class::ConformingExtraTopics => "conforming-extra-topics".into(),
            Class::LegacyAdminTopic => "legacy-admin-topic".into(),
            Class::Deviation(r) => format!("deviation:{r}"),
            Class::NotSep41 => "not-sep41".into(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Muxed {
    /// Type of `to_muxed_id` when present in map data: `u64`, `str`, `bytes32`, `void`, or other shape.
    pub to_muxed_id: Option<String>,
    /// `to_muxed_id` is the u64 value 0 (cf. stellar-etl#450 fabricated id 0).
    pub zero_id: bool,
    /// A topic carried a muxed (`M...`) address instead of the base address.
    pub muxed_topic: bool,
}

fn addresses(topics: &[ScVal]) -> (Vec<&ScAddress>, usize) {
    let mut out = vec![];
    let mut other = 0;
    for t in topics.iter().skip(1) {
        match t {
            ScVal::Address(a) => out.push(a),
            _ => other += 1,
        }
    }
    (out, other)
}

/// Amount from data: single i128, or map `amount`. `None` if neither.
fn amount_of(data: &ScVal) -> Option<i128> {
    if let ScVal::I128(_) = data {
        return i128_of(data);
    }
    match data {
        ScVal::Map(Some(m)) => map_get(m, "amount").and_then(|v| match v {
            ScVal::I128(_) => i128_of(v),
            _ => None,
        }),
        _ => None,
    }
}

fn muxed_info(data: &ScVal, addrs: &[&ScAddress]) -> Muxed {
    let mut m = Muxed { muxed_topic: addrs.iter().any(|a| addr_kind(a) == "M"), ..Muxed::default() };
    if let ScVal::Map(Some(map)) = data {
        if let Some(v) = map_get(map, "to_muxed_id") {
            m.to_muxed_id = Some(match v {
                ScVal::U64(x) => {
                    m.zero_id = *x == 0;
                    "u64".into()
                }
                ScVal::String(_) => "str".into(),
                ScVal::Bytes(b) if b.len() == 32 => "bytes32".into(),
                ScVal::Void => "void".into(),
                other => shape(other),
            });
        }
    }
    m
}

/// Allowed map keys per event (SEP-41 v0.5.2: the map "may contain additional keys", so extra keys are tolerated).
fn data_ok(name: &str, data: &ScVal) -> bool {
    match name {
        "approve" => match data {
            ScVal::Vec(Some(v)) => v.len() == 2 && matches!(v[0], ScVal::I128(_)) && matches!(v[1], ScVal::U32(_)),
            ScVal::Map(Some(m)) => {
                matches!(map_get(m, "amount"), Some(ScVal::I128(_))) && matches!(map_get(m, "live_until_ledger"), Some(ScVal::U32(_)))
            }
            _ => false,
        },
        _ => amount_of(data).is_some(),
    }
}

/// Decode one contract event. `topics[0]` must be a symbol for SEP-41 names.
pub fn decode(topics: &[ScVal], data: &ScVal) -> Decoded {
    let name = match topics.first() {
        Some(t) => symbol_of(t).unwrap_or_else(|| format!("<{}>", shape(t))),
        None => "<none>".into(),
    };
    let shape_s = format!("{name} [{}] -> {}", topics.iter().skip(1).map(shape).collect::<Vec<_>>().join(","), shape(data));
    let (addrs, non_addr_topics) = addresses(topics);
    let muxed = muxed_info(data, &addrs);
    let mut d = Decoded {
        name: name.clone(),
        deltas: vec![],
        non_holder_counterparties: vec![],
        classification: Class::NotSep41,
        muxed,
        shape: shape_s,
    };
    if !SEP41_NAMES.contains(&name.as_str()) {
        return d;
    }
    // Defined address-topic count per event.
    let defined = match name.as_str() {
        "transfer" | "approve" => 2,
        _ => 1,
    };
    // The address topics must come first, right after the name.
    let leading_addrs = topics.iter().skip(1).take_while(|t| matches!(t, ScVal::Address(_))).count();
    if leading_addrs < defined {
        d.classification = Class::Deviation(format!("expected {defined} address topic(s) after the name, found {leading_addrs}"));
        return d;
    }
    if !data_ok(&name, data) {
        d.classification = Class::Deviation(format!("data shape {}", shape(data)));
        return d;
    }
    let legacy = matches!(name.as_str(), "mint" | "clawback") && leading_addrs >= 2;
    d.classification = if legacy {
        Class::LegacyAdminTopic
    } else if topics.len() - 1 > defined || non_addr_topics > 0 {
        Class::ConformingExtraTopics
    } else {
        Class::Conforming
    };
    if name == "approve" {
        return d;
    }
    let amt = amount_of(data).expect("checked by data_ok");
    let mut push = |a: &ScAddress, delta: i128| match addr_kind(a) {
        "G" | "C" | "M" => d.deltas.push((base_holder(a), delta)),
        _ => d.non_holder_counterparties.push(a.to_string()),
    };
    match (name.as_str(), legacy) {
        ("transfer", _) => {
            push(addrs[0], -amt);
            push(addrs[1], amt);
        }
        ("mint", false) => push(addrs[0], amt),
        ("mint", true) => push(addrs[1], amt),
        ("burn", _) | ("clawback", false) => push(addrs[0], -amt),
        ("clawback", true) => push(addrs[1], -amt),
        _ => {}
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use stellar_xdr::{Int128Parts, ScMapEntry, ScString, ScSymbol};

    fn sym(s: &str) -> ScVal {
        ScVal::Symbol(ScSymbol(s.try_into().unwrap()))
    }
    fn addr(s: &str) -> ScVal {
        ScVal::Address(s.parse().unwrap())
    }
    fn i(x: i128) -> ScVal {
        ScVal::I128(Int128Parts { hi: (x >> 64) as i64, lo: x as u64 })
    }
    const G1: &str = "GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN";
    const G2: &str = "GA7QYNF7SOWQ3GLR2BGMZEHXAVIRZA4KVWLTJJFC7MGXUA74P7UJVSGZ";
    const C1: &str = "CCW67TSZV3SSS2HXMBQ5JFGCKJNXKZM7UQUWUZPUTHXSTZLEO7SJMI75";

    #[test]
    fn sep41_single_value_transfer() {
        let d = decode(&[sym("transfer"), addr(G1), addr(C1)], &i(10));
        assert_eq!(d.classification, Class::Conforming);
        assert_eq!(d.deltas, vec![(G1.to_string(), -10), (C1.to_string(), 10)]);
        assert_eq!(d.shape, "transfer [addr:G,addr:C] -> i128");
    }

    #[test]
    fn sac_transfer_with_asset_topic_and_memo_map() {
        let data = ScVal::Map(Some(
            vec![ScMapEntry { key: sym("amount"), val: i(5) }, ScMapEntry { key: sym("to_muxed_id"), val: ScVal::U64(0) }]
                .try_into()
                .unwrap(),
        ));
        let asset = ScVal::String(ScString("USDC:GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN".try_into().unwrap()));
        let d = decode(&[sym("transfer"), addr(G1), addr(G2), asset], &data);
        assert_eq!(d.classification, Class::ConformingExtraTopics);
        assert_eq!(d.muxed.to_muxed_id.as_deref(), Some("u64"));
        assert!(d.muxed.zero_id);
        assert_eq!(d.deltas[1], (G2.to_string(), 5));
    }

    #[test]
    fn legacy_admin_mint_credits_second_address() {
        let d = decode(&[sym("mint"), addr(G1), addr(G2)], &i(7));
        assert_eq!(d.classification, Class::LegacyAdminTopic);
        assert_eq!(d.deltas, vec![(G2.to_string(), 7)]);
    }

    #[test]
    fn deviations_are_reported_not_replayed() {
        // Burn with the amount in the topic slot (cf. stellar-etl#467 class 4).
        let d = decode(&[sym("burn"), i(9)], &ScVal::Void);
        assert!(matches!(d.classification, Class::Deviation(_)), "{d:?}");
        assert!(d.deltas.is_empty());
        let d = decode(&[sym("transfer"), addr(G1), addr(G2)], &ScVal::Vec(Some(vec![i(1)].try_into().unwrap())));
        assert!(matches!(d.classification, Class::Deviation(_)));
        let d = decode(&[sym("swap"), addr(G1)], &i(1));
        assert_eq!(d.classification, Class::NotSep41);
    }

    #[test]
    fn approve_vec_and_map_accepted() {
        let v = ScVal::Vec(Some(vec![i(3), ScVal::U32(100)].try_into().unwrap()));
        assert_eq!(decode(&[sym("approve"), addr(G1), addr(G2)], &v).classification, Class::Conforming);
        let m = ScVal::Map(Some(
            vec![ScMapEntry { key: sym("amount"), val: i(3) }, ScMapEntry { key: sym("live_until_ledger"), val: ScVal::U32(9) }]
                .try_into()
                .unwrap(),
        ));
        assert_eq!(decode(&[sym("approve"), addr(G1), addr(G2)], &m).classification, Class::Conforming);
    }
}
