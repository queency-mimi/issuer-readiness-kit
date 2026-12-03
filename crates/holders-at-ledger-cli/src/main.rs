// SPDX-License-Identifier: Apache-2.0
//! `holders-at-ledger` command line (SPEC section 8).

use clap::{Parser, Subcommand};
use hal_core::error::{ErrorCode, HalError, Result};
use hal_core::lake::LakeNetwork;
use hal_core::snapshot::HoldersSnapshot;
use std::path::PathBuf;
use std::process::ExitCode;

const SCHEMA: &str = include_str!("../../../schemas/holders-at-ledger/holders-snapshot.schema.json");

#[derive(Parser)]
#[command(name = "holders-at-ledger", version, about = "Ledger-exact, hash-verifiable record-date holder snapshots for Stellar assets")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Resolve `ledger:N`, `@unix` or an RFC 3339 UTC time to a ledger (HAL-004..006).
    ResolveTime {
        #[arg(long)]
        at: String,
        /// stellar-expert | lake | auto
        #[arg(long, default_value = "auto")]
        resolver: String,
    },
    /// Produce a HoldersSnapshot (HAL-019).
    Snapshot {
        /// `native`, `CODE:ISSUER` or a `C...` contract id.
        #[arg(long)]
        asset: String,
        #[arg(long)]
        at: String,
        /// Baseline CSV exported from Hubble (SPEC 7.1); asOfLedger must be the index base.
        #[arg(long)]
        baseline_csv: Option<std::path::PathBuf>,
        /// State index to read (SPEC 14.6).
        #[arg(long)]
        index: Option<PathBuf>,
        /// Lake cache dir used for the RC-03 event scan (normally the one used to build the index).
        #[arg(long)]
        cache_dir: Option<PathBuf>,
        #[arg(long, default_value = hal_core::lake::BUCKET_URL)]
        lake_url: String,
        /// Assert the asset had no state before the index window (SPEC 7.4; recorded in provenance).
        #[arg(long)]
        assert_new: bool,
        #[arg(long)]
        out: Option<std::path::PathBuf>,
        /// Add the optional liquidity-pool look-through view.
        #[arg(long)]
        look_through: bool,
        /// Exit 0 even when reconciliation is not `exact`.
        #[arg(long)]
        allow_unreconciled: bool,
    },
    /// Many snapshots in one pass (HAL-048): one key enumeration, one RC-03 event scan.
    /// Plan: `{"items":[{"asset":"CODE:ISSUER","ledgers":[N,...],"assertNew":false}]}`.
    /// Writes `<out-dir>/<CODE>-<ISSUER>/<N>.json` (canonical) and `<out-dir>/manifest.json`.
    SnapshotBatch {
        #[arg(long)]
        plan: PathBuf,
        #[arg(long)]
        index: PathBuf,
        #[arg(long)]
        cache_dir: Option<PathBuf>,
        #[arg(long, default_value = hal_core::lake::BUCKET_URL)]
        lake_url: String,
        #[arg(long)]
        out_dir: PathBuf,
        /// Threads for the RC-03 event scan.
        #[arg(long, default_value_t = 2)]
        workers: usize,
    },
    /// Recompute hashes and check structure of a snapshot file.
    Verify { file: std::path::PathBuf },
    /// Read a snapshot without hashes (or with stale ones), fill holdersHash and snapshotHash, print it.
    Seal { file: std::path::PathBuf },
    /// Print the HoldersSnapshot JSON Schema.
    Schema,
    /// Print the lake object URL of a ledger (offline helper).
    LakeUrl { sequence: u32 },
    /// Print the newest ledger in the lake (one listing request).
    LakeHead {
        #[arg(long, default_value = hal_core::lake::BUCKET_URL)]
        lake_url: String,
        /// public | testnet
        #[arg(long, default_value = "public", value_parser = network_arg)]
        network: LakeNetwork,
    },
    /// Build or extend a state index from the lake (SPEC 14.2).
    Index {
        #[arg(long)]
        db: PathBuf,
        /// First ledger (ignored when the index is not empty: it continues at last+1).
        #[arg(long)]
        from: Option<u32>,
        /// Last ledger (default: lake head).
        #[arg(long)]
        to: Option<u32>,
        /// Index the newest K ledgers (empty index only; overrides --from).
        #[arg(long)]
        last: Option<u32>,
        #[arg(long, default_value = hal_core::lake::BUCKET_URL)]
        lake_url: String,
        /// public | testnet
        #[arg(long, default_value = "public", value_parser = network_arg)]
        network: LakeNetwork,
        #[arg(long)]
        cache_dir: Option<PathBuf>,
        #[arg(long, default_value_t = 4)]
        workers: usize,
        #[arg(long, default_value_t = 32)]
        batch: usize,
        /// Write the ingest measurements (JSON) here.
        #[arg(long)]
        report: Option<PathBuf>,
    },
    /// Window, counts, pre-image checks and file size of an index.
    IndexInfo {
        #[arg(long)]
        db: PathBuf,
    },
    /// getLedgerEntries at a past ledger (prints the RPC-shaped JSON result).
    GetEntries {
        #[arg(long)]
        db: PathBuf,
        /// Ledger N (default: newest indexed).
        #[arg(long)]
        ledger: Option<u32>,
        /// RPC used for keys that never changed in the window (read-only).
        #[arg(long)]
        upstream: Option<String>,
        /// base64 LedgerKey XDR, or `account:G...`, `trustline:G...:CODE:ISSUER`, `instance:C...`.
        keys: Vec<String>,
    },
    /// Every recorded version of one key.
    History {
        #[arg(long)]
        db: PathBuf,
        key: String,
    },
    /// Serve JSON-RPC getLedgerEntries(+ledger), getLatestLedger, getHealth.
    Serve {
        #[arg(long)]
        db: PathBuf,
        #[arg(long, default_value = "127.0.0.1:8001")]
        addr: String,
        #[arg(long)]
        upstream: Option<String>,
    },
    /// Export state at ledger N as a soroban-ledger-snapshot JSON file.
    Fork {
        #[arg(long)]
        db: PathBuf,
        #[arg(long)]
        ledger: Option<u32>,
        #[arg(long = "contract")]
        contracts: Vec<String>,
        #[arg(long = "account")]
        accounts: Vec<String>,
        /// `G...:CODE:ISSUER`
        #[arg(long = "trustline")]
        trustlines: Vec<String>,
        #[arg(long = "key")]
        keys: Vec<String>,
        #[arg(long)]
        upstream: Option<String>,
        #[arg(long)]
        out: PathBuf,
    },
    /// Diagnostics: every change of one key in one lake ledger, in apply order.
    KeyChanges {
        #[arg(long)]
        ledger: u32,
        #[arg(long, default_value = hal_core::lake::BUCKET_URL)]
        lake_url: String,
        #[arg(long)]
        cache_dir: Option<PathBuf>,
        key: String,
    },
    /// List classic assets whose issuer was created inside the index window.
    NewAssets {
        #[arg(long)]
        db: PathBuf,
    },
    /// Compare the index at its newest ledger with live RPC getLedgerEntries.
    CompareTip {
        #[arg(long)]
        db: PathBuf,
        #[arg(long, default_value = hal_state::rpc_client::DEFAULT_MAINNET_RPC)]
        rpc: String,
        #[arg(long, default_value_t = 40)]
        per_type: usize,
        #[arg(long, default_value = "hal-042")]
        seed: String,
        #[arg(long)]
        out: Option<PathBuf>,
    },
}

