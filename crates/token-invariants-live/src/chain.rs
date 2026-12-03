// SPDX-License-Identifier: Apache-2.0
//! Soroban RPC for one testnet contract run: simulate, sign, submit, wait. Every write goes
//! through [`Chain::call`], and [`Chain::connect`] refuses any network but testnet (G-VALUE).
//! Keys live in memory only and are never printed (G-SECRETS).

use ed25519_dalek::{Signer, SigningKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sik_token_invariants_harness::events::{decode_body, Decoded};
use soroban_sdk::xdr::{
    AccountId, ContractDataDurability, ContractEvent, ContractEventBody, ContractEventType, ContractExecutable, ContractId,
    DecoratedSignature, DiagnosticEvent, Hash, HostFunction, InvokeContractArgs, InvokeHostFunctionOp, LedgerEntryData, LedgerKey,
    LedgerKeyAccount, LedgerKeyContractData, Limits, Memo, MuxedAccount, Operation, OperationBody, Preconditions, PublicKey, ReadXdr,
    ScAddress, ScSymbol, ScVal, SequenceNumber, Signature, SignatureHint, SorobanAuthorizationEntry, SorobanCredentials,
    SorobanTransactionData, Transaction, TransactionEnvelope, TransactionExt, TransactionSignaturePayload,
    TransactionSignaturePayloadTaggedTransaction, TransactionV1Envelope, Uint256, WriteXdr,
};
use std::collections::HashMap;
use std::time::Duration;

pub const TESTNET_PASSPHRASE: &str = "Test SDF Network ; September 2015";
pub const DEFAULT_RPC: &str = "https://soroban-testnet.stellar.org";
const FRIENDBOT: &str = "https://friendbot.stellar.org";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("refusing network {0:?}: this command writes and runs on testnet only (G-VALUE)")]
    NotTestnet(String),
    #[error("rpc: {0}")]
    Rpc(String),
    #[error("{0}")]
    Other(String),
}

fn rpc_err(e: impl std::fmt::Display) -> Error {
    Error::Rpc(e.to_string())
}

pub fn require_testnet(passphrase: &str) -> Result<(), Error> {
    if passphrase == TESTNET_PASSPHRASE {
        Ok(())
    } else {
        Err(Error::NotTestnet(passphrase.to_string()))
    }
}

/// An in-memory ed25519 key.
pub struct Key(SigningKey);

impl Key {
    pub fn random() -> Result<Key, Error> {
        let mut seed = [0u8; 32];
        getrandom::getrandom(&mut seed).map_err(|e| Error::Other(format!("no randomness: {e}")))?;
        Ok(Key(SigningKey::from_bytes(&seed)))
    }

    pub fn from_secret(secret: &str) -> Result<Key, Error> {
        // The error never echoes the input.
        let s = stellar_strkey::ed25519::PrivateKey::from_string(secret.trim())
            .map_err(|_| Error::Other("operator secret is not a valid S... seed".into()))?;
        Ok(Key(SigningKey::from_bytes(&s.0)))
    }

    fn public(&self) -> [u8; 32] {
        self.0.verifying_key().to_bytes()
    }

    pub fn address(&self) -> String {
        stellar_strkey::ed25519::PublicKey(self.public()).to_string()
    }

    fn account_id(&self) -> AccountId {
        AccountId(PublicKey::PublicKeyTypeEd25519(Uint256(self.public())))
    }

    pub fn sc(&self) -> ScAddress {
        ScAddress::Account(self.account_id())
    }

    pub fn val(&self) -> ScVal {
        ScVal::Address(self.sc())
    }

    /// The same account as a muxed destination with multiplexing id `id`.
    pub fn muxed(&self, id: u64) -> ScVal {
        ScVal::Address(ScAddress::MuxedAccount(soroban_sdk::xdr::MuxedEd25519Account { id, ed25519: Uint256(self.public()) }))
    }
}

pub fn contract_address(c: &str) -> Result<ScAddress, Error> {
    let id = stellar_strkey::Contract::from_string(c).map_err(|_| Error::Other(format!("{c:?} is not a C... contract address")))?;
    Ok(ScAddress::Contract(ContractId(Hash(id.0))))
}

