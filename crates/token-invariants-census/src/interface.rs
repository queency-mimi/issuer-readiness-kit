// SPDX-License-Identifier: Apache-2.0
//! Contract-spec checks against SEP-41 v0.5.2 and SEP-57 v0.4.0 (SPEC 5.1, 5.2).
//!
//! Input is the contract's own `contractspecv0` (what `stellar contract info
//! interface` prints), so this checks the *declared* interface, not behaviour.

use serde::Serialize;
use stellar_xdr::{ScSpecEntry, ScSpecFunctionV0, ScSpecTypeDef};

/// (function name, [(param name, type)], output type or `None` for no return).
pub type FnSig = (&'static str, &'static [(&'static str, &'static str)], Option<&'static str>);

/// SEP-41 v0.5.2 functions.
pub const SEP41: &[FnSig] = &[
    ("allowance", &[("from", "address"), ("spender", "address")], Some("i128")),
    ("approve", &[("from", "address"), ("spender", "address"), ("amount", "i128"), ("live_until_ledger", "u32")], None),
    ("balance", &[("id", "address")], Some("i128")),
    ("transfer", &[("from", "address"), ("to", "muxed_address"), ("amount", "i128")], None),
    ("transfer_from", &[("spender", "address"), ("from", "address"), ("to", "address"), ("amount", "i128")], None),
    ("burn", &[("from", "address"), ("amount", "i128")], None),
    ("burn_from", &[("spender", "address"), ("from", "address"), ("amount", "i128")], None),
    ("decimals", &[], Some("u32")),
    ("name", &[], Some("string")),
    ("symbol", &[], Some("string")),
];

/// SEP-57 v0.4.0 functions beyond SEP-41, with arity (SPEC 5.2). `burn` is listed
/// with its SEP-57 arity (3: user, amount, operator), which differs from SEP-41's.
pub const SEP57: &[(&str, usize)] = &[
    ("total_supply", 0),
    ("forced_transfer", 4),
    ("mint", 3),
    ("recover_balance", 3),
    ("set_address_frozen", 3),
    ("freeze_partial_tokens", 3),
    ("unfreeze_partial_tokens", 3),
    ("is_frozen", 1),
    ("get_frozen_tokens", 1),
    ("version", 0),
    ("onchain_id", 0),
    ("set_compliance", 2),
    ("set_identity_verifier", 2),
    ("compliance", 0),
    ("identity_verifier", 0),
    ("pause", 1),
    ("unpause", 1),
];

/// Functions whose presence signals an attempt at SEP-57 (not plain SEP-41 extras like `mint`).
const SEP57_MARKERS: &[&str] = &[
    "forced_transfer",
    "recover_balance",
    "set_address_frozen",
    "freeze_partial_tokens",
    "unfreeze_partial_tokens",
    "get_frozen_tokens",
    "set_compliance",
    "set_identity_verifier",
    "identity_verifier",
    "onchain_id",
];

pub fn type_name(t: &ScSpecTypeDef) -> String {
    match t {
        ScSpecTypeDef::Val => "val".into(),
        ScSpecTypeDef::Bool => "bool".into(),
        ScSpecTypeDef::Void => "void".into(),
        ScSpecTypeDef::Error => "error".into(),
        ScSpecTypeDef::U32 => "u32".into(),
        ScSpecTypeDef::I32 => "i32".into(),
        ScSpecTypeDef::U64 => "u64".into(),
        ScSpecTypeDef::I64 => "i64".into(),
        ScSpecTypeDef::Timepoint => "timepoint".into(),
        ScSpecTypeDef::Duration => "duration".into(),
        ScSpecTypeDef::U128 => "u128".into(),
        ScSpecTypeDef::I128 => "i128".into(),
        ScSpecTypeDef::U256 => "u256".into(),
        ScSpecTypeDef::I256 => "i256".into(),
        ScSpecTypeDef::Bytes => "bytes".into(),
        ScSpecTypeDef::String => "string".into(),
        ScSpecTypeDef::Symbol => "symbol".into(),
        ScSpecTypeDef::Address => "address".into(),
        ScSpecTypeDef::MuxedAddress => "muxed_address".into(),
        ScSpecTypeDef::Option(o) => format!("option<{}>", type_name(&o.value_type)),
        ScSpecTypeDef::Result(r) => format!("result<{},{}>", type_name(&r.ok_type), type_name(&r.error_type)),
        ScSpecTypeDef::Vec(v) => format!("vec<{}>", type_name(&v.element_type)),
        ScSpecTypeDef::Map(m) => format!("map<{},{}>", type_name(&m.key_type), type_name(&m.value_type)),
        ScSpecTypeDef::Tuple(t) => format!("tuple<{}>", t.value_types.iter().map(type_name).collect::<Vec<_>>().join(",")),
        ScSpecTypeDef::BytesN(b) => format!("bytesn<{}>", b.n),
        ScSpecTypeDef::Udt(u) => format!("udt:{}", u.name.to_utf8_string_lossy()),
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct InterfaceReport {
    pub functions_declared: usize,
    pub sep41_missing: Vec<String>,
    /// Type deviations (input/output types differ from SEP-41): `fn: detail`.
    pub sep41_type_deviations: Vec<String>,
    /// Parameter-name differences only (types match): informational.
    pub sep41_param_name_differences: Vec<String>,
    /// `transfer(to)` type: `muxed_address` (SEP-41 v0.5.x) or `address` (earlier interface).
    pub transfer_to_type: Option<String>,
    pub has_total_supply: bool,
    pub has_mint: bool,
    pub has_clawback: bool,
    /// SEP-57 markers present (see `SEP57_MARKERS`).
    pub sep57_markers: Vec<String>,
    /// `true` when >= 3 SEP-57 markers are declared.
    pub sep57_claimed: bool,
    pub sep57_missing: Vec<String>,
    pub sep57_arity_deviations: Vec<String>,
}

fn functions(spec: &[ScSpecEntry]) -> Vec<&ScSpecFunctionV0> {
    spec.iter()
        .filter_map(|e| match e {
            ScSpecEntry::FunctionV0(f) => Some(f),
            _ => None,
        })
        .collect()
}

/// Output type, with `Result<T, E>` unwrapped to `T` (contracts may declare fallible functions).
fn out_type(f: &ScSpecFunctionV0) -> Option<String> {
    f.outputs.first().map(|t| match t {
        ScSpecTypeDef::Result(r) => type_name(&r.ok_type),
        other => type_name(other),
    })
}

pub fn check(spec: &[ScSpecEntry]) -> InterfaceReport {
    let fns = functions(spec);
    let find = |n: &str| fns.iter().find(|f| f.name.to_utf8_string_lossy() == n).copied();
    let mut r = InterfaceReport { functions_declared: fns.len(), ..InterfaceReport::default() };
    for (name, params, out) in SEP41 {
        let Some(f) = find(name) else {
            r.sep41_missing.push(name.to_string());
            continue;
        };
        let got: Vec<(String, String)> = f.inputs.iter().map(|i| (i.name.to_utf8_string_lossy(), type_name(&i.type_))).collect();
        if *name == "transfer" {
            r.transfer_to_type = got.get(1).map(|(_, t)| t.clone());
        }
        let want_types: Vec<&str> = params.iter().map(|(_, t)| *t).collect();
        let got_types: Vec<&str> = got.iter().map(|(_, t)| t.as_str()).collect();
        if got_types != want_types {
            r.sep41_type_deviations.push(format!("{name}: inputs ({}) expected ({})", got_types.join(", "), want_types.join(", ")));
        } else {
            let want_names: Vec<&str> = params.iter().map(|(n, _)| *n).collect();
            let got_names: Vec<&str> = got.iter().map(|(n, _)| n.as_str()).collect();
            if got_names != want_names {
                r.sep41_param_name_differences.push(format!("{name}: ({}) vs SEP-41 ({})", got_names.join(", "), want_names.join(", ")));
            }
        }
        let got_out = out_type(f);
        let want_out = out.map(|s| s.to_string());
        let void_ok = want_out.is_none() && matches!(got_out.as_deref(), None | Some("void"));
        if !void_ok && got_out != want_out {
            r.sep41_type_deviations.push(format!(
                "{name}: returns {} expected {}",
                got_out.as_deref().unwrap_or("nothing"),
                want_out.as_deref().unwrap_or("nothing")
            ));
        }
    }
    r.has_total_supply = find("total_supply").is_some();
    r.has_mint = find("mint").is_some();
    r.has_clawback = find("clawback").is_some();
    r.sep57_markers = SEP57_MARKERS.iter().filter(|m| find(m).is_some()).map(|m| m.to_string()).collect();
    r.sep57_claimed = r.sep57_markers.len() >= 3;
    if r.sep57_claimed {
        for (name, arity) in SEP57 {
            match find(name) {
                None => r.sep57_missing.push(name.to_string()),
                Some(f) if f.inputs.len() != *arity => {
                    r.sep57_arity_deviations.push(format!("{name}: {} inputs, SEP-57 has {arity}", f.inputs.len()))
                }
                _ => {}
            }
        }
        if let Some(b) = find("burn") {
            if b.inputs.len() != 3 {
                r.sep57_arity_deviations.push(format!("burn: {} inputs, SEP-57 has 3", b.inputs.len()));
            }
        }
    }
    r
}

/// The spec the Stellar Asset Contract implements is fixed by the host; it has no Wasm.
/// SAC rows report interface as "stellar-asset (host-implemented)" without a spec check.
pub const SAC_NOTE: &str = "stellar-asset contract: interface implemented by the host, not read from a Wasm spec";

#[cfg(test)]
mod tests {
    use super::*;
    use stellar_xdr::{ScSpecFunctionInputV0, ScSymbol, StringM};

    fn f(name: &str, inputs: &[(&str, ScSpecTypeDef)], out: Option<ScSpecTypeDef>) -> ScSpecEntry {
        ScSpecEntry::FunctionV0(ScSpecFunctionV0 {
            doc: StringM::default(),
            name: ScSymbol(name.try_into().unwrap()),
            inputs: inputs
                .iter()
                .map(|(n, t)| ScSpecFunctionInputV0 { doc: StringM::default(), name: (*n).try_into().unwrap(), type_: t.clone() })
                .collect::<Vec<_>>()
                .try_into()
                .unwrap(),
            outputs: out.into_iter().collect::<Vec<_>>().try_into().unwrap(),
        })
    }

    fn sep41_spec(transfer_to: ScSpecTypeDef) -> Vec<ScSpecEntry> {
        use ScSpecTypeDef as T;
        vec![
            f("allowance", &[("from", T::Address), ("spender", T::Address)], Some(T::I128)),
            f("approve", &[("from", T::Address), ("spender", T::Address), ("amount", T::I128), ("live_until_ledger", T::U32)], None),
            f("balance", &[("id", T::Address)], Some(T::I128)),
            f("transfer", &[("from", T::Address), ("to", transfer_to), ("amount", T::I128)], None),
            f("transfer_from", &[("spender", T::Address), ("from", T::Address), ("to", T::Address), ("amount", T::I128)], None),
            f("burn", &[("from", T::Address), ("amount", T::I128)], None),
            f("burn_from", &[("spender", T::Address), ("from", T::Address), ("amount", T::I128)], None),
            f("decimals", &[], Some(T::U32)),
            f("name", &[], Some(T::String)),
            f("symbol", &[], Some(T::String)),
        ]
    }

    #[test]
    fn conforming_spec_has_no_deviations() {
        let r = check(&sep41_spec(ScSpecTypeDef::MuxedAddress));
        assert!(r.sep41_missing.is_empty() && r.sep41_type_deviations.is_empty(), "{r:?}");
        assert_eq!(r.transfer_to_type.as_deref(), Some("muxed_address"));
        assert!(!r.sep57_claimed);
    }

    #[test]
    fn address_transfer_and_missing_burn_from_are_reported() {
        let mut s = sep41_spec(ScSpecTypeDef::Address);
        s.retain(|e| !matches!(e, ScSpecEntry::FunctionV0(f) if f.name.to_utf8_string_lossy() == "burn_from"));
        s.push(f("forced_transfer", &[], None));
        s.push(f("set_address_frozen", &[], None));
        s.push(f("get_frozen_tokens", &[], None));
        let r = check(&s);
        assert_eq!(r.sep41_missing, vec!["burn_from"]);
        assert_eq!(r.transfer_to_type.as_deref(), Some("address"));
        assert_eq!(r.sep41_type_deviations.len(), 1, "{r:?}");
        assert!(r.sep57_claimed);
        assert!(r.sep57_missing.contains(&"recover_balance".to_string()));
        assert!(r.sep57_arity_deviations.iter().any(|d| d.starts_with("forced_transfer")));
    }
}
