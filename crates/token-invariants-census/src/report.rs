// SPDX-License-Identifier: Apache-2.0
//! `census.json` and `census.md` (SPEC 11.7). Output is a pure function of the
//! observation files and the population file: no clock, sorted rows, so a
//! re-run of `analyze` on the same inputs is byte-identical.

use crate::analyze::Row;
use crate::obs::{Population, TokenObs};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

pub const LIMITS: &[&str] = &[
    "Population is what Stellar Expert lists as contract tokens with >= minHolders holders (its `trustlines.total`), plus the Hubble `contract_token_balance_sources` seed rows and a small SAC baseline. Tokens Stellar Expert does not list are missing; its sort by holders is not strictly monotonic, so a token near the threshold can be missed.",
    "Replay is checked per transaction on sampled ledgers (getEvents sample spread over the RPC retention window, plus a short trailing window), not over full history. `consistent` means no mismatch in the sample, not that the token is correct.",
    "Ledgers are chosen from the token's own events, so a token that changes balances in ledgers where it emits nothing is only caught if such a change falls in the trailing window or in a sampled ledger.",
    "Balance storage layout is inferred (key `Vec[Symbol, .., Address]` with one address and a numeric or `amount`/`balance` value). Tokens that keep balances elsewhere (instance storage, share math) show `layout-unknown`.",
    "Native XLM `G...` balances and the SAC issuer are out of scope of the replay check; classic account reconciliation is SDF's Go `token_transfer.VerifyEvents`.",
    "Interface checks read the declared `contractspecv0`, not behaviour. SEP-57 detection is by function names (>= 3 markers).",
    "Tip checks compare `balance()` (RPC simulation, read-only) with the holder's storage entry read at roughly the same ledger; a holder that moved between the two reads can show a spurious difference.",
    "Nothing here is an audit or a certification. Every network read was read-only; no transaction was signed or sent.",
];

fn short(c: &str) -> String {
    format!("{}…{}", &c[..4], &c[c.len() - 4..])
}

pub fn summary(rows: &[Row]) -> Value {
    let mut by_replay: BTreeMap<&str, u32> = BTreeMap::new();
    let mut by_shape: BTreeMap<&str, u32> = BTreeMap::new();
    for r in rows {
        *by_replay.entry(&r.replay_verdict).or_insert(0) += 1;
        *by_shape.entry(&r.event_shape_verdict).or_insert(0) += 1;
    }
    let pick = |f: &dyn Fn(&Row) -> bool| -> Vec<String> {
        rows.iter().filter(|r| f(r)).map(|r| format!("{} ({})", r.contract, r.code.as_deref().unwrap_or("?"))).collect()
    };
    json!({
        "tokens": rows.len(),
        "byReplayVerdict": by_replay,
        "byEventShapeVerdict": by_shape,
        "drift": pick(&|r| r.replay_verdict == "drift"),
        "mapShapedEvents": pick(&|r| r.events.data_formats.contains_key("map")),
        "legacyOrDeviatingShapes": pick(&|r| r.event_shape_verdict == "legacy-shapes" || r.event_shape_verdict == "deviating"),
        "transferToIsAddress": pick(&|r| r.interface.as_ref().and_then(|i| i.transfer_to_type.as_deref()) == Some("address")),
        "missingSep41Functions": pick(&|r| r.interface.as_ref().is_some_and(|i| !i.sep41_missing.is_empty())),
        "sep57Claimed": pick(&|r| r.interface.as_ref().is_some_and(|i| i.sep57_claimed)),
        "toMuxedIdSeen": pick(&|r| !r.events.to_muxed_id_types.is_empty()),
        "zeroMuxedIdSeen": pick(&|r| r.events.zero_muxed_id > 0),
        "metadataIssues": pick(&|r| !r.metadata.issues.is_empty()),
        "tipDifferences": pick(&|r| !r.tip.differences.is_empty()),
    })
}

