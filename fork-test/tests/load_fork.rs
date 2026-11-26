// SPDX-License-Identifier: Apache-2.0
//! Load every `fixtures/fork/*.json` snapshot written by `holders-at-ledger fork`
//! into a soroban-sdk Env and check that the token balances the Stellar Asset
//! Contract reports equal the ones HAL computed from the index
//! (`*.expect.json`, written by `scripts/capture-fork-fixture.sh`). G-address
//! balances go through the SAC to the classic trustline, so this exercises the
//! classic fork layer, not just contract storage.

use soroban_sdk::{token::TokenClient, Address, Env, String as SStr};
use std::path::PathBuf;

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../fixtures/holders-at-ledger/fork")
}

#[test]
fn fork_exports_load_and_balances_match() {
    let mut checked = 0;
    for f in std::fs::read_dir(fixtures()).unwrap().flatten() {
        let p = f.path();
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        if !name.ends_with(".expect.json") {
            continue;
        }
        let snap = p.with_file_name(name.replace(".expect.json", ".json"));
        let expect: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        let env = Env::from_ledger_snapshot_file(&snap);
        assert_eq!(env.ledger().sequence(), expect["ledger"].as_u64().unwrap() as u32, "{name}");
        for b in expect["balances"].as_array().unwrap() {
            let token = Address::from_string(&SStr::from_str(&env, b["token"].as_str().unwrap()));
            let holder = Address::from_string(&SStr::from_str(&env, b["holder"].as_str().unwrap()));
            let got = TokenClient::new(&env, &token).balance(&holder);
            let want: i128 = b["balance"].as_str().unwrap().parse().unwrap();
            assert_eq!(got, want, "{name}: balance of {} on {}", b["holder"], b["token"]);
            checked += 1;
        }
        if let Some(sym) = expect["symbol"].as_str() {
            let token = Address::from_string(&SStr::from_str(&env, expect["balances"][0]["token"].as_str().unwrap()));
            assert_eq!(TokenClient::new(&env, &token).symbol(), SStr::from_str(&env, sym));
        }
    }
    assert!(checked > 0, "no fork fixtures with expectations found");
}
