// SPDX-License-Identifier: Apache-2.0
//! Local JSON-RPC 2.0 server over HTTP/1.1 (HAL-041). Methods:
//!
//! * `getLedgerEntries {keys, ledger?, xdrFormat?}`: RPC's method plus `ledger`.
//! * `getLatestLedger {}`: newest indexed ledger (`sequence`, `protocolVersion`, `closeTime`).
//! * `getHealth {}`: `{status, oldestLedger, latestLedger}` of the queryable window.
//!
//! Binds to loopback by default; no auth, no TLS: it is a local developer tool.

use crate::index::StateIndex;
use crate::query;
use crate::rpc_client::RpcClient;
use hal_core::error::{HalError, Result};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

pub struct Ctx {
    pub index: StateIndex,
    pub upstream: Option<RpcClient>,
}

fn rpc_error(id: &Value, code: i64, msg: impl Into<String>) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg.into()}})
}

fn hal_to_rpc(id: &Value, e: HalError) -> Value {
    let code = if e.code.exit_code() == 2 { -32602 } else { -32603 };
    rpc_error(id, code, e.to_string())
}

/// Handle one JSON-RPC request body (exposed for tests).
pub fn handle(ctx: &Ctx, body: &[u8]) -> Value {
    let req: Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(e) => return rpc_error(&Value::Null, -32700, format!("parse error: {e}")),
    };
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let params = req.get("params").cloned().unwrap_or(json!({}));
    let result: Result<Value> = match req.get("method").and_then(|m| m.as_str()) {
        Some("getLedgerEntries") => (|| {
            if let Some(f) = params.get("xdrFormat").and_then(|f| f.as_str()) {
                if f != "base64" {
                    return Ok(rpc_error(&id, -32602, "only xdrFormat=base64 is supported"));
                }
            }
            let keys: Vec<String> = match params.get("keys").and_then(|k| k.as_array()) {
                Some(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(),
                None => return Ok(rpc_error(&id, -32602, "params.keys (array of base64 LedgerKey) is required")),
            };
            if keys.is_empty() || keys.len() > 200 {
                return Ok(rpc_error(&id, -32602, "between 1 and 200 keys"));
            }
            let at = params.get("ledger").and_then(|l| l.as_u64()).map(|l| l as u32);
            let r = query::get_ledger_entries(&ctx.index, &keys, at, ctx.upstream.as_ref())?;
            Ok(json!({"jsonrpc": "2.0", "id": id, "result": r}))
        })(),
        Some("getLatestLedger") => (|| {
            let (_, last) = ctx.index.range()?.unwrap_or((0, 0));
            let info = ctx.index.ledger_info(last)?;
            Ok(json!({"jsonrpc": "2.0", "id": id, "result": {
                "sequence": last,
                "protocolVersion": info.as_ref().map(|i| i.protocol_version),
                "closeTime": info.as_ref().map(|i| i.close_time.to_string()),
                "id": info.as_ref().map(|i| hex::encode(i.hash)),
            }}))
        })(),
        Some("getHealth") => (|| {
            let w = ctx.index.queryable()?;
            Ok(json!({"jsonrpc": "2.0", "id": id, "result": {
                "status": if w.is_some() { "healthy" } else { "empty" },
                "oldestLedger": w.map(|w| w.0),
                "latestLedger": w.map(|w| w.1),
            }}))
        })(),
        Some(m) => Ok(rpc_error(&id, -32601, format!("method not found: {m}"))),
        None => Ok(rpc_error(&id, -32600, "invalid request")),
    };
    result.unwrap_or_else(|e| hal_to_rpc(&id, e))
}

fn serve_conn(ctx: &Ctx, stream: TcpStream) -> std::io::Result<()> {
    let mut r = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    r.read_line(&mut line)?;
    let method = line.split_whitespace().next().unwrap_or("").to_string();
    let mut len = 0usize;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h == "\r\n" || h == "\n" {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let (status, body) = if method != "POST" {
        ("405 Method Not Allowed", json!({"error": "POST a JSON-RPC 2.0 request"}))
    } else if len > 1 << 20 {
        ("413 Payload Too Large", json!({"error": "request too large"}))
    } else {
        let mut buf = vec![0; len];
        r.read_exact(&mut buf)?;
        ("200 OK", handle(ctx, &buf))
    };
    let text = body.to_string();
    let mut s = stream;
    write!(s, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len())?;
    s.flush()
}

/// Serve until the process is stopped. `addr` like `127.0.0.1:8001`.
pub fn serve(ctx: Arc<Ctx>, addr: &str, on_ready: impl FnOnce(std::net::SocketAddr)) -> std::io::Result<()> {
    let l = TcpListener::bind(addr)?;
    on_ready(l.local_addr()?);
    for s in l.incoming().flatten() {
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = serve_conn(&ctx, s);
        });
    }
    Ok(())
}