/// A simulated call. `error` is the host error text when the contract call failed.
pub struct Simulation {
    pub error: Option<String>,
    pub value: Option<ScVal>,
    /// Who the call needs authorisation from (recording mode); `None` means the source account.
    pub signers: Vec<Option<ScAddress>>,
    /// Events the simulated call emitted from the called contract.
    pub events: Vec<Decoded>,
    auth: Vec<SorobanAuthorizationEntry>,
    data: Option<SorobanTransactionData>,
    resource_fee: u32,
}

impl Simulation {
    pub fn ok(&self) -> bool {
        self.error.is_none()
    }

    /// `N` from `Error(Contract, #N)`.
    pub fn code(&self) -> Option<u32> {
        contract_error_code(self.error.as_deref()?)
    }
}

pub fn contract_error_code(error: &str) -> Option<u32> {
    let rest = &error[error.find("Error(Contract, #")? + "Error(Contract, #".len()..];
    rest[..rest.find(')')?].parse().ok()
}

pub struct Applied {
    pub hash: String,
    pub ledger: u32,
    pub events: Vec<Decoded>,
}

pub struct Chain {
    url: String,
    agent: ureq::Agent,
    sequences: HashMap<[u8; 32], i64>,
    /// Ledger of the last applied transaction: reads older than this are from a lagging node.
    pub min_ledger: u32,
    pub transactions: u32,
}