fn network_arg(s: &str) -> std::result::Result<LakeNetwork, String> {
    LakeNetwork::from_name(s).ok_or_else(|| format!("{s:?} is not public or testnet"))
}

fn read_snapshot(path: &std::path::Path) -> Result<HoldersSnapshot> {
    let text = std::fs::read_to_string(path).map_err(|e| HalError::new(ErrorCode::InvalidArgument, format!("{}: {e}", path.display())))?;
    serde_json::from_str(&text).map_err(|e| HalError::new(ErrorCode::SchemaViolation, e.to_string()))
}

fn io_err(p: &std::path::Path, e: impl std::fmt::Display) -> HalError {
    HalError::new(ErrorCode::InvalidArgument, format!("{}: {e}", p.display()))
}

fn print_json(v: &serde_json::Value) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(v).map_err(|e| HalError::new(ErrorCode::SchemaViolation, e.to_string()))?);
    Ok(())
}

fn write_json(p: &std::path::Path, v: &serde_json::Value) -> Result<()> {
    let text = serde_json::to_string_pretty(v).map_err(|e| HalError::new(ErrorCode::SchemaViolation, e.to_string()))? + "\n";
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| io_err(d, e))?;
    }
    std::fs::write(p, text).map_err(|e| io_err(p, e))
}

