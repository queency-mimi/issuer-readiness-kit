// SPDX-License-Identifier: Apache-2.0
//! Canonical JSON and hashing (SPEC section 4).
//!
//! Canonical form v1 is the RFC 8785 (JCS) subset the schema can produce:
//! UTF-8, no insignificant whitespace, object members sorted by UTF-16 code
//! units of the key, arrays in order, integers only (no floats, no exponents),
//! no `null` anywhere in the hashed portion, strings escaped as JCS requires.

use crate::error::{ErrorCode, HalError, Result};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Top-level members that are NOT part of the hash preimage.
pub const UNHASHED_MEMBERS: [&str; 3] = ["provenance", "holdersHash", "snapshotHash"];

fn write_string(out: &mut Vec<u8>, s: &str) {
    out.push(b'"');
    for c in s.chars() {
        match c {
            '"' => out.extend_from_slice(b"\\\""),
            '\\' => out.extend_from_slice(b"\\\\"),
            '\u{08}' => out.extend_from_slice(b"\\b"),
            '\t' => out.extend_from_slice(b"\\t"),
            '\n' => out.extend_from_slice(b"\\n"),
            '\u{0c}' => out.extend_from_slice(b"\\f"),
            '\r' => out.extend_from_slice(b"\\r"),
            c if (c as u32) < 0x20 => out.extend_from_slice(format!("\\u{:04x}", c as u32).as_bytes()),
            c => {
                let mut buf = [0u8; 4];
                out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            }
        }
    }
    out.push(b'"');
}

fn write_value(out: &mut Vec<u8>, v: &Value) -> Result<()> {
    match v {
        Value::Null => Err(HalError::new(ErrorCode::NonCanonicalValue, "null is not allowed in canonical documents; omit the member")),
        Value::Bool(b) => {
            out.extend_from_slice(if *b { b"true" } else { b"false" });
            Ok(())
        }
        Value::Number(n) => {
            if n.is_f64() {
                return Err(HalError::new(
                    ErrorCode::NonCanonicalValue,
                    format!("floating point number {n} is not allowed; use a decimal string"),
                ));
            }
            out.extend_from_slice(n.to_string().as_bytes());
            Ok(())
        }
        Value::String(s) => {
            write_string(out, s);
            Ok(())
        }
        Value::Array(a) => {
            out.push(b'[');
            for (i, e) in a.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_value(out, e)?;
            }
            out.push(b']');
            Ok(())
        }
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            out.push(b'{');
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_string(out, k);
                out.push(b':');
                write_value(out, &m[*k])?;
            }
            out.push(b'}');
            Ok(())
        }
    }
}

/// Canonical bytes of any JSON value (errors on null or floats).
pub fn canonical_bytes(v: &Value) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    write_value(&mut out, v)?;
    Ok(out)
}

pub fn sha256_prefixed(bytes: &[u8]) -> String {
    format!("sha256:{}", hex::encode(Sha256::digest(bytes)))
}

/// `holdersHash`: hash of the canonical `holders` array alone.
pub fn holders_hash(doc: &Value) -> Result<String> {
    let holders = doc.get("holders").ok_or_else(|| HalError::new(ErrorCode::SchemaViolation, "document has no `holders` member"))?;
    Ok(sha256_prefixed(&canonical_bytes(holders)?))
}

/// `snapshotHash`: hash of the canonical document without [`UNHASHED_MEMBERS`].
pub fn snapshot_hash(doc: &Value) -> Result<String> {
    let mut d = doc.clone();
    let obj = d.as_object_mut().ok_or_else(|| HalError::new(ErrorCode::SchemaViolation, "document is not a JSON object"))?;
    for k in UNHASHED_MEMBERS {
        obj.remove(k);
    }
    Ok(sha256_prefixed(&canonical_bytes(&d)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sorts_keys_and_strips_whitespace() {
        let v = json!({"b": 1, "a": [true, "x"], "c": {"z": 0, "y": "q"}});
        assert_eq!(String::from_utf8(canonical_bytes(&v).unwrap()).unwrap(), r#"{"a":[true,"x"],"b":1,"c":{"y":"q","z":0}}"#);
    }

    #[test]
    fn rejects_null_and_floats() {
        assert!(canonical_bytes(&json!({"a": null})).is_err());
        assert!(canonical_bytes(&json!({"a": 1.5})).is_err());
    }

    #[test]
    fn escapes_like_jcs() {
        let v = json!("a\"b\\c\n\u{1f}\u{7f}é");
        assert_eq!(String::from_utf8(canonical_bytes(&v).unwrap()).unwrap(), "\"a\\\"b\\\\c\\n\\u001f\u{7f}é\"");
    }

    #[test]
    fn hash_ignores_unhashed_members() {
        let a = json!({"holders": [], "provenance": {"x": 1}, "snapshotHash": "sha256:00"});
        let b = json!({"holders": []});
        assert_eq!(snapshot_hash(&a).unwrap(), snapshot_hash(&b).unwrap());
    }

    #[test]
    fn known_sha256_of_empty_object() {
        // sha256("{}") computed independently with `printf '{}' | sha256sum`.
        assert_eq!(snapshot_hash(&json!({})).unwrap(), "sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a");
    }
}
