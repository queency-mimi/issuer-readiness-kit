// SPDX-License-Identifier: Apache-2.0
//! Offline checks of the live runner's refusals and parsing. No network.

use sik_token_invariants_live::chain::{contract_address, contract_error_code, require_testnet, TESTNET_PASSPHRASE};
use sik_token_invariants_live::{run, Key, Target};

#[test]
fn only_testnet_is_accepted() {
    assert!(require_testnet(TESTNET_PASSPHRASE).is_ok());
    for other in ["Public Global Stellar Network ; September 2015", "Test SDF Future Network ; October 2022", ""] {
        assert!(require_testnet(other).unwrap_err().to_string().contains("G-VALUE"), "{other}");
    }
}

#[test]
fn a_bad_secret_is_refused_without_echoing_it() {
    let Err(e) = Key::from_secret("SNOTASECRETBUTSHOULDNOTAPPEAR") else { panic!("accepted") };
    assert!(!e.to_string().contains("SNOTASECRET"));
}

#[test]
fn contract_addresses_and_error_codes_parse() {
    assert!(contract_address("CBT7H3OLUBJA4K35J2OHDTCRE7X6FFE3EGPVJ77VC6TVJLDJXKOFPYS7").is_ok());
    assert!(contract_address("GATDHW7NOTUTGO7TKAMA2ELTY7LIKB3RM572SAYUESHS34E3NOL3FDZC").is_err());
    assert_eq!(contract_error_code("HostError: Error(Contract, #302)\n\nEvent log:"), Some(302));
    assert_eq!(contract_error_code("HostError: Error(Auth, InvalidAction)"), None);
}

#[test]
fn packs_that_cannot_run_live_are_refused_before_any_network_call() {
    let target = Target { contract: String::new(), registry: String::new(), operator: Key::random().unwrap() };
    let Err(e) = run("http://127.0.0.1:9", target, &["oz-allowlist".to_string()]) else { panic!("accepted") };
    assert!(e.to_string().contains("oz-allowlist"));
}

#[test]
fn the_recorded_demo_token_run_is_consistent() {
    let read = |f: &str| -> serde_json::Value {
        let path = format!("{}/../../fixtures/testnet/{f}", env!("CARGO_MANIFEST_DIR"));
        serde_json::from_str(&std::fs::read_to_string(path).expect(f)).expect("JSON")
    };
    let run = read("token-invariants-run.json");
    let record = read("demo-token.json");
    assert_eq!(run["contract"], record["token"]["contractId"], "run is for the recorded demo token");
    assert_eq!(run["wasmSha256"], record["token"]["wasmSha256"]);
    assert_eq!(run["aborted"], serde_json::Value::Null);
    assert_eq!(run["cleanup"]["restored"], true);
    let results = run["results"].as_array().expect("results");
    let ids: Vec<&str> = results.iter().map(|r| r["id"].as_str().expect("id")).collect();
    let want: Vec<&str> = sik_token_invariants_spec::catalogue::CATALOGUE
        .iter()
        .filter(|i| ["sep41-core", "sep57-trex"].contains(&i.pack))
        .map(|i| i.id)
        .collect();
    assert_eq!(ids, want, "every invariant of the two packs is reported");
    for r in results {
        assert!(r["status"] != "not-checked" || !r["note"].as_str().unwrap_or("").is_empty(), "{}: unexplained", r["id"]);
    }
    // The one failure is the known OZ 0.7.1 gap (SPEC section 4).
    let failed: Vec<&str> = results.iter().filter(|r| r["status"] == "fail").map(|r| r["id"].as_str().unwrap_or("")).collect();
    assert_eq!(failed, ["IV-S41-21"]);
}