pub fn census_json(pop: Option<&Population>, obs: &[TokenObs], rows: &[Row]) -> Value {
    let ledgers: BTreeSet<u32> = obs.iter().flat_map(|o| o.provenance.ledgers_read.iter().copied()).collect();
    let captured: BTreeSet<&str> = obs.iter().map(|o| o.provenance.captured_at.as_str()).collect();
    let rpc: BTreeSet<&str> = obs.iter().map(|o| o.provenance.rpc_url.as_str()).collect();
    json!({
        "format": crate::CENSUS_FORMAT,
        "formatVersion": crate::CENSUS_FORMAT_VERSION,
        "population": pop.map(|p| json!({
            "capturedAt": p.captured_at, "minHolders": p.min_holders, "sources": p.sources, "tokens": p.tokens.len()
        })),
        "capture": {
            "capturedFrom": captured.iter().next(),
            "capturedTo": captured.iter().last(),
            "rpcUrls": rpc,
            "datalakeUrl": crate::datalake::BASE_URL,
            "rpcLedgerRange": obs.first().map(|o| [o.provenance.rpc_oldest_ledger, o.provenance.rpc_latest_ledger]),
            "ledgersRead": ledgers.len(),
            "ledgerMin": ledgers.iter().next(),
            "ledgerMax": ledgers.iter().last(),
        },
        "summary": summary(rows),
        "tokens": rows,
        "limits": LIMITS,
    })
}

