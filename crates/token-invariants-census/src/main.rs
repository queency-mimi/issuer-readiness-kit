// SPDX-License-Identifier: Apache-2.0
//! `token-census`: SEP-41 token behaviour census (SPEC section 11). Read-only.

use clap::{Parser, Subcommand};
use sik_token_invariants_census::{analyze, capture, load, net::Http, report};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "token-census", version, about = "SEP-41 token behaviour census over mainnet (read-only)")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(clap::Args, Clone)]
struct CaptureArgs {
    /// stellar-rpc endpoint (mainnet; read methods only).
    #[arg(long, default_value = "https://mainnet.sorobanrpc.com")]
    rpc: String,
    /// Minimum holders (Stellar Expert `trustlines.total`) for a contract token to be included.
    #[arg(long, default_value_t = 100)]
    min_holders: u64,
    /// Stellar Asset Contract baseline rows (top N classic assets by holders).
    #[arg(long, default_value_t = 3)]
    sac_baseline: usize,
    /// Skip the Hubble `contract_token_balance_sources` seed controls.
    #[arg(long)]
    no_hubble_seed: bool,
    #[arg(long, default_value_t = 6)]
    sample_ledgers: usize,
    #[arg(long, default_value_t = 30)]
    trailing_window: u32,
    #[arg(long, default_value_t = 40)]
    max_txs: usize,
    #[arg(long, default_value_t = 3)]
    tip_holders: usize,
    /// Directory for population.json and obs/.
    #[arg(long, default_value = "fixtures/token-invariants/census")]
    fixtures: PathBuf,
    #[arg(long, default_value = ".cache/census")]
    cache: PathBuf,
    /// Keep only the first N tokens of the population (trial runs).
    #[arg(long)]
    limit: Option<usize>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Enumerate the population only (writes <fixtures>/population.json).
    Enumerate(CaptureArgs),
    /// Enumerate and capture observations (network, read-only).
    Capture(CaptureArgs),
    /// Analyze observation files offline; write census.json and census.md.
    Analyze {
        #[arg(long, default_value = "fixtures/token-invariants/census")]
        fixtures: PathBuf,
        #[arg(long, default_value = "census")]
        out: PathBuf,
    },
}

fn cfg(a: &CaptureArgs) -> capture::Config {
    capture::Config {
        rpc_url: a.rpc.clone(),
        min_holders: a.min_holders,
        sac_baseline: a.sac_baseline,
        include_hubble_seed: !a.no_hubble_seed,
        sample_ledgers_per_token: a.sample_ledgers,
        trailing_window: a.trailing_window,
        max_txs_per_token: a.max_txs,
        tip_holders: a.tip_holders,
        obs_dir: a.fixtures.join("obs"),
        cache_dir: a.cache.clone(),
        ..capture::Config::default()
    }
}

fn write_json(p: &Path, v: &impl serde::Serialize) -> Result<(), String> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(p, serde_json::to_string_pretty(v).map_err(|e| e.to_string())? + "\n").map_err(|e| format!("{}: {e}", p.display()))
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.cmd {
        Cmd::Enumerate(a) => {
            let c = cfg(&a);
            let mut http = Http::new(&c.cache_dir);
            let pop = capture::enumerate(&mut http, &c)?;
            eprintln!("population: {} tokens ({} HTTP requests)", pop.tokens.len(), http.requests);
            write_json(&a.fixtures.join("population.json"), &pop)
        }
        Cmd::Capture(a) => {
            let c = cfg(&a);
            let mut http = Http::new(&c.cache_dir);
            let mut pop = capture::enumerate(&mut http, &c)?;
            if let Some(n) = a.limit {
                pop.tokens.truncate(n);
            }
            eprintln!("population: {} tokens", pop.tokens.len());
            write_json(&a.fixtures.join("population.json"), &pop)?;
            // Old observations of tokens no longer in the population would skew the census.
            if let Ok(rd) = std::fs::read_dir(&c.obs_dir) {
                for e in rd.flatten() {
                    std::fs::remove_file(e.path()).ok();
                }
            }
            let written = capture::capture(&mut http, &c, &pop)?;
            eprintln!("wrote {} observation files ({} HTTP requests)", written.len(), http.requests);
            let prov = serde_json::json!({
                "fixture": "fixtures/token-invariants/census/population.json + fixtures/token-invariants/census/obs/*.json",
                "script": "scripts/token-invariants/census.sh -> token-census capture",
                "capturedAt": pop.captured_at,
                "sources": {
                    "population": pop.sources,
                    "rpc": c.rpc_url,
                    "datalake": sik_token_invariants_census::datalake::BASE_URL,
                },
                "parameters": {
                    "minHolders": c.min_holders, "sacBaseline": c.sac_baseline, "hubbleSeed": c.include_hubble_seed,
                    "sampleLedgersPerToken": c.sample_ledgers_per_token, "trailingWindow": c.trailing_window,
                    "maxTxsPerToken": c.max_txs_per_token, "tipHolders": c.tip_holders
                },
                "readOnly": "GET and JSON-RPC read methods only (getHealth, getLedgerEntries, getEvents, simulateTransaction); nothing signed or sent",
                "privateData": "none: public chain data and public API responses only; no keys",
            });
            write_json(&a.fixtures.join("census.provenance.json"), &prov)
        }
        Cmd::Analyze { fixtures, out } => {
            let (pop, obs) = load(&fixtures)?;
            let mut rows: Vec<analyze::Row> = obs.iter().map(analyze::analyze).collect();
            report::sort_rows(&mut rows);
            let doc = report::census_json(pop.as_ref(), &obs, &rows);
            write_json(&out.join("census.json"), &doc)?;
            std::fs::write(out.join("census.md"), report::census_md(&doc, &rows)).map_err(|e| e.to_string())?;
            eprintln!("census: {} tokens -> {}/census.json, census.md", rows.len(), out.display());
            Ok(())
        }
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