/// Accept base64 LedgerKey XDR or a short form.
fn parse_key_arg(s: &str) -> Result<String> {
    use hal_state::{fork, query};
    let k = if let Some(g) = s.strip_prefix("account:") {
        fork::account_key(g)?
    } else if let Some(rest) = s.strip_prefix("trustline:") {
        let (g, asset) = rest.split_once(':').ok_or_else(|| HalError::new(ErrorCode::InvalidArgument, "trustline:G...:CODE:ISSUER"))?;
        fork::trustline_key(g, asset)?
    } else if let Some(c) = s.strip_prefix("instance:") {
        fork::instance_key(c)?
    } else {
        query::parse_key(s)?
    };
    Ok(query::key_b64(&k))
}

struct PlanItem {
    asset: hal_core::AssetId,
    ledgers: Vec<u32>,
    assert_new: bool,
}

/// Parse and validate a `snapshot-batch` plan (before anything else is opened).
fn parse_plan(text: &str) -> Result<Vec<PlanItem>> {
    let bad = |m: String| HalError::new(ErrorCode::InvalidArgument, format!("plan: {m}"));
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| bad(e.to_string()))?;
    let items = v["items"].as_array().ok_or_else(|| bad("missing \"items\" array".into()))?;
    let mut out = Vec::new();
    for (i, it) in items.iter().enumerate() {
        let asset = it["asset"].as_str().ok_or_else(|| bad(format!("items[{i}].asset must be a string")))?;
        let asset = hal_core::AssetId::parse(asset)?;
        let ledgers: Vec<u32> = it["ledgers"]
            .as_array()
            .ok_or_else(|| bad(format!("items[{i}].ledgers must be an array")))?
            .iter()
            .map(|l| l.as_u64().and_then(|n| u32::try_from(n).ok()).ok_or_else(|| bad(format!("items[{i}].ledgers: {l} is not a ledger"))))
            .collect::<Result<_>>()?;
        if ledgers.is_empty() {
            return Err(bad(format!("items[{i}].ledgers is empty")));
        }
        let assert_new = match &it["assertNew"] {
            serde_json::Value::Null => false,
            serde_json::Value::Bool(b) => *b,
            other => return Err(bad(format!("items[{i}].assertNew must be a boolean, got {other}"))),
        };
        out.push(PlanItem { asset, ledgers, assert_new });
    }
    if out.is_empty() {
        return Err(bad("no items".into()));
    }
    Ok(out)
}

fn upstream(u: &Option<String>) -> Option<hal_state::rpc_client::RpcClient> {
    u.as_ref().map(hal_state::rpc_client::RpcClient::new)
}

