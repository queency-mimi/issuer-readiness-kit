// SPDX-License-Identifier: Apache-2.0
//! The shared vectors that `packages/canonical` is held to as well.

use serde_json::Value;
use sik_canonical::{canonical_bytes, canonical_hash};

fn vectors() -> Value {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/canonical/vectors.json");
    serde_json::from_str(&std::fs::read_to_string(path).expect("vectors.json")).expect("vectors.json is JSON")
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_else(|| panic!("{key} missing in {v}"))
}

#[test]
fn every_valid_vector_gives_the_expected_bytes_and_hash() {
    let doc = vectors();
    let valid = doc["valid"].as_array().expect("valid");
    assert!(valid.len() >= 20);
    for v in valid {
        let value: Value = serde_json::from_str(text(v, "input")).expect("input");
        assert_eq!(canonical_bytes(&value).expect("canonical"), text(v, "canonical").as_bytes(), "{}", text(v, "name"));
        assert_eq!(canonical_hash(&value).expect("hash"), text(v, "sha256"), "{}", text(v, "name"));
    }
}

#[test]
fn every_invalid_vector_is_refused() {
    let doc = vectors();
    let invalid = doc["invalid"].as_array().expect("invalid");
    assert!(invalid.len() >= 5);
    for v in invalid {
        let value: Value = serde_json::from_str(text(v, "json")).expect("json");
        assert!(canonical_bytes(&value).is_err(), "{}", text(v, "name"));
    }
}

#[test]
fn a_number_written_as_a_float_is_refused_even_when_it_is_whole() {
    for t in ["1.0", "1e3", "-0"] {
        let value: Value = serde_json::from_str(t).expect(t);
        assert!(canonical_bytes(&value).is_err(), "{t}");
    }
}