pub fn census_md(doc: &Value, rows: &[Row]) -> String {
    let mut s = String::new();
    let p = &doc["population"];
    let c = &doc["capture"];
    let _ = writeln!(s, "# SEP-41 token behaviour census\n");
    let _ = writeln!(
        s,
        "Generated by `token-census analyze` from the observation files in `fixtures/token-invariants/census/obs/` (format `{}` {}). Do not edit by hand; regenerate with `bash scripts/token-invariants/census.sh` (network) or `bash scripts/token-invariants/census.sh --offline`.\n",
        crate::CENSUS_FORMAT,
        crate::CENSUS_FORMAT_VERSION
    );
    let _ = writeln!(
        s,
        "* Population: {} tokens (min holders {}, captured {}).\n* Capture: {} .. {}; RPC {}; data lake ledgers read: {} ({}..{}).\n* Property checks of listed behaviours on sampled mainnet data. **Not an audit, not a certification.**\n",
        p["tokens"],
        p["minHolders"],
        p["capturedAt"].as_str().unwrap_or("?"),
        c["capturedFrom"].as_str().unwrap_or("?"),
        c["capturedTo"].as_str().unwrap_or("?"),
        c["rpcUrls"],
        c["ledgersRead"],
        c["ledgerMin"],
        c["ledgerMax"]
    );
    let sm = &doc["summary"];
    let _ = writeln!(s, "## Summary\n");
    let _ = writeln!(s, "| Measure | Value |\n|---|---|");
    let _ = writeln!(s, "| Tokens | {} |", sm["tokens"]);
    let _ = writeln!(s, "| Replay verdicts | {} |", sm["byReplayVerdict"]);
    let _ = writeln!(s, "| Event-shape verdicts | {} |", sm["byEventShapeVerdict"]);
    for (k, label) in [
        ("drift", "Event replay drifts from storage"),
        ("mapShapedEvents", "Map-shaped event data seen"),
        ("legacyOrDeviatingShapes", "Legacy or deviating event shapes"),
        ("transferToIsAddress", "`transfer(to)` declared as `Address` (not `MuxedAddress`)"),
        ("missingSep41Functions", "Missing SEP-41 functions in spec"),
        ("sep57Claimed", "Declares SEP-57 functions"),
        ("toMuxedIdSeen", "`to_muxed_id` seen"),
        ("zeroMuxedIdSeen", "`to_muxed_id` = 0 seen"),
        ("metadataIssues", "Metadata issues"),
        ("tipDifferences", "balance() vs storage differences at tip"),
    ] {
        let v = sm[k].as_array().map(|a| a.len()).unwrap_or(0);
        let _ = writeln!(s, "| {label} | {v} |");
    }
    let _ = writeln!(s, "\n## Tokens\n");
    let _ = writeln!(
        s,
        "| Contract | Code | Holders | Origin | Exec / sdk | Replay (checks/mismatch) | Event shape | Muxed | transfer.to | SEP-57 | Metadata |\n|---|---|---|---|---|---|---|---|---|---|---|"
    );
    for r in rows {
        let rc = &r.reconciliation;
        let muxed = if r.events.to_muxed_id_types.is_empty() {
            "-".to_string()
        } else {
            r.events.to_muxed_id_types.iter().map(|(k, v)| format!("{k}:{v}")).collect::<Vec<_>>().join(" ")
        };
        let iface = r.interface.as_ref();
        let _ = writeln!(
            s,
            "| `{}` | {} | {} | {} | {}{} | {} ({}/{}) | {} | {} | {} | {} | {} |",
            short(&r.contract),
            r.code.as_deref().unwrap_or("?"),
            r.holders_reported.map(|h| h.to_string()).unwrap_or_else(|| "?".into()),
            r.origin.join("+"),
            r.executable,
            r.sdk_version.as_deref().map(|v| format!(" {}", v.split('#').next().unwrap_or(v))).unwrap_or_default(),
            r.replay_verdict,
            rc.holder_checks,
            rc.mismatch_count,
            r.event_shape_verdict,
            muxed,
            iface.and_then(|i| i.transfer_to_type.clone()).unwrap_or_else(|| "-".into()),
            iface.map(|i| if i.sep57_claimed { "claimed" } else { "no" }).unwrap_or("-"),
            if r.metadata.issues.is_empty() { "ok".to_string() } else { format!("{} issue(s)", r.metadata.issues.len()) },
        );
    }
    let drift: Vec<&Row> = rows.iter().filter(|r| r.replay_verdict == "drift").collect();
    if !drift.is_empty() {
        let _ = writeln!(s, "\n## Drift details\n");
        for r in &drift {
            let rc = &r.reconciliation;
            let _ = writeln!(
                s,
                "### `{}` ({})\n\nLayout: {}. {} of {} holder checks mismatch; {} with no SEP-41 event in the transaction.\n",
                r.contract,
                r.code.as_deref().unwrap_or("?"),
                rc.chosen_layouts.iter().map(|l| l.label()).collect::<Vec<_>>().join(" + "),
                rc.mismatch_count,
                rc.holder_checks,
                rc.silent_storage_changes
            );
            let _ = writeln!(s, "| Ledger | Tx | Holder | Event delta | Storage delta |\n|---|---|---|---|---|");
            for m in rc.mismatches.iter().take(5) {
                let _ = writeln!(
                    s,
                    "| {} | `{}` | `{}` | {} | {} |",
                    m.ledger,
                    &m.tx_hash[..12.min(m.tx_hash.len())],
                    short(&m.holder),
                    m.event_delta,
                    m.storage_delta
                );
            }
            let _ = writeln!(s);
        }
    }
    let seeds: Vec<_> = rows.iter().filter_map(|r| r.hubble_seed_suggestion.as_ref()).collect();
    if !seeds.is_empty() {
        let _ = writeln!(
            s,
            "## Candidate rows for Hubble's `contract_token_balance_sources` seed\n\nParser columns only (`contract_id,balance_key_symbol,holder_key_index,amount_value_type`); dates, metadata and reason need a human.\n\n```csv\ncontract_id,balance_key_symbol,holder_key_index,amount_value_type"
        );
        for x in seeds {
            let _ = writeln!(s, "{},{},{},{}", x.contract_id, x.balance_key_symbol, x.holder_key_index, x.amount_value_type);
        }
        let _ = writeln!(s, "```\n");
    }
    let notes: Vec<&Row> = rows
        .iter()
        .filter(|r| {
            !r.metadata.issues.is_empty()
                || !r.tip.differences.is_empty()
                || r.interface.as_ref().is_some_and(|i| !i.sep41_missing.is_empty() || !i.sep41_type_deviations.is_empty())
        })
        .collect();
    if !notes.is_empty() {
        let _ = writeln!(s, "## Interface, metadata and tip notes\n");
        for r in notes {
            let mut items: Vec<String> = r.metadata.issues.clone();
            if let Some(i) = &r.interface {
                items.extend(i.sep41_missing.iter().map(|f| format!("SEP-41 function missing: `{f}`")));
                items.extend(i.sep41_type_deviations.iter().map(|d| format!("type deviation: {d}")));
                items.extend(i.sep57_missing.iter().map(|f| format!("SEP-57 function missing: `{f}`")));
            }
            items.extend(r.tip.differences.iter().map(|d| format!("tip: {d}")));
            let _ = writeln!(s, "* `{}` ({}): {}", short(&r.contract), r.code.as_deref().unwrap_or("?"), items.join("; "));
        }
        let _ = writeln!(s);
    }
    let _ = writeln!(s, "## Limits\n");
    for l in LIMITS {
        let _ = writeln!(s, "* {l}");
    }
    s
}

/// Sort rows: SAC baseline first, then by reported holders (desc), then contract.
pub fn sort_rows(rows: &mut [Row]) {
    rows.sort_by(|a, b| {
        let sa = a.origin.iter().any(|o| o == "sac-baseline");
        let sb = b.origin.iter().any(|o| o == "sac-baseline");
        sb.cmp(&sa).then(b.holders_reported.cmp(&a.holders_reported)).then(a.contract.cmp(&b.contract))
    });
}
