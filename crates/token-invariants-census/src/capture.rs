// SPDX-License-Identifier: Apache-2.0
//! Network stage (read-only): population, RPC reads, event samples, data-lake
//! ledgers, tip reads. Writes `population.json` and one `<contract>.json`
//! observation per token. Never signs, never calls `sendTransaction`.

use crate::datalake;
use crate::drift::{recognise, TokenCtx};
use crate::events;
use crate::net::{utc_now, Http, ReadMethod, Rpc};
use crate::obs::*;
use crate::scval::{b64, from_b64};
use crate::wasm;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use stellar_xdr::{
    ContractDataDurability, ContractExecutable, ContractId, Hash, HostFunction, InvokeContractArgs, InvokeHostFunctionOp, LedgerEntry,
    LedgerEntryData, LedgerKey, LedgerKeyContractCode, LedgerKeyContractData, Memo, MuxedAccount, Operation, OperationBody, Preconditions,
    ScAddress, ScSymbol, ScVal, SequenceNumber, Transaction, TransactionEnvelope, TransactionExt, TransactionV1Envelope, Uint256, VecM,
};

pub const PUBNET_PASSPHRASE: &str = "Public Global Stellar Network ; September 2015";
pub const EXPERT_ASSETS: &str = "https://api.stellar.expert/explorer/public/asset";
pub const HUBBLE_SEED: &str =
    "https://raw.githubusercontent.com/stellar/stellar-dbt-public/master/seeds/contract_token_balance_sources.csv";

#[derive(Debug, Clone)]
pub struct Config {
    pub rpc_url: String,
    pub min_holders: u64,
    pub expert_max_pages: u32,
    pub sac_baseline: usize,
    pub include_hubble_seed: bool,
    pub sample_ledgers_per_token: usize,
    pub trailing_window: u32,
    pub max_txs_per_token: usize,
    pub tip_holders: usize,
    pub obs_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            rpc_url: "https://mainnet.sorobanrpc.com".into(),
            min_holders: 100,
            expert_max_pages: 100,
            sac_baseline: 3,
            include_hubble_seed: true,
            sample_ledgers_per_token: 6,
            trailing_window: 30,
            max_txs_per_token: 40,
            tip_holders: 3,
            obs_dir: PathBuf::from("fixtures/token-invariants/census/obs"),
            cache_dir: PathBuf::from(".cache/census"),
        }
    }
}

fn is_contract_strkey(s: &str) -> bool {
    s.len() == 56 && s.starts_with('C') && s.parse::<ContractId>().is_ok()
}

/// Stellar Expert asset id -> SEP-11 asset string: `XLM` -> `native`, `CODE-ISSUER-n` -> `CODE:ISSUER`.
pub fn expert_asset_to_sep11(a: &str) -> Option<String> {
    if a == "XLM" {
        return Some("native".into());
    }
    let mut p = a.split('-');
    let (code, issuer) = (p.next()?, p.next()?);
    (issuer.len() == 56 && issuer.starts_with('G')).then(|| format!("{code}:{issuer}"))
}

