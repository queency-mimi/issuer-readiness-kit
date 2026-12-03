// SPDX-License-Identifier: Apache-2.0
//! `token-invariants` command line (SPEC section 7).

use clap::{Parser, Subcommand};
use sik_token_invariants_live as live;
use sik_token_invariants_spec::{catalogue, pack, scenario_pack};
use std::process::ExitCode;

const SCHEMA: &str = include_str!("../../../schemas/token-invariants/invariant-pack.schema.json");

#[derive(Parser)]
#[command(
    name = "token-invariants",
    version,
    about = "Property/invariant packs for SEP-41, SEP-57 and OpenZeppelin allowlist/blocklist tokens"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List the invariant catalogue.
    List {
        /// Restrict to one pack: sep41-core | sep57-trex | oz-allowlist | oz-blocklist
        #[arg(long)]
        pack: Option<String>,
        /// table | md
        #[arg(long, default_value = "table")]
        format: String,
    },
    /// Export a pack as JSON (invariant-pack format) to stdout.
    Export {
        #[arg(long)]
        pack: String,
    },
    /// Export the whole catalogue as one ScenarioPack (the kit's shared format) to stdout.
    ExportScenarios,
    /// Check an exported pack file: parses, `contentHash` matches, ids exist in the catalogue.
    Validate { file: std::path::PathBuf },
    /// Print the invariant-pack JSON Schema.
    Schema,
    /// Run sep41-core / sep57-trex against a SEP-57 token deployed on testnet, over Soroban RPC.
    /// Sends transactions from throwaway accounts and the token's operator.
    Run {
        /// sep41-core and/or sep57-trex (repeatable)
        #[arg(long = "pack", required = true)]
        packs: Vec<String>,
        #[arg(long)]
        contract: String,
        /// Identity verifier offering `set_verified` and `set_recovery`
        #[arg(long)]
        registry: String,
        /// Only `testnet` is accepted (G-VALUE)
        #[arg(long, default_value = "testnet")]
        network: String,
        #[arg(long, default_value = live::DEFAULT_RPC)]
        rpc_url: String,
        /// Environment variable holding the operator's S... seed. The seed is never printed.
        #[arg(long, default_value = "TOKEN_INVARIANTS_OPERATOR_SECRET")]
        operator_secret_env: String,
        /// Write the JSON report here
        #[arg(long)]
        out: Option<std::path::PathBuf>,
    },
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.cmd {
        Cmd::Schema => {
            print!("{SCHEMA}");
            Ok(())
        }
        Cmd::List { pack, format } => {
            let rows = catalogue::CATALOGUE.iter().filter(|i| pack.as_deref().is_none_or(|p| p == i.pack));
            for i in rows {
                if format == "md" {
                    println!(
                        "| {} | {} | {} | {} | {} | {} |",
                        i.id,
                        i.title,
                        i.basis.as_str(),
                        i.level.as_str(),
                        i.status.as_str(),
                        i.pack
                    );
                } else {
                    println!(
                        "{:<10} {:<12} {:<11} {:<6} {:<12} {}",
                        i.id,
                        i.pack,
                        i.basis.as_str(),
                        i.level.as_str(),
                        i.status.as_str(),
                        i.title
                    );
                }
            }
            Ok(())
        }
        Cmd::Export { pack: p } => {
            let doc = pack::export(&p).map_err(|e| e.to_string())?;
            println!("{}", serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?);
            Ok(())
        }
        Cmd::ExportScenarios => {
            println!("{}", serde_json::to_string_pretty(&scenario_pack::scenario_pack()).map_err(|e| e.to_string())?);
            Ok(())
        }
        Cmd::Validate { file } => {
            let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let doc: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            if doc["format"] != pack::FORMAT {
                return Err(format!("format is {}, expected {}", doc["format"], pack::FORMAT));
            }
            if !pack::verify_hash(&doc) {
                return Err("contentHash does not match".to_string());
            }
            for i in doc["invariants"].as_array().ok_or("invariants is not an array")? {
                let id = i["id"].as_str().ok_or("invariant without id")?;
                if catalogue::find(id).is_none() {
                    return Err(format!("unknown invariant id {id}"));
                }
            }
            println!("ok {}", doc["contentHash"].as_str().unwrap_or(""));
            Ok(())
        }
        Cmd::Run { packs, contract, registry, network, rpc_url, operator_secret_env, out } => {
            if network != "testnet" {
                return Err(format!("network {network:?} refused: run writes transactions and supports testnet only (G-VALUE)"));
            }
            let secret = std::env::var(&operator_secret_env)
                .map_err(|_| format!("set {operator_secret_env} to the operator's secret seed (testnet)"))?;
            let operator = live::Key::from_secret(&secret).map_err(|e| e.to_string())?;
            let target = live::Target { contract, registry, operator };
            let report = live::run(&rpc_url, target, &packs).map_err(|e| e.to_string())?;
            for r in &report.results {
                println!("{:<11} {:<10} {}", r.status.as_str().to_uppercase(), r.id, r.note);
            }
            let s = &report.json["summary"];
            println!("{} pass, {} fail, {} not checked", s["pass"], s["fail"], s["notChecked"]);
            if let Some(path) = out {
                let text = serde_json::to_string_pretty(&report.json).map_err(|e| e.to_string())?;
                std::fs::write(&path, text + "\n").map_err(|e| format!("{}: {e}", path.display()))?;
            }
            match report.aborted {
                Some(why) => Err(format!("run stopped: {why}")),
                None if report.failed => Err("invariants failed".to_string()),
                None => Ok(()),
            }
        }
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