impl Chain {
    pub fn connect(url: &str) -> Result<Chain, Error> {
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(40)).build();
        let chain = Chain { url: url.to_string(), agent, sequences: HashMap::new(), min_ledger: 0, transactions: 0 };
        let network = chain.rpc("getNetwork", json!({}))?;
        require_testnet(network["passphrase"].as_str().unwrap_or_default())?;
        Ok(chain)
    }

    /// JSON-RPC with retries on transport failures (the shared testnet RPC drops requests now and then).
    fn rpc(&self, method: &str, params: Value) -> Result<Value, Error> {
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let mut last = String::new();
        for attempt in 0..5u64 {
            match self.agent.post(&self.url).send_json(body.clone()) {
                Ok(r) => match r.into_json::<Value>() {
                    Ok(mut v) => {
                        if let Some(e) = v.get("error") {
                            return Err(Error::Rpc(format!("{method}: {e}")));
                        }
                        return Ok(v["result"].take());
                    }
                    Err(e) => last = e.to_string(),
                },
                Err(e) => last = e.to_string(),
            }
            std::thread::sleep(Duration::from_millis(1500 * (attempt + 1)));
        }
        Err(Error::Rpc(format!("{method}: {last}")))
    }

    pub fn latest_ledger(&self) -> Result<u32, Error> {
        let r = self.rpc("getLatestLedger", json!({}))?;
        r["sequence"].as_u64().map(|s| s as u32).ok_or_else(|| Error::Rpc("getLatestLedger: no sequence".into()))
    }

    pub fn wait_past(&self, ledger: u32) -> Result<u32, Error> {
        for _ in 0..90 {
            let now = self.latest_ledger()?;
            if now > ledger {
                return Ok(now);
            }
            std::thread::sleep(Duration::from_secs(2));
        }
        Err(Error::Other(format!("ledger {ledger} did not pass in time")))
    }

    pub fn fund(&mut self, key: &Key) -> Result<(), Error> {
        let url = format!("{FRIENDBOT}?addr={}", key.address());
        let mut last = String::new();
        for attempt in 0..4u64 {
            match self.agent.get(&url).timeout(Duration::from_secs(60)).call() {
                Ok(_) => break,
                Err(e) => last = e.to_string(),
            }
            std::thread::sleep(Duration::from_secs(3 * (attempt + 1)));
        }
        for _ in 0..10 {
            if let Ok(seq) = self.sequence(key) {
                self.sequences.insert(key.public(), seq);
                return Ok(());
            }
            std::thread::sleep(Duration::from_secs(2));
        }
        Err(Error::Other(format!("could not fund {}: {last}", key.address())))
    }

    fn entry(&self, key: &LedgerKey) -> Result<LedgerEntryData, Error> {
        let b64 = key.to_xdr_base64(Limits::none()).map_err(rpc_err)?;
        let r = self.rpc("getLedgerEntries", json!({"keys": [b64]}))?;
        let xdr = r["entries"][0]["xdr"].as_str().ok_or_else(|| Error::Rpc("ledger entry not found".into()))?;
        LedgerEntryData::from_xdr_base64(xdr, Limits::none()).map_err(rpc_err)
    }

    fn sequence(&self, key: &Key) -> Result<i64, Error> {
        match self.entry(&LedgerKey::Account(LedgerKeyAccount { account_id: key.account_id() }))? {
            LedgerEntryData::Account(a) => Ok(a.seq_num.0),
            other => Err(Error::Rpc(format!("not an account entry: {other:?}"))),
        }
    }

    /// SHA-256 of the wasm the deployed contract runs, from its instance entry.
    pub fn wasm_hash(&self, contract: &ScAddress) -> Result<String, Error> {
        let key = LedgerKey::ContractData(LedgerKeyContractData {
            contract: contract.clone(),
            key: ScVal::LedgerKeyContractInstance,
            durability: ContractDataDurability::Persistent,
        });
        let LedgerEntryData::ContractData(d) = self.entry(&key)? else { return Err(Error::Rpc("no contract instance".into())) };
        match d.val {
            ScVal::ContractInstance(i) => match i.executable {
                ContractExecutable::Wasm(h) => Ok(h.0.iter().map(|b| format!("{b:02x}")).collect()),
                ContractExecutable::StellarAsset => Ok("stellar-asset-contract".into()),
            },
            _ => Err(Error::Rpc("not a contract instance".into())),
        }
    }

    fn transaction(
        &self,
        source: &Key,
        sequence: i64,
        op: InvokeContractArgs,
        auth: &[SorobanAuthorizationEntry],
    ) -> Result<Transaction, Error> {
        Ok(Transaction {
            source_account: MuxedAccount::Ed25519(Uint256(source.public())),
            fee: 100,
            seq_num: SequenceNumber(sequence),
            cond: Preconditions::None,
            memo: Memo::None,
            operations: vec![Operation {
                source_account: None,
                body: OperationBody::InvokeHostFunction(InvokeHostFunctionOp {
                    host_function: HostFunction::InvokeContract(op),
                    auth: auth.to_vec().try_into().map_err(rpc_err)?,
                }),
            }]
            .try_into()
            .map_err(rpc_err)?,
            ext: TransactionExt::V0,
        })
    }

    fn invoke_args(contract: &ScAddress, function: &str, args: &[ScVal]) -> Result<InvokeContractArgs, Error> {
        Ok(InvokeContractArgs {
            contract_address: contract.clone(),
            function_name: ScSymbol(function.try_into().map_err(rpc_err)?),
            args: args.to_vec().try_into().map_err(rpc_err)?,
        })
    }

    /// Simulate without signing or sending. Repeats while the answering node is behind our last write.
    pub fn simulate(&mut self, source: &Key, contract: &ScAddress, function: &str, args: &[ScVal]) -> Result<Simulation, Error> {
        let sequence = self.known_sequence(source)? + 1;
        let tx = self.transaction(source, sequence, Self::invoke_args(contract, function, args)?, &[])?;
        let envelope = TransactionEnvelope::Tx(TransactionV1Envelope { tx, signatures: Default::default() });
        let params = json!({"transaction": envelope.to_xdr_base64(Limits::none()).map_err(rpc_err)?});
        for _ in 0..15 {
            let r = self.rpc("simulateTransaction", params.clone())?;
            if (r["latestLedger"].as_u64().unwrap_or(0) as u32) < self.min_ledger {
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
            return parse_simulation(&r, contract);
        }
        Err(Error::Rpc("RPC stayed behind the last applied ledger".into()))
    }

    fn known_sequence(&mut self, key: &Key) -> Result<i64, Error> {
        if let Some(s) = self.sequences.get(&key.public()) {
            return Ok(*s);
        }
        let s = self.sequence(key)?;
        self.sequences.insert(key.public(), s);
        Ok(s)
    }

    /// Sign the simulated call with `source`, submit it and wait. `sim` must be a successful simulation.
    pub fn submit(
        &mut self,
        source: &Key,
        contract: &ScAddress,
        function: &str,
        args: &[ScVal],
        sim: Simulation,
    ) -> Result<Applied, Error> {
        let data = sim.data.ok_or_else(|| Error::Rpc(format!("{function}: simulation returned no footprint")))?;
        let sequence = self.known_sequence(source)? + 1;
        let mut tx = self.transaction(source, sequence, Self::invoke_args(contract, function, args)?, &sim.auth)?;
        tx.fee = sim.resource_fee.saturating_add(1_000_000);
        tx.ext = TransactionExt::V1(data);
        let payload = TransactionSignaturePayload {
            network_id: Hash(Sha256::digest(TESTNET_PASSPHRASE.as_bytes()).into()),
            tagged_transaction: TransactionSignaturePayloadTaggedTransaction::Tx(tx.clone()),
        };
        let hash: [u8; 32] = Sha256::digest(payload.to_xdr(Limits::none()).map_err(rpc_err)?).into();
        let public = source.public();
        let signature = DecoratedSignature {
            hint: SignatureHint([public[28], public[29], public[30], public[31]]),
            signature: Signature(source.0.sign(&hash).to_bytes().to_vec().try_into().map_err(rpc_err)?),
        };
        let envelope = TransactionEnvelope::Tx(TransactionV1Envelope { tx, signatures: vec![signature].try_into().map_err(rpc_err)? });
        let b64 = envelope.to_xdr_base64(Limits::none()).map_err(rpc_err)?;
        let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
        let sent = self.rpc("sendTransaction", json!({"transaction": b64}))?;
        if sent["status"] != "PENDING" && sent["status"] != "DUPLICATE" {
            return Err(Error::Other(format!("{function}: send returned {} {}", sent["status"], sent["errorResultXdr"])));
        }
        for _ in 0..60 {
            std::thread::sleep(Duration::from_millis(1500));
            let r = self.rpc("getTransaction", json!({"hash": hex}))?;
            match r["status"].as_str() {
                Some("SUCCESS") => {
                    let ledger = r["ledger"].as_u64().unwrap_or(0) as u32;
                    self.sequences.insert(public, sequence);
                    self.min_ledger = self.min_ledger.max(ledger);
                    self.transactions += 1;
                    let mut events = vec![];
                    for b64 in r["events"]["contractEventsXdr"][0].as_array().into_iter().flatten() {
                        let e = ContractEvent::from_xdr_base64(b64.as_str().unwrap_or_default(), Limits::none()).map_err(rpc_err)?;
                        events.extend(decoded(&e, contract));
                    }
                    return Ok(Applied { hash: hex, ledger, events });
                }
                Some("FAILED") => return Err(Error::Other(format!("{function}: transaction {hex} failed after a successful simulation"))),
                _ => {}
            }
        }
        Err(Error::Other(format!("{function}: transaction {hex} timed out")))
    }
}