/// Enumerate the population (SPEC 11.2).
pub fn enumerate(http: &mut Http, cfg: &Config) -> Result<Population, String> {
    let mut tokens: BTreeMap<String, PopToken> = BTreeMap::new();
    let mut sac: Vec<PopToken> = vec![];
    let mut cursor = "0".to_string();
    let mut pages = 0;
    let mut stopped: Option<String> = None;
    while pages < cfg.expert_max_pages {
        let url = format!("{EXPERT_ASSETS}?limit=200&sort=trustlines&order=desc&cursor={cursor}");
        // Cached: a re-run the same day reuses pages instead of hitting the API again.
        let v = match http.get_json(&url, true) {
            Ok(v) => v,
            Err(e) => {
                stopped = Some(format!("Stellar Expert paging stopped after {pages} pages: {e}"));
                break;
            }
        };
        pages += 1;
        let recs = v["_embedded"]["records"].as_array().cloned().unwrap_or_default();
        if recs.is_empty() {
            break;
        }
        let mut page_max = 0u64;
        for r in &recs {
            let asset = r["asset"].as_str().unwrap_or("");
            let holders = r["trustlines"]["total"].as_u64().unwrap_or(0);
            page_max = page_max.max(holders);
            if is_contract_strkey(asset) && holders >= cfg.min_holders {
                tokens.insert(
                    asset.to_string(),
                    PopToken {
                        contract: asset.to_string(),
                        holders_reported: Some(holders),
                        code: r["code"].as_str().map(String::from),
                        origin: vec!["stellar-expert".into()],
                        sac_asset: None,
                    },
                );
            } else if sac.len() < cfg.sac_baseline {
                if let (Some(c), Some(a)) = (r["contract"].as_str(), expert_asset_to_sep11(asset)) {
                    sac.push(PopToken {
                        contract: c.to_string(),
                        holders_reported: Some(holders),
                        code: r["code"].as_str().map(String::from),
                        origin: vec!["sac-baseline".into()],
                        sac_asset: Some(a),
                    });
                }
            }
        }
        // The `trustlines` sort is not strictly monotonic across pages (observed 2026-11-03), so stop only
        // once a whole page is well below the threshold.
        if page_max < cfg.min_holders / 2 {
            break;
        }
        let next = v["_links"]["next"]["href"].as_str().unwrap_or("");
        match next.split("cursor=").nth(1) {
            Some(c) => cursor = c.split('&').next().unwrap_or("").to_string(),
            None => break,
        }
    }
    let mut sources = vec![format!("{EXPERT_ASSETS}?sort=trustlines&order=desc ({pages} pages of 200)")];
    if let Some(n) = stopped {
        eprintln!("warn: {n}");
        sources.push(n);
    }
    if cfg.include_hubble_seed {
        if let Some(b) = http.get_bytes(HUBBLE_SEED, false)? {
            sources.push(HUBBLE_SEED.to_string());
            for line in String::from_utf8_lossy(&b).lines().skip(1) {
                let Some(c) = line.split(',').next() else { continue };
                if !is_contract_strkey(c) {
                    continue;
                }
                tokens.entry(c.to_string()).and_modify(|t| t.origin.push("hubble-seed".into())).or_insert_with(|| PopToken {
                    contract: c.to_string(),
                    holders_reported: None,
                    code: line.split(',').nth(6).map(String::from),
                    origin: vec!["hubble-seed".into()],
                    sac_asset: None,
                });
            }
        }
    }
    let mut all: Vec<PopToken> = sac;
    all.extend(tokens.into_values());
    Ok(Population {
        format: crate::POPULATION_FORMAT.into(),
        format_version: "0.1.0".into(),
        captured_at: utc_now(),
        min_holders: cfg.min_holders,
        sources,
        tokens: all,
    })
}

fn sim_envelope(contract: &str, func: &str, args: Vec<ScVal>) -> Result<String, String> {
    let cid: ContractId = contract.parse().map_err(|e| format!("{e:?}"))?;
    let op = Operation {
        source_account: None,
        body: OperationBody::InvokeHostFunction(InvokeHostFunctionOp {
            host_function: HostFunction::InvokeContract(InvokeContractArgs {
                contract_address: ScAddress::Contract(cid),
                function_name: ScSymbol(func.try_into().map_err(|_| "fn name")?),
                args: args.try_into().map_err(|_| "args")?,
            }),
            auth: VecM::default(),
        }),
    };
    let tx = Transaction {
        // All-zero ed25519 key: never signs anything; simulation only (checked to be accepted by the RPC, SPEC 11.5).
        source_account: MuxedAccount::Ed25519(Uint256([0; 32])),
        fee: 100,
        seq_num: SequenceNumber(0),
        cond: Preconditions::None,
        memo: Memo::None,
        operations: vec![op].try_into().map_err(|_| "ops")?,
        ext: TransactionExt::V0,
    };
    Ok(b64(&TransactionEnvelope::Tx(TransactionV1Envelope { tx, signatures: VecM::default() })))
}

