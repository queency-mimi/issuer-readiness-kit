// SPDX-License-Identifier: Apache-2.0
//! The one canonical form the kit hashes. `packages/canonical` is the TypeScript twin; both are
//! held to `fixtures/canonical/vectors.json`.
//!
//! RFC 8785 (JCS) subset: UTF-8, no insignificant whitespace, object members sorted by UTF-16
//! code units of the key, arrays in order, strings escaped as JCS requires, integers within
//! +-(2^53-1) only. `null`, non-integers (including `1.0` and `1e3`) and larger integers are
//! errors; amounts that need more range are decimal strings.

use serde_json::Value;
use sha2::{Digest, Sha256};

/// Largest integer that survives a round trip through an IEEE 754 double (2^53 - 1).
pub const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum CanonicalError {
    #[error("null is not allowed in canonical documents; omit the member")]
    Null,
    #[error("floating point number {0} is not allowed; use a decimal string")]
    Float(String),
    #[error("integer {0} is beyond 2^53-1; use a decimal string")]
    IntegerRange(String),
}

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

fn write_value(out: &mut Vec<u8>, v: &Value) -> Result<(), CanonicalError> {
    match v {
        Value::Null => return Err(CanonicalError::Null),
        Value::Bool(b) => out.extend_from_slice(if *b { b"true" } else { b"false" }),
        Value::Number(n) => {
            if n.is_f64() {
                return Err(CanonicalError::Float(n.to_string()));
            }
            if !n.as_i64().is_some_and(|i| (-MAX_SAFE_INTEGER..=MAX_SAFE_INTEGER).contains(&i)) {
                return Err(CanonicalError::IntegerRange(n.to_string()));
            }
            out.extend_from_slice(n.to_string().as_bytes());
        }
        Value::String(s) => write_string(out, s),
        Value::Array(a) => {
            out.push(b'[');
            for (i, e) in a.iter().enumerate() {
                if i > 0 {
                    out.push(b',');
                }
                write_value(out, e)?;
            }
            out.push(b']');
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
        }
    }
    Ok(())
}

/// Canonical bytes of a JSON value.
pub fn canonical_bytes(v: &Value) -> Result<Vec<u8>, CanonicalError> {
    let mut out = Vec::new();
    write_value(&mut out, v)?;
    Ok(out)
}

/// `sha256:<hex>` of the bytes.
pub fn sha256_prefixed(bytes: &[u8]) -> String {
    format!("sha256:{}", hex::encode(Sha256::digest(bytes)))
}

/// `sha256:<hex>` of the canonical bytes of `v`.
pub fn canonical_hash(v: &Value) -> Result<String, CanonicalError> {
    Ok(sha256_prefixed(&canonical_bytes(v)?))
}
