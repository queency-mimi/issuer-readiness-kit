// SPDX-License-Identifier: Apache-2.0
//! Minimal Wasm reader: custom sections only (`contractspecv0`, `contractmetav0`).
//! Hand-written against the Wasm binary format (magic, version, sections with
//! LEB128 sizes); no third-party parser.

use stellar_xdr::{Limited, Limits, ReadXdr, ScMetaEntry, ScSpecEntry};

fn leb_u32(b: &[u8], pos: &mut usize) -> Result<u32, String> {
    let mut result: u32 = 0;
    let mut shift = 0;
    loop {
        let byte = *b.get(*pos).ok_or("truncated LEB128")?;
        *pos += 1;
        result |= ((byte & 0x7f) as u32) << shift;
        if byte & 0x80 == 0 {
            return Ok(result);
        }
        shift += 7;
        if shift > 28 {
            return Err("LEB128 too long".into());
        }
    }
}

/// All custom sections `(name, payload)` in file order.
pub fn custom_sections(wasm: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    if wasm.len() < 8 || &wasm[0..4] != b"\0asm" {
        return Err("not a wasm module".into());
    }
    let mut pos = 8;
    let mut out = vec![];
    while pos < wasm.len() {
        let id = wasm[pos];
        pos += 1;
        let size = leb_u32(wasm, &mut pos)? as usize;
        let end = pos.checked_add(size).filter(|e| *e <= wasm.len()).ok_or("section overruns file")?;
        if id == 0 {
            let mut p = pos;
            let nlen = leb_u32(wasm, &mut p)? as usize;
            let name = wasm.get(p..p + nlen).ok_or("bad custom section name")?;
            out.push((String::from_utf8_lossy(name).into_owned(), wasm[p + nlen..end].to_vec()));
        }
        pos = end;
    }
    Ok(out)
}

pub fn section<'a>(sections: &'a [(String, Vec<u8>)], name: &str) -> Option<&'a [u8]> {
    sections.iter().find(|(n, _)| n == name).map(|(_, b)| b.as_slice())
}

/// Decode a `contractspecv0` payload (concatenated `ScSpecEntry` XDR).
pub fn spec_entries(payload: &[u8]) -> Result<Vec<ScSpecEntry>, String> {
    let mut r = Limited::new(std::io::Cursor::new(payload), Limits::none());
    ScSpecEntry::read_xdr_iter(&mut r).collect::<Result<Vec<_>, _>>().map_err(|e| format!("spec decode: {e}"))
}

/// Decode a `contractmetav0` payload into key/value strings.
pub fn meta_entries(payload: &[u8]) -> Vec<(String, String)> {
    let mut r = Limited::new(std::io::Cursor::new(payload), Limits::none());
    ScMetaEntry::read_xdr_iter(&mut r)
        .filter_map(|e| e.ok())
        .map(|ScMetaEntry::ScMetaV0(m)| (m.key.to_utf8_string_lossy(), m.val.to_utf8_string_lossy()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leb(mut x: u32) -> Vec<u8> {
        let mut v = vec![];
        loop {
            let b = (x & 0x7f) as u8;
            x >>= 7;
            if x == 0 {
                v.push(b);
                return v;
            }
            v.push(b | 0x80);
        }
    }

    #[test]
    fn reads_custom_sections_and_skips_others() {
        let mut w = b"\0asm\x01\0\0\0".to_vec();
        // type section (id 1), 1 byte payload
        w.extend([1, 1, 0]);
        let name = b"contractmetav0";
        let payload = b"hello";
        let mut body = leb(name.len() as u32);
        body.extend(name);
        body.extend(payload);
        w.push(0);
        w.extend(leb(body.len() as u32));
        w.extend(body);
        let s = custom_sections(&w).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(section(&s, "contractmetav0"), Some(&payload[..]));
        assert!(custom_sections(b"nope").is_err());
    }
}