pub fn simulate(rpc: &mut Rpc, contract: &str, func: &str, args: Vec<ScVal>) -> SimResult {
    let env = match sim_envelope(contract, func, args) {
        Ok(e) => e,
        Err(e) => return SimResult { ok: false, retval_xdr: None, error: Some(e), latest_ledger: None },
    };
    match rpc.call(ReadMethod::SimulateTransaction, json!({"transaction": env})) {
        Err(e) => SimResult { ok: false, retval_xdr: None, error: Some(e), latest_ledger: None },
        Ok(v) => {
            let latest = v["latestLedger"].as_u64().map(|x| x as u32);
            if let Some(err) = v["error"].as_str() {
                let short: String = err.chars().take(400).collect();
                return SimResult { ok: false, retval_xdr: None, error: Some(short), latest_ledger: latest };
            }
            let ret = v["results"][0]["xdr"].as_str().map(String::from);
            SimResult { ok: ret.is_some(), retval_xdr: ret, error: None, latest_ledger: latest }
        }
    }
}

fn get_entries(rpc: &mut Rpc, keys: &[String]) -> Result<(Vec<Value>, Option<u32>), String> {
    let v = rpc.call(ReadMethod::GetLedgerEntries, json!({"keys": keys}))?;
    Ok((v["entries"].as_array().cloned().unwrap_or_default(), v["latestLedger"].as_u64().map(|x| x as u32)))
}

fn read_executable(rpc: &mut Rpc, contract: &str) -> Executable {
    let mut ex = Executable { kind: "error".into(), wasm_hash: None, wasm_size: None, spec_xdr: None, meta: vec![], error: None };
    let cid: ContractId = match contract.parse() {
        Ok(c) => c,
        Err(e) => {
            ex.error = Some(format!("{e:?}"));
            return ex;
        }
    };
    let key = LedgerKey::ContractData(LedgerKeyContractData {
        contract: ScAddress::Contract(cid),
        key: ScVal::LedgerKeyContractInstance,
        durability: ContractDataDurability::Persistent,
    });
    let entries = match get_entries(rpc, &[b64(&key)]) {
        Ok((e, _)) => e,
        Err(e) => {
            ex.error = Some(e);
            return ex;
        }
    };
    let Some(x) = entries.first().and_then(|e| e["xdr"].as_str()) else {
        ex.kind = "missing".into();
        return ex;
    };
    let exe = match from_b64::<LedgerEntryData>(x) {
        Ok(LedgerEntryData::ContractData(cd)) => match cd.val {
            ScVal::ContractInstance(i) => i.executable,
            _ => {
                ex.error = Some("instance entry without ContractInstance value".into());
                return ex;
            }
        },
        other => {
            ex.error = Some(format!("unexpected instance entry: {:?}", other.err()));
            return ex;
        }
    };
    let hash: Hash = match exe {
        ContractExecutable::StellarAsset => {
            ex.kind = "stellar-asset".into();
            return ex;
        }
        ContractExecutable::Wasm(h) => h,
        ContractExecutable::ExternalRef(_) => {
            ex.kind = "external-ref".into();
            return ex;
        }
    };
    ex.kind = "wasm".into();
    ex.wasm_hash = Some(hex::encode(hash.0));
    let ck = LedgerKey::ContractCode(LedgerKeyContractCode { hash });
    match get_entries(rpc, &[b64(&ck)]) {
        Ok((e, _)) => {
            let code = e.first().and_then(|e| e["xdr"].as_str()).and_then(|x| from_b64::<LedgerEntryData>(x).ok());
            match code {
                Some(LedgerEntryData::ContractCode(c)) => {
                    let bytes = c.code.to_vec();
                    ex.wasm_size = Some(bytes.len());
                    match wasm::custom_sections(&bytes) {
                        Ok(s) => {
                            ex.spec_xdr = wasm::section(&s, "contractspecv0").map(|p| {
                                use base64::Engine as _;
                                base64::engine::general_purpose::STANDARD.encode(p)
                            });
                            ex.meta = wasm::section(&s, "contractmetav0").map(wasm::meta_entries).unwrap_or_default();
                        }
                        Err(e) => ex.error = Some(e),
                    }
                }
                _ => ex.error = Some("code entry missing (archived?)".into()),
            }
        }
        Err(e) => ex.error = Some(e),
    }
    ex
}