fn decoded(event: &ContractEvent, contract: &ScAddress) -> Option<Decoded> {
    let ScAddress::Contract(want) = contract else { return None };
    if event.type_ != ContractEventType::Contract || event.contract_id.as_ref() != Some(want) {
        return None;
    }
    let ContractEventBody::V0(b) = &event.body;
    let topics: Vec<ScVal> = b.topics.iter().cloned().collect();
    Some(decode_body(&topics, &b.data))
}

fn parse_simulation(r: &Value, contract: &ScAddress) -> Result<Simulation, Error> {
    let mut events = vec![];
    for b64 in r["events"].as_array().into_iter().flatten() {
        let d = DiagnosticEvent::from_xdr_base64(b64.as_str().unwrap_or_default(), Limits::none()).map_err(rpc_err)?;
        events.extend(decoded(&d.event, contract));
    }
    let empty = |error| Simulation { error, value: None, signers: vec![], events: vec![], auth: vec![], data: None, resource_fee: 0 };
    if let Some(e) = r["error"].as_str() {
        return Ok(empty(Some(e.to_string())));
    }
    if !r["restorePreamble"].is_null() {
        return Err(Error::Other("the contract has archived entries; restore them before running".into()));
    }
    let mut auth = vec![];
    for a in r["results"][0]["auth"].as_array().into_iter().flatten() {
        auth.push(SorobanAuthorizationEntry::from_xdr_base64(a.as_str().unwrap_or_default(), Limits::none()).map_err(rpc_err)?);
    }
    let signers = auth
        .iter()
        .map(|a| match &a.credentials {
            SorobanCredentials::SourceAccount => None,
            SorobanCredentials::Address(c) => Some(c.address.clone()),
        })
        .collect();
    let value = r["results"][0]["xdr"].as_str().map(|x| ScVal::from_xdr_base64(x, Limits::none())).transpose().map_err(rpc_err)?;
    let data =
        r["transactionData"].as_str().map(|x| SorobanTransactionData::from_xdr_base64(x, Limits::none())).transpose().map_err(rpc_err)?;
    let resource_fee = r["minResourceFee"].as_str().and_then(|x| x.parse().ok()).unwrap_or(0);
    Ok(Simulation { error: None, value, signers, events, auth, data, resource_fee })
}
