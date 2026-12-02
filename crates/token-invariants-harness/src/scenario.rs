// SPDX-License-Identifier: Apache-2.0
//! Interpreter for the exported scenarios (`crates/spec/scenarios/*.json`).
//! It proves the export is executable; it is NOT dtc-kit's runner and is not a
//! contract for other projects (SPEC section 6).

use crate::events::{self, Data};
use crate::model::ACTOR_NAMES;
use crate::runner::{Sut, Violation};
use serde_json::Value;
use soroban_sdk::Address;

fn fail(inv: &str, detail: String) -> Violation {
    // Scenario ids map to catalogue ids; the string is leaked into a static once per failing run only.
    Violation { invariant: Box::leak(inv.to_string().into_boxed_str()), step: 0, detail }
}

fn actor<'a>(sut: &'a Sut, name: &str) -> &'a Address {
    let i = ACTOR_NAMES.iter().position(|n| *n == name).unwrap_or_else(|| panic!("unknown actor alias {name}"));
    &sut.actors[i]
}

fn amt(v: &Value) -> i128 {
    v.as_str().and_then(|s| s.parse().ok()).unwrap_or_else(|| panic!("amount must be a decimal string, got {v}"))
}

/// Run one scenario; `Ok(())` when every step and assertion holds.
pub fn run(sut: &Sut, scenario: &Value) -> Result<(), Violation> {
    let inv = scenario["invariant"].as_str().unwrap_or("?");
    let c = sut.client();
    let env = &sut.env;
    for (n, step) in scenario["steps"].as_array().cloned().unwrap_or_default().iter().enumerate() {
        let op = step["op"].as_str().unwrap_or("?");
        let a = &step["args"];
        let s = |k: &str| a[k].as_str().unwrap_or("");
        let now = env.ledger().sequence();
        let ok = match op {
            "mint" => (sut.mint)(env, &sut.contract, actor(sut, s("to")), amt(&a["amount"])),
            "transfer" => matches!(c.try_transfer(actor(sut, s("from")), actor(sut, s("to")), &amt(&a["amount"])), Ok(Ok(_))),
            "approve" => {
                let exp: i64 = s("expires_in").parse().unwrap_or(1000);
                let live_until = (now as i64 + exp).max(0) as u32;
                matches!(c.try_approve(actor(sut, s("from")), actor(sut, s("spender")), &amt(&a["amount"]), &live_until), Ok(Ok(_)))
            }
            "transfer_from" => {
                matches!(
                    c.try_transfer_from(actor(sut, s("spender")), actor(sut, s("from")), actor(sut, s("to")), &amt(&a["amount"])),
                    Ok(Ok(_))
                )
            }
            "burn" => matches!(c.try_burn(actor(sut, s("from")), &amt(&a["amount"])), Ok(Ok(_))),
            "burn_from" => matches!(c.try_burn_from(actor(sut, s("spender")), actor(sut, s("from")), &amt(&a["amount"])), Ok(Ok(_))),
            other => panic!("unknown op {other}"),
        };
        let want_ok = step["expect"]["ok"].as_bool().unwrap_or(true);
        if ok != want_ok {
            return Err(fail(inv, format!("{} step {n} ({op}): expected ok={want_ok}, got ok={ok}", scenario["id"])));
        }
        if let Some(evs) = step["expect"]["events"].as_array() {
            let want: Vec<_> = evs
                .iter()
                .map(|e| {
                    let t: Vec<&str> = e["topics"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
                    let addrs: Vec<&Address> = t[1..].iter().map(|n| actor(sut, n)).collect();
                    events::expected(t[0], &addrs, Data::Amount(amt(&e["data"])))
                })
                .collect();
            let got = events::decode_last(env, &sut.contract);
            if got.len() != want.len() || !got.iter().zip(&want).all(|(g, w)| events::matches(g, w)) {
                return Err(fail(inv, format!("{} step {n} ({op}): events expected {want:?}, got {got:?}", scenario["id"])));
            }
        }
    }
    let asserts = &scenario["assert"];
    if let Some(b) = asserts["balances"].as_object() {
        for (name, want) in b {
            let got = c.balance(actor(sut, name));
            if got != amt(want) {
                return Err(fail(inv, format!("{} balance({name}) = {got}, expected {want}", scenario["id"])));
            }
        }
    }
    for al in asserts["allowances"].as_array().cloned().unwrap_or_default() {
        let got = c.allowance(actor(sut, al["from"].as_str().unwrap()), actor(sut, al["spender"].as_str().unwrap()));
        if got != amt(&al["amount"]) {
            return Err(fail(inv, format!("{} allowance {al} is {got}", scenario["id"])));
        }
    }
    if let (Some(want), Some(ts)) = (asserts.get("totalSupply"), &sut.total_supply) {
        let got = ts(env, &sut.contract);
        if got != amt(want) {
            return Err(fail(inv, format!("{} totalSupply = {got}, expected {want}", scenario["id"])));
        }
    }
    Ok(())
}