fn rpc_events(rpc: &mut Rpc, contract: &str, start: u32, limit: u32) -> Result<Vec<RawEvent>, String> {
    let v = rpc.call(
        ReadMethod::GetEvents,
        json!({"startLedger": start, "filters": [{"type": "contract", "contractIds": [contract]}], "pagination": {"limit": limit}}),
    )?;
    Ok(v["events"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|e| RawEvent {
            ledger: e["ledger"].as_u64().unwrap_or(0) as u32,
            tx_hash: e["txHash"].as_str().unwrap_or("").to_string(),
            topics_xdr: e["topic"].as_array().map(|t| t.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
            data_xdr: e["value"].as_str().unwrap_or("").to_string(),
            in_successful_call: e["inSuccessfulContractCall"].as_bool().unwrap_or(true),
        })
        .collect())
}

/// Lower bound from "startLedger must be within the ledger range: A - B".
fn range_floor(err: &str) -> Option<u32> {
    let tail = err.split("ledger range:").nth(1)?;
    tail.trim().split(|c: char| !c.is_ascii_digit()).find(|x| !x.is_empty())?.parse().ok()
}

fn is_sep41_event(e: &RawEvent) -> bool {
    e.topics_xdr
        .first()
        .and_then(|t| from_b64::<ScVal>(t).ok())
        .and_then(|v| crate::scval::symbol_of(&v))
        .is_some_and(|s| events::SEP41_NAMES.contains(&s.as_str()))
}

/// Up to `k` ledgers spread evenly over the sorted distinct list.
pub fn spread(ledgers: &BTreeSet<u32>, k: usize) -> Vec<u32> {
    let v: Vec<u32> = ledgers.iter().copied().collect();
    if v.len() <= k {
        return v;
    }
    (0..k).map(|i| v[i * (v.len() - 1) / (k.max(2) - 1)]).collect::<BTreeSet<_>>().into_iter().collect()
}

struct Partial {
    token: PopToken,
    executable: Executable,
    decimals: SimResult,
    name: SimResult,
    symbol: SimResult,
    rpc_events: Vec<RawEvent>,
    sample: Vec<u32>,
    notes: Vec<String>,
}

/// Capture every token of the population; write one observation file each. Returns the paths written.
pub fn capture(http: &mut Http, cfg: &Config, pop: &Population) -> Result<Vec<PathBuf>, String> {
    let mut rpc = Rpc { http, url: cfg.rpc_url.clone() };
    let health = rpc.call(ReadMethod::GetHealth, json!({}))?;
    let latest = health["latestLedger"].as_u64().ok_or("getHealth: no latestLedger")? as u32;
    let oldest = health["oldestLedger"].as_u64().ok_or("getHealth: no oldestLedger")? as u32;
    eprintln!("rpc {}: ledgers {oldest}..{latest}", cfg.rpc_url);

    let mut parts = vec![];
    for (n, t) in pop.tokens.iter().enumerate() {
        eprintln!("[{}/{}] {} {}", n + 1, pop.tokens.len(), t.contract, t.code.as_deref().unwrap_or(""));
        let executable = read_executable(&mut rpc, &t.contract);
        let decimals = simulate(&mut rpc, &t.contract, "decimals", vec![]);
        let name = simulate(&mut rpc, &t.contract, "name", vec![]);
        let symbol = simulate(&mut rpc, &t.contract, "symbol", vec![]);
        let mut notes = vec![];
        let mut evs = vec![];
        // The retention window slides about one ledger per 5-6 s while the run proceeds, so re-read it per token
        // and, if the start still fell out of range, retry once from the bound the RPC reports.
        let (cur_oldest, cur_latest) = match rpc.call(ReadMethod::GetHealth, json!({})) {
            Ok(h) => (
                h["oldestLedger"].as_u64().map(|x| x as u32).unwrap_or(oldest),
                h["latestLedger"].as_u64().map(|x| x as u32).unwrap_or(latest),
            ),
            Err(_) => (oldest, latest),
        };
        for start in [cur_oldest + 30, cur_latest.saturating_sub(3000)] {
            let mut r = rpc_events(&mut rpc, &t.contract, start, 50);
            if let Err(e) = &r {
                if let Some(lo) = range_floor(e) {
                    r = rpc_events(&mut rpc, &t.contract, lo + 30, 50);
                }
            }
            match r {
                Ok(mut e) => evs.append(&mut e),
                Err(e) => notes.push(format!("getEvents from {start}: {e}")),
            }
        }
        let mut seen = BTreeSet::new();
        evs.retain(|e| seen.insert((e.ledger, e.tx_hash.clone(), e.topics_xdr.clone(), e.data_xdr.clone())));
        let sep41: BTreeSet<u32> = evs.iter().filter(|e| is_sep41_event(e)).map(|e| e.ledger).collect();
        let sample = if sep41.is_empty() {
            spread(&evs.iter().map(|e| e.ledger).collect(), cfg.sample_ledgers_per_token / 2)
        } else {
            spread(&sep41, cfg.sample_ledgers_per_token)
        };
        parts.push(Partial { token: t.clone(), executable, decimals, name, symbol, rpc_events: evs, sample, notes });
    }

    // Data lake: newest exported ledger at or below the RPC tip, then the union of samples + trailing window.
    let mut end = latest;
    let mut found = false;
    for _ in 0..40 {
        if datalake::fetch(rpc.http, end)?.is_some() {
            found = true;
            break;
        }
        end = end.saturating_sub(5);
    }
    if !found {
        return Err("data lake: no exported ledger found near the RPC tip".into());
    }
    let window: Vec<u32> = (end + 1 - cfg.trailing_window..=end).collect();
    let mut want: BTreeSet<u32> = window.iter().copied().collect();
    for p in &parts {
        want.extend(p.sample.iter().copied());
    }
    let ctxs: Vec<TokenCtx> =
        parts.iter().map(|p| TokenCtx { contract: p.token.contract.clone(), sac_asset: p.token.sac_asset.clone() }).collect();
    let mut per_token: BTreeMap<String, Vec<TxObs>> = BTreeMap::new();
    let mut read: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    eprintln!("data lake: {} ledgers (trailing window {}..={end})", want.len(), end + 1 - cfg.trailing_window);
    for (i, seq) in want.iter().enumerate() {
        if i % 25 == 0 {
            eprintln!("  ledger {}/{}: {seq}", i + 1, want.len());
        }
        let Some(m) = datalake::fetch(rpc.http, *seq)? else {
            eprintln!("  ledger {seq}: not in data lake");
            continue;
        };
        for p in &parts {
            if window.contains(seq) || p.sample.contains(seq) {
                read.entry(p.token.contract.clone()).or_default().push(*seq);
            }
        }
        for (c, mut txs) in datalake::extract(&m, &ctxs) {
            let in_scope = parts.iter().find(|p| p.token.contract == c).is_some_and(|p| window.contains(seq) || p.sample.contains(seq));
            if in_scope {
                per_token.entry(c).or_default().append(&mut txs);
            }
        }
    }

    std::fs::create_dir_all(&cfg.obs_dir).map_err(|e| e.to_string())?;
    let mut written = vec![];
    for (p, ctx) in parts.into_iter().zip(ctxs.iter()) {
        let all = per_token.remove(&p.token.contract).unwrap_or_default();
        let (txs, truncated) = cap_txs(all, cfg.max_txs_per_token);
        // Tip: holders whose balance entry the sample touched.
        let mut holders: Vec<(String, String)> = vec![];
        for t in &txs {
            for c in &t.changes {
                let e = c.post_xdr.as_ref().or(c.pre_xdr.as_ref()).and_then(|x| from_b64::<LedgerEntry>(x).ok());
                if let Some(b) = e.and_then(|e| recognise(ctx, &e.data)) {
                    let native_g = ctx.is_native() && b.holder.starts_with('G');
                    if !native_g && !holders.iter().any(|(h, _)| *h == b.holder) && holders.len() < cfg.tip_holders {
                        holders.push((b.holder, c.key_xdr.clone()));
                    }
                }
            }
        }
        let mut tip = vec![];
        if !holders.is_empty() {
            let keys: Vec<String> = holders.iter().map(|(_, k)| k.clone()).collect();
            let (entries, latest_ledger) = get_entries(&mut rpc, &keys).unwrap_or_default();
            for (h, k) in holders {
                let found = entries.iter().find(|e| e["key"].as_str() == Some(k.as_str()));
                let addr: Result<ScAddress, _> = h.parse();
                let balance = match addr {
                    Ok(a) => simulate(&mut rpc, &p.token.contract, "balance", vec![ScVal::Address(a)]),
                    Err(e) => SimResult { ok: false, retval_xdr: None, error: Some(format!("{e:?}")), latest_ledger: None },
                };
                tip.push(TipObs {
                    holder: h,
                    balance,
                    key_xdr: k,
                    entry_xdr: found.and_then(|e| e["xdr"].as_str().map(String::from)),
                    entry_last_modified: found.and_then(|e| e["lastModifiedLedgerSeq"].as_u64().map(|x| x as u32)),
                    latest_ledger,
                });
            }
        }
        let obs = TokenObs {
            format: crate::OBS_FORMAT.into(),
            format_version: crate::OBS_FORMAT_VERSION.into(),
            provenance: Provenance {
                captured_at: utc_now(),
                tool: format!("token-census {}", env!("CARGO_PKG_VERSION")),
                rpc_url: cfg.rpc_url.clone(),
                datalake_url: datalake::BASE_URL.into(),
                network_passphrase: PUBNET_PASSPHRASE.into(),
                rpc_oldest_ledger: oldest,
                rpc_latest_ledger: latest,
                ledgers_read: read.remove(&p.token.contract).unwrap_or_default(),
                txs_truncated: truncated,
                notes: p.notes,
            },
            token: p.token,
            executable: p.executable,
            decimals: p.decimals,
            name: p.name,
            symbol: p.symbol,
            rpc_events: p.rpc_events,
            txs,
            tip,
        };
        let path = cfg.obs_dir.join(format!("{}.json", obs.token.contract));
        std::fs::write(&path, serde_json::to_string_pretty(&obs).map_err(|e| e.to_string())? + "\n").map_err(|e| e.to_string())?;
        written.push(path);
    }
    Ok(written)
}

/// Keep at most `max` transactions, spread across ledgers (per-ledger share first, then fill), in ledger order.
pub fn cap_txs(all: Vec<TxObs>, max: usize) -> (Vec<TxObs>, u32) {
    if all.len() <= max {
        return (all, 0);
    }
    let total = all.len();
    let mut by_ledger: BTreeMap<u32, Vec<TxObs>> = BTreeMap::new();
    for t in all {
        by_ledger.entry(t.ledger).or_default().push(t);
    }
    let share = (max / by_ledger.len()).max(1);
    let mut kept = vec![];
    let mut rest = vec![];
    for (_, v) in by_ledger {
        for (i, t) in v.into_iter().enumerate() {
            if i < share {
                kept.push(t)
            } else {
                rest.push(t)
            }
        }
    }
    kept.truncate(max);
    let room = max - kept.len();
    kept.extend(rest.into_iter().take(room));
    kept.sort_by_key(|t| t.ledger);
    let n = kept.len();
    (kept, (total - n) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expert_ids_and_spread() {
        assert_eq!(expert_asset_to_sep11("XLM").as_deref(), Some("native"));
        assert_eq!(
            expert_asset_to_sep11("USDC-GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN-1").as_deref(),
            Some("USDC:GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN")
        );
        assert!(is_contract_strkey("CAS3FL6TLZKDGGSISDBWGGPXT3NRR4DYTZD7YOD3HMYO6LTJUVGRVEAM"));
        assert!(!is_contract_strkey("CENTUS-GBX"));
        let s: BTreeSet<u32> = (1..=100).collect();
        assert_eq!(spread(&s, 4), vec![1, 34, 67, 100]);
        assert_eq!(spread(&[5u32, 6].into_iter().collect(), 6), vec![5, 6]);
        let e = r#"getEvents error: {"code":-32600,"message":"startLedger must be within the ledger range: 65172075 - 65293034"}"#;
        assert_eq!(range_floor(e), Some(65_172_075));
        assert_eq!(range_floor("other"), None);
    }

    #[test]
    fn envelope_is_valid_xdr() {
        let e = sim_envelope("CAS3FL6TLZKDGGSISDBWGGPXT3NRR4DYTZD7YOD3HMYO6LTJUVGRVEAM", "decimals", vec![]).unwrap();
        let back: TransactionEnvelope = from_b64(&e).unwrap();
        assert!(matches!(back, TransactionEnvelope::Tx(_)));
    }
}
