// SPDX-License-Identifier: Apache-2.0
//! `token-invariants` command line (SPEC section 7).

use clap::{Parser, Subcommand};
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
    /// Run the invariants against a deployed token (testnet/fork). Not implemented.
    Run {
        #[arg(long)]
        pack: String,
        #[arg(long)]
        contract: String,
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
        Cmd::Run { .. } => Err("E_NOT_IMPLEMENTED: run against a deployed token is INV-022 (testnet) / INV-023 (fork)".to_string()),
    }
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(if e.starts_with("E_NOT_IMPLEMENTED") { 70 } else { 1 })
        }
    }
}