fn run(cli: Cli) -> Result<()> {
    match cli.cmd {
        Cmd::LakeHead { lake_url, network } => {
            println!("{}", hal_sources::HttpLake::new(lake_url, None).on(network).head()?);
            Ok(())
        }
        Cmd::Index { db, from, to, last, lake_url, network, cache_dir, workers, batch, report } => {
            let index = hal_state::StateIndex::open(&db)?;
            let lake = hal_sources::HttpLake::new(lake_url, cache_dir).on(network);
            let to = match to {
                Some(t) => t,
                None => lake.head()?,
            };
            let from = match (index.range()?, last, from) {
                (Some((_, l)), _, _) => l + 1,
                (None, Some(k), _) => to.saturating_sub(k.saturating_sub(1)),
                (None, None, Some(f)) => f,
                (None, None, None) => return Err(HalError::new(ErrorCode::InvalidArgument, "empty index: pass --from or --last")),
            };
            if from > to {
                eprintln!("index already at {}", from - 1);
                return Ok(());
            }
            let rep = hal_state::ingest::ingest(&index, &lake, from, to, workers, batch, true)?;
            let mut v = serde_json::to_value(&rep).map_err(|e| HalError::new(ErrorCode::SchemaViolation, e.to_string()))?;
            v["index"] = serde_json::to_value(index.stats()?).unwrap();
            if let Some(p) = report {
                write_json(&p, &v)?;
            }
            print_json(&v)
        }
        Cmd::IndexInfo { db } => {
            let index = hal_state::StateIndex::open(&db)?;
            let mut v = serde_json::to_value(index.stats()?).unwrap();
            let mm: Vec<serde_json::Value> = index.mismatches()?.iter().filter_map(|s| serde_json::from_str(s).ok()).collect();
            v["preimageMismatchSamples"] = serde_json::Value::Array(mm);
            print_json(&v)
        }
        Cmd::GetEntries { db, ledger, upstream: up, keys } => {
            let index = hal_state::StateIndex::open(&db)?;
            let keys: Vec<String> = keys.iter().map(|k| parse_key_arg(k)).collect::<Result<_>>()?;
            let r = hal_state::get_ledger_entries(&index, &keys, ledger, upstream(&up).as_ref())?;
            print_json(&serde_json::to_value(r).unwrap())
        }
        Cmd::History { db, key } => {
            let index = hal_state::StateIndex::open(&db)?;
            let k = hal_state::query::parse_key(&parse_key_arg(&key)?)?;
            let rows: Vec<serde_json::Value> = index
                .history(&k)?
                .into_iter()
                .map(|(l, r)| match r {
                    hal_state::Resolved::Live(e) => {
                        serde_json::json!({"ledger": l, "state": "live", "lastModifiedLedgerSeq": e.last_modified_ledger_seq,
                        "entry": serde_json::to_value(&e).unwrap()})
                    }
                    other => serde_json::json!({"ledger": l, "state": format!("{other:?}").to_lowercase()}),
                })
                .collect();
            print_json(&serde_json::Value::Array(rows))
        }
        Cmd::Serve { db, addr, upstream: up } => {
            let ctx = std::sync::Arc::new(hal_state::server::Ctx { index: hal_state::StateIndex::open(&db)?, upstream: upstream(&up) });
            hal_state::server::serve(ctx, &addr, |a| eprintln!("listening on http://{a}"))
                .map_err(|e| HalError::new(ErrorCode::InvalidArgument, format!("serve {addr}: {e}")))
        }
        Cmd::Fork { db, ledger, contracts, accounts, trustlines, keys, upstream: up, out } => {
            let index = hal_state::StateIndex::open(&db)?;
            let at = match ledger {
                Some(l) => l,
                None => index.range()?.map(|r| r.1).unwrap_or(0),
            };
            let keys: Vec<String> = keys.iter().map(|k| parse_key_arg(k)).collect::<Result<_>>()?;
            let req = hal_state::fork::ForkRequest {
                at,
                contracts,
                accounts,
                trustlines,
                extra_keys: keys,
                passphrase: hal_core::PUBNET_PASSPHRASE.to_string(),
                archival_override: None,
            };
            let o = hal_state::fork::export(&index, &req, upstream(&up).as_ref())?;
            write_json(&out, &o.snapshot)?;
            let prov = out.with_extension("provenance.json");
            write_json(&prov, &o.provenance)?;
            if o.expect["balances"].as_array().is_some_and(|a| !a.is_empty()) {
                write_json(&out.with_extension("expect.json"), &o.expect)?;
            }
            eprintln!(
                "wrote {} ({} entries, {} unresolved) and {}",
                out.display(),
                o.snapshot["ledger_entries"].as_array().map_or(0, |a| a.len()),
                o.provenance["unresolved"].as_array().map_or(0, |a| a.len()),
                prov.display()
            );
            Ok(())
        }
        Cmd::KeyChanges { ledger, lake_url, cache_dir, key } => {
            let k = hal_state::query::parse_key(&parse_key_arg(&key)?)?;
            let lake = hal_sources::HttpLake::new(lake_url, cache_dir);
            let mut rows = Vec::new();
            for l in hal_sources::decode::decode_ledgers(&lake.fetch(ledger)?)? {
                for c in l.changes.iter().filter(|c| c.key == k) {
                    let summary = match c.entry.as_ref().map(|e| &e.data) {
                        Some(stellar_xdr::LedgerEntryData::Account(a)) => serde_json::json!({"balance": a.balance, "seqNum": a.seq_num.0}),
                        Some(stellar_xdr::LedgerEntryData::Trustline(t)) => serde_json::json!({"balance": t.balance}),
                        Some(stellar_xdr::LedgerEntryData::Ttl(t)) => serde_json::json!({"liveUntil": t.live_until_ledger_seq}),
                        Some(_) => serde_json::json!({}),
                        None => serde_json::Value::Null,
                    };
                    rows.push(serde_json::json!({"ordinal": c.ordinal, "kind": format!("{:?}", c.kind), "phase": format!("{:?}", c.phase), "tx": c.tx, "entry": summary}));
                }
            }
            print_json(&serde_json::Value::Array(rows))
        }
        Cmd::NewAssets { db } => {
            let index = hal_state::StateIndex::open(&db)?;
            let rows: Vec<serde_json::Value> = hal_state::holders::assets_issued_in_window(&index)?
                .into_iter()
                .map(|(a, n)| serde_json::json!({"asset": a, "trustlineKeys": n}))
                .collect();
            print_json(&serde_json::Value::Array(rows))
        }
        Cmd::CompareTip { db, rpc, per_type, seed, out } => {
            let index = hal_state::StateIndex::open(&db)?;
            let rpc = hal_state::rpc_client::RpcClient::new(rpc);
            let mut v = hal_state::compare::compare_tip(&index, &rpc, per_type, &seed)?;
            v["comparedAt"] = serde_json::json!(hal_core::timefmt::unix_to_rfc3339(
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
            ));
            if let Some(p) = out {
                write_json(&p, &v)?;
            }
            print_json(
                &serde_json::json!({"summary": v["summary"], "countsByType": v["countsByType"], "indexWindow": v["indexWindow"], "rpcLatestLedger": v["rpcLatestLedger"]}),
            )
        }
        Cmd::Schema => {
            print!("{SCHEMA}");
            Ok(())
        }
        Cmd::LakeUrl { sequence } => {
            println!("{}", hal_core::lake::object_url(sequence));
            Ok(())
        }
        Cmd::SnapshotBatch { plan, index, cache_dir, lake_url, out_dir, workers } => {
            let text = std::fs::read_to_string(&plan).map_err(|e| io_err(&plan, e))?;
            let items = parse_plan(&text)?;
            if !index.exists() {
                return Err(HalError::new(ErrorCode::InvalidArgument, format!("{}: no such index", index.display())));
            }
            let idx = hal_state::StateIndex::open(&index)?;
            let lake = hal_sources::HttpLake::new(lake_url, cache_dir).on(idx.network()?);
            let reqs: Vec<hal_state::holders::SnapshotRequest> = items
                .iter()
                .flat_map(|it| {
                    it.ledgers.iter().map(|&at| hal_state::holders::SnapshotRequest {
                        asset: it.asset.clone(),
                        at,
                        baseline: None,
                        lake: Some(&lake),
                        asserted_new: it.assert_new,
                    })
                })
                .collect();
            let started = std::time::Instant::now();
            let results = hal_state::holders::snapshot_batch(&idx, &reqs, workers)?;
            let mut rows = Vec::new();
            let mut failed = 0;
            for (r, res) in reqs.iter().zip(results) {
                let canonical = r.asset.canonical();
                let mut row = serde_json::json!({"asset": canonical, "ledger": r.at, "assertNew": r.asserted_new});
                match res {
                    Ok(snap) => {
                        let rel = format!("{}/{}.json", canonical.replace(':', "-"), r.at);
                        let p = out_dir.join(&rel);
                        if let Some(d) = p.parent() {
                            std::fs::create_dir_all(d).map_err(|e| io_err(d, e))?;
                        }
                        let v = snap.to_value()?;
                        let text = String::from_utf8(hal_core::canonical::canonical_bytes(&v)?).expect("canonical JSON is UTF-8") + "\n";
                        std::fs::write(&p, text).map_err(|e| io_err(&p, e))?;
                        row["file"] = serde_json::json!(rel);
                        row["status"] = serde_json::to_value(snap.reconciliation.status).unwrap();
                        row["holders"] = serde_json::json!(snap.holders.len());
                        row["snapshotHash"] = serde_json::json!(snap.snapshot_hash);
                    }
                    Err(e) => {
                        failed += 1;
                        row["error"] = serde_json::json!({"code": e.code.as_str(), "message": e.message});
                    }
                }
                rows.push(row);
            }
            let s = idx.stats()?;
            let manifest = serde_json::json!({
                "kind": "HoldersSnapshotBatch",
                "index": {"first": s.first, "last": s.last, "ledgers": s.ledgers, "preimageChecks": s.preimage_checks, "preimageMismatches": s.preimage_mismatches},
                "items": rows,
            });
            write_json(&out_dir.join("manifest.json"), &manifest)?;
            eprintln!(
                "{} snapshots, {failed} failed, {:.0} s, manifest {}",
                reqs.len(),
                started.elapsed().as_secs_f64(),
                out_dir.join("manifest.json").display()
            );
            if failed > 0 {
                return Err(HalError::new(ErrorCode::InvalidArgument, format!("{failed} plan items failed; see the manifest")));
            }
            Ok(())
        }
        Cmd::Verify { file } => {
            let snap = read_snapshot(&file)?;
            snap.check_consistency()?;
            snap.verify_hashes()?;
            println!("ok {}", snap.snapshot_hash.as_deref().unwrap_or(""));
            if snap.reconciliation.status != hal_core::snapshot::ReconStatus::Exact {
                eprintln!("note: reconciliation.status is {:?}", snap.reconciliation.status);
            }
            Ok(())
        }
        Cmd::Seal { file } => {
            let mut snap = read_snapshot(&file)?;
            snap.check_consistency()?;
            snap.seal()?;
            let v = snap.to_value()?;
            println!("{}", serde_json::to_string_pretty(&v).map_err(|e| HalError::new(ErrorCode::SchemaViolation, e.to_string()))?);
            Ok(())
        }
        Cmd::ResolveTime { at, resolver: _ } => {
            // Validate input now; the network resolvers land in HAL-004..006.
            hal_time::TimeSpec::parse(&at)?;
            Err(HalError::new(
                ErrorCode::NotImplemented,
                "resolve-time: HAL-004 (Stellar Expert), HAL-005 (lake bisection), HAL-006 (fallback)",
            ))
        }
        Cmd::Snapshot { asset, at, baseline_csv, index, cache_dir, lake_url, assert_new, out, look_through, allow_unreconciled } => {
            let asset = hal_core::AssetId::parse(&asset)?;
            let spec = hal_time::TimeSpec::parse(&at)?;
            let Some(index) = index else {
                return Err(HalError::new(
                    ErrorCode::NotImplemented,
                    "snapshot without --index: HAL-019 lake replay from a baseline day (use --index)",
                ));
            };
            if look_through {
                return Err(HalError::new(ErrorCode::NotImplemented, "--look-through: HAL-015 look-through output"));
            }
            let index = hal_state::StateIndex::open(&index)?;
            let n = match spec {
                hal_time::TimeSpec::Ledger(n) => n,
                hal_time::TimeSpec::Unix(t) => {
                    let (lo, hi) = index.range()?.ok_or_else(|| HalError::new(ErrorCode::InvalidArgument, "index is empty"))?;
                    let mut closed = |s: u32| -> Result<u64> {
                        index
                            .ledger_info(s)?
                            .map(|i| i.close_time)
                            .ok_or_else(|| HalError::new(ErrorCode::LakeGap, format!("no header for {s}")))
                    };
                    hal_time::bisect_at_or_before(lo, hi, t, &mut closed)?.sequence
                }
            };
            let baseline = baseline_csv.as_deref().map(hal_sources::CsvBaseline::open).transpose()?;
            let lake = hal_sources::HttpLake::new(lake_url, cache_dir).on(index.network()?);
            let req = hal_state::holders::SnapshotRequest {
                asset,
                at: n,
                baseline: baseline.as_ref(),
                lake: Some(&lake),
                asserted_new: assert_new,
            };
            let mut snap = hal_state::holders::snapshot(&index, &req)?;
            // A request by instant is recorded with the close time of the following ledger, so a reader can
            // check that no later ledger closed at or before that instant. Provenance is not hashed.
            if let (hal_time::TimeSpec::Unix(t), Some(p)) = (spec, snap.provenance.as_mut()) {
                let mut requested = serde_json::json!({"kind": "time", "valueUnix": t});
                if let Some(next) = index.ledger_info(n + 1)? {
                    requested["nextLedgerClosedAtUnix"] = next.close_time.into();
                }
                p["requested"] = requested;
            }
            let v = snap.to_value()?;
            let text = String::from_utf8(hal_core::canonical::canonical_bytes(&v)?).expect("canonical JSON is UTF-8") + "\n";
            match out {
                Some(p) => std::fs::write(&p, &text).map_err(|e| io_err(&p, e))?,
                None => print!("{text}"),
            }
            eprintln!(
                "reconciliation.status = {:?}, holders = {}, {}",
                snap.reconciliation.status,
                snap.holders.len(),
                snap.snapshot_hash.as_deref().unwrap_or("")
            );
            if snap.reconciliation.status != hal_core::snapshot::ReconStatus::Exact && !allow_unreconciled {
                return Err(HalError::new(
                    ErrorCode::SupplyMismatch,
                    format!("reconciliation is {:?}; pass --allow-unreconciled to accept", snap.reconciliation.status),
                ));
            }
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(e.code.exit_code() as u8)
        }
    }
}
