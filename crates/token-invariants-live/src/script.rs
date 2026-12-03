// SPDX-License-Identifier: Apache-2.0
//! The scripted sequence, its state checks, cleanup and the report.

use crate::chain::{contract_address, Chain, Error, Key, Simulation};
use serde_json::{json, Value};
use sik_token_invariants_harness::events::{matches, Data, Decoded};
use sik_token_invariants_harness::{Action, Model, ACTORS};
use sik_token_invariants_spec::catalogue;
use soroban_sdk::xdr::{Int128Parts, ScAddress, ScVal};
use std::collections::{BTreeMap, BTreeSet};

pub const PACKS: [&str; 2] = ["sep41-core", "sep57-trex"];

// Error codes of OZ stellar-tokens 0.7.1 (the same ones the local harness asserts).
const ERR_FROZEN: u32 = 302;
const ERR_FREE: u32 = 303;
const ERR_IDENTITY: u32 = 304;
const ERR_PAUSED: u32 = 1000;

const A: usize = 0;
const B: usize = 1;
const C: usize = 2;
/// The fourth actor: spender, and the recovery target at the end.
const S: usize = 3;

pub struct Target {
    pub contract: String,
    /// Identity verifier with the fixture functions `set_verified` and `set_recovery`.
    pub registry: String,
    pub operator: Key,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Pass,
    Fail,
    NotChecked,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Pass => "pass",
            Status::Fail => "fail",
            Status::NotChecked => "not-checked",
        }
    }
}

pub struct Outcome {
    pub id: &'static str,
    pub pack: &'static str,
    pub status: Status,
    pub note: String,
    /// Transactions that exercised it (empty when it rests on simulations or reads only).
    pub transactions: Vec<String>,
}

pub struct Report {
    pub json: Value,
    pub results: Vec<Outcome>,
    pub failed: bool,
    /// Why the script stopped early, if it did (a violation, or an RPC/runner error).
    pub aborted: Option<String>,
}

enum Stop {
    Violation(&'static str, String),
    Infra(Error),
}

impl From<Error> for Stop {
    fn from(e: Error) -> Stop {
        Stop::Infra(e)
    }
}

type Step = Result<(), Stop>;

fn violation(id: &'static str, detail: impl Into<String>) -> Stop {
    Stop::Violation(id, detail.into())
}

fn i(x: i128) -> ScVal {
    ScVal::I128(Int128Parts { hi: (x >> 64) as i64, lo: x as u64 })
}

fn as_i128(v: Option<&ScVal>) -> Option<i128> {
    match v {
        Some(ScVal::I128(p)) => Some(((p.hi as i128) << 64) | p.lo as i128),
        _ => None,
    }
}

fn ev(name: &str, addrs: &[&ScAddress], data: Data) -> Decoded {
    Decoded {
        name: name.to_string(),
        addrs: addrs.iter().map(|a| (*a).clone()).collect(),
        data,
        extra_topics: 0,
        to_muxed_id: None,
        map_form: false,
        flags: vec![],
    }
}

fn frozen_event(who: &ScAddress, frozen: bool) -> Decoded {
    let mut e = ev("address_frozen", &[who], Data::Empty);
    e.flags = vec![frozen];
    e
}

#[derive(Clone, Copy)]
enum By {
    Operator,
    Actor(usize),
}

#[derive(Clone, Copy, PartialEq)]
enum On {
    Token,
    Registry,
}

struct Run {
    chain: Chain,
    token: ScAddress,
    registry: ScAddress,
    operator: Key,
    actors: Vec<Key>,
    /// Funded, never verified, never holds the token, not the operator.
    stranger: Key,
    model: Model,
    /// Balances rebuilt from the events the token emitted (IV-EVT-07).
    replay: [i128; ACTORS],
    pairs: BTreeSet<(usize, usize)>,
    supply0: i128,
    meta0: Vec<ScVal>,
    seen: BTreeMap<&'static str, Vec<String>>,
    /// Event-shape failures. The state was still right, so the run goes on.
    failed: BTreeMap<&'static str, String>,
}

impl Run {
    fn mark(&mut self, ids: &[&'static str], tx: Option<&str>) {
        for id in ids {
            let v = self.seen.entry(id).or_default();
            if let Some(h) = tx {
                if !v.iter().any(|x| x == h) {
                    v.push(h.to_string());
                }
            }
        }
    }

    fn address(&self, actor: usize) -> ScAddress {
        self.actors[actor].sc()
    }

    fn val(&self, actor: usize) -> ScVal {
        self.actors[actor].val()
    }

    fn op(&self) -> ScVal {
        self.operator.val()
    }

    fn simulate(&mut self, by: By, on: On, function: &str, args: &[ScVal]) -> Result<Simulation, Stop> {
        let contract = if on == On::Token { &self.token } else { &self.registry };
        let key = match by {
            By::Operator => &self.operator,
            By::Actor(n) => &self.actors[n],
        };
        Ok(self.chain.simulate(key, contract, function, args)?)
    }

    /// The call must succeed with `by` as the only authoriser and emit exactly `want`.
    /// Returns the return value of the simulated call.
    fn ok(
        &mut self,
        ids: &[&'static str],
        by: By,
        on: On,
        function: &str,
        args: &[ScVal],
        want: &[Decoded],
    ) -> Result<Option<ScVal>, Stop> {
        let id = ids[0];
        let sim = self.simulate(by, on, function, args)?;
        if let Some(e) = &sim.error {
            return Err(violation(id, format!("{function} should succeed but failed: {}", first_line(e))));
        }
        let auth_id = if matches!(by, By::Operator) { "IV-T57-12" } else { "IV-S41-17" };
        if sim.signers != [None] {
            return Err(violation(
                auth_id,
                format!("{function}: expected only the caller to authorise, got {} entries", sim.signers.len()),
            ));
        }
        let value = sim.value.clone();
        let contract = if on == On::Token { &self.token } else { &self.registry };
        let key = match by {
            By::Operator => &self.operator,
            By::Actor(n) => &self.actors[n],
        };
        let applied = self.chain.submit(key, contract, function, args, sim)?;
        if on == On::Token {
            let same = applied.events.len() == want.len()
                && applied.events.iter().zip(want).all(|(o, w)| matches(o, w) && (w.flags.is_empty() || o.flags == w.flags));
            if !same {
                let detail = format!("{function}: expected events [{}], the token emitted [{}]", describe(want), describe(&applied.events));
                eprintln!("[run] FAIL {id} {detail}");
                self.failed.entry(id).or_insert(detail);
            }
            self.replay_events(&applied.events);
            let hash = applied.hash.clone();
            // Only the first id carries an event failure; the others rest on outcome and state.
            self.mark(ids, Some(&hash));
            self.mark(&[auth_id], Some(&hash));
        }
        eprintln!("[run] ledger {} {function} ok ({})", applied.ledger, ids.join(" "));
        Ok(value)
    }

    /// The call must be rejected (with contract error `code`, when the standard behaviour pins one).
    fn rejected(&mut self, ids: &[&'static str], by: By, function: &str, args: &[ScVal], code: Option<u32>) -> Step {
        let sim = self.simulate(by, On::Token, function, args)?;
        if sim.ok() {
            return Err(violation(ids[0], format!("{function} should be rejected but the simulation succeeded")));
        }
        if let (Some(want), Some(got)) = (code, sim.code()) {
            if want != got {
                return Err(violation(ids[0], format!("{function}: rejected with contract error {got}, expected {want}")));
            }
        }
        self.mark(ids, None);
        eprintln!("[run] {function} rejected as expected ({})", ids.join(" "));
        Ok(())
    }

    fn replay_events(&mut self, events: &[Decoded]) {
        let index = |a: &ScAddress| (0..ACTORS).find(|n| &self.actors[*n].sc() == a);
        let mut delta = [0i128; ACTORS];
        for e in events {
            let Data::Amount(x) = e.data else { continue };
            let from_to = |n: usize| e.addrs.get(n).and_then(&index);
            match e.name.as_str() {
                "transfer" => {
                    if let Some(f) = from_to(0) {
                        delta[f] -= x;
                    }
                    if let Some(t) = from_to(1) {
                        delta[t] += x;
                    }
                }
                "mint" => {
                    if let Some(t) = from_to(0) {
                        delta[t] += x;
                    }
                }
                "burn" | "clawback" => {
                    if let Some(f) = from_to(0) {
                        delta[f] -= x;
                    }
                }
                _ => {}
            }
        }
        for (r, d) in self.replay.iter_mut().zip(delta) {
            *r += d;
        }
    }

    /// A read by simulation. A read that fails or emits an event is a violation.
    fn read(&mut self, function: &str, args: &[ScVal]) -> Result<ScVal, Stop> {
        let sim = self.simulate(By::Operator, On::Token, function, args)?;
        if let Some(e) = &sim.error {
            return Err(violation("IV-S41-22", format!("{function} failed: {}", first_line(e))));
        }
        if !sim.events.is_empty() {
            return Err(violation("IV-S41-22", format!("{function} emitted an event")));
        }
        sim.value.ok_or_else(|| violation("IV-S41-22", format!("{function} returned nothing")))
    }

    fn read_i128(&mut self, function: &str, args: &[ScVal]) -> Result<i128, Stop> {
        let v = self.read(function, args)?;
        as_i128(Some(&v)).ok_or_else(|| violation("IV-S41-22", format!("{function} did not return an i128")))
    }

    fn read_bool(&mut self, function: &str, args: &[ScVal]) -> Result<bool, Stop> {
        match self.read(function, args)? {
            ScVal::Bool(b) => Ok(b),
            other => Err(violation("IV-S41-22", format!("{function} did not return a bool: {other:?}"))),
        }
    }

    fn metadata(&mut self) -> Result<Vec<ScVal>, Stop> {
        Ok(vec![self.read("decimals", &[])?, self.read("name", &[])?, self.read("symbol", &[])?])
    }

    /// Balances, supply and every allowance touched so far must equal the model.
    fn check(&mut self, id: &'static str) -> Step {
        self.model.ledger = self.chain.latest_ledger()?;
        for n in 0..ACTORS {
            let balance = self.read_i128("balance", &[self.val(n)])?;
            if balance < 0 {
                return Err(violation("IV-S41-03", format!("balance of actor {n} is {balance}")));
            }
            if balance != self.model.balances[n] {
                return Err(violation(id, format!("balance of actor {n} is {balance}, model says {}", self.model.balances[n])));
            }
        }
        for (from, spender) in self.pairs.clone() {
            let al = self.read_i128("allowance", &[self.val(from), self.val(spender)])?;
            if al != self.model.allowance(from, spender) {
                return Err(violation(
                    id,
                    format!("allowance({from},{spender}) is {al}, model says {}", self.model.allowance(from, spender)),
                ));
            }
        }
        let supply = self.read_i128("total_supply", &[])?;
        if supply != self.supply0 + self.model.supply {
            return Err(violation("IV-T57-01", format!("total_supply is {supply}, expected {} + {}", self.supply0, self.model.supply)));
        }
        self.mark(&["IV-S41-03", "IV-S41-20", "IV-S41-22", "IV-T57-01"], None);
        Ok(())
    }

    /// A SEP-41 action the model understands: execute, check events, apply, compare state.
    fn token_action(&mut self, ids: &[&'static str], a: Action) -> Step {
        self.model.ledger = self.chain.latest_ledger()?;
        let (by, function, args, want) = match a {
            Action::Mint { to, amount } => {
                (By::Operator, "mint", vec![self.val(to), i(amount), self.op()], ev("mint", &[&self.address(to)], Data::Amount(amount)))
            }
            Action::Transfer { from, to, amount } => (
                By::Actor(from),
                "transfer",
                vec![self.val(from), self.val(to), i(amount)],
                ev("transfer", &[&self.address(from), &self.address(to)], Data::Amount(amount)),
            ),
            Action::TransferMuxed { from, to, id, amount } => {
                let mut want = ev("transfer", &[&self.address(from), &self.address(to)], Data::Amount(amount));
                want.to_muxed_id = Some(format!("u64:{id}"));
                (By::Actor(from), "transfer", vec![self.val(from), self.actors[to].muxed(id), i(amount)], want)
            }
            Action::Approve { from, spender, amount, expires_in } => {
                let until = self.model.live_until(expires_in);
                self.pairs.insert((from, spender));
                (
                    By::Actor(from),
                    "approve",
                    vec![self.val(from), self.val(spender), i(amount), ScVal::U32(until)],
                    ev("approve", &[&self.address(from), &self.address(spender)], Data::AmountAndLedger(amount, until)),
                )
            }
            Action::TransferFrom { spender, from, to, amount } => (
                By::Actor(spender),
                "transfer_from",
                vec![self.val(spender), self.val(from), self.val(to), i(amount)],
                ev("transfer", &[&self.address(from), &self.address(to)], Data::Amount(amount)),
            ),
            Action::Burn { .. } | Action::BurnFrom { .. } | Action::Clawback { .. } | Action::Advance { .. } => {
                return Err(Stop::Infra(Error::Other(format!("{a:?} is not part of the live script"))))
            }
        };
        // The model's own verdict decides which way the call must go.
        if self.model.predict(&a) {
            let next = {
                let mut m = self.model.clone();
                m.apply(&a);
                m
            };
            self.ok(ids, by, On::Token, function, &args, &[want])?;
            self.model = next;
        } else {
            self.rejected(ids, by, function, &args, None)?;
        }
        self.check(ids[0])
    }

    fn verify(&mut self, actor: usize, verified: bool) -> Step {
        let args = [self.val(actor), ScVal::Bool(verified)];
        self.ok(&["IV-T57-11"], By::Operator, On::Registry, "set_verified", &args, &[]).map(|_| ())
    }

    fn move_balance(&mut self, from: usize, to: usize, amount: i128) {
        self.model.balances[from] -= amount;
        self.model.balances[to] += amount;
    }

    fn sep41(&mut self) -> Step {
        use Action::*;
        self.token_action(&["IV-T57-02", "IV-S41-15", "IV-EVT-03"], Mint { to: A, amount: 100 })?;
        self.token_action(&["IV-T57-02", "IV-S41-15"], Mint { to: C, amount: 20 })?;
        let args = [self.stranger.val(), i(5), self.op()];
        self.rejected(&["IV-T57-02"], By::Operator, "mint", &args, None)?;

        self.token_action(&["IV-S41-01", "IV-EVT-01", "IV-T57-14"], Transfer { from: A, to: B, amount: 30 })?;
        self.token_action(&["IV-S41-02"], Transfer { from: A, to: A, amount: 10 })?;
        self.token_action(&["IV-S41-06"], Transfer { from: A, to: B, amount: 0 })?;
        self.token_action(&["IV-S41-04"], Transfer { from: A, to: B, amount: 10_000 })?;
        self.token_action(&["IV-S41-05"], Transfer { from: A, to: B, amount: -1 })?;
        self.token_action(&["IV-S41-21"], TransferMuxed { from: A, to: B, id: 7, amount: 5 })?;

        self.token_action(&["IV-S41-08", "IV-S41-07", "IV-EVT-02"], Approve { from: A, spender: S, amount: 1_000, expires_in: 10_000 })?;
        self.token_action(&["IV-S41-07"], Approve { from: A, spender: S, amount: 40, expires_in: 10_000 })?;
        self.token_action(&["IV-S41-09", "IV-EVT-09"], TransferFrom { spender: S, from: A, to: B, amount: 15 })?;
        self.token_action(&["IV-S41-10"], TransferFrom { spender: S, from: A, to: B, amount: 50 })?;
        self.token_action(&["IV-S41-12"], Approve { from: A, spender: S, amount: 5, expires_in: -1 })?;
        self.token_action(&["IV-S41-12"], Approve { from: A, spender: S, amount: 0, expires_in: -1 })?;

        // Expiry: grant a short allowance, let the ledger pass it, then try to spend it.
        self.token_action(&["IV-S41-07"], Approve { from: C, spender: S, amount: 10, expires_in: 20 })?;
        let until = self.model.allowances.get(&(C, S)).map(|x| x.1).unwrap_or_default();
        eprintln!("[run] waiting for ledger {until} to pass");
        self.chain.wait_past(until)?;
        self.chain.min_ledger = self.chain.min_ledger.max(until + 1);
        self.check("IV-S41-11")?;
        self.token_action(&["IV-S41-11"], TransferFrom { spender: S, from: C, to: B, amount: 1 })
    }

    fn operator_only(&mut self) -> Step {
        let (a, b, s) = (self.val(A), self.val(B), self.stranger.val());
        let registry = ScVal::Address(self.registry.clone());
        let calls: [(&str, Vec<ScVal>); 10] = [
            ("mint", vec![a.clone(), i(1)]),
            ("burn", vec![a.clone(), i(1)]),
            ("forced_transfer", vec![a.clone(), b.clone(), i(1)]),
            ("recover_balance", vec![a.clone(), b.clone()]),
            ("set_address_frozen", vec![a.clone(), ScVal::Bool(true)]),
            ("freeze_partial_tokens", vec![a.clone(), i(1)]),
            ("unfreeze_partial_tokens", vec![a, i(1)]),
            ("set_compliance", vec![registry.clone()]),
            ("set_identity_verifier", vec![registry]),
            ("pause", vec![]),
        ];
        for (function, mut args) in calls {
            // A non-operator naming itself as the operator.
            args.push(s.clone());
            let sim = self.chain.simulate(&self.stranger, &self.token, function, &args)?;
            if sim.ok() {
                return Err(violation("IV-T57-12", format!("{function} by a non-operator succeeded")));
            }
        }
        // A non-operator naming the real operator must still need the operator's signature.
        let args = [self.val(A), i(1), self.op()];
        let sim = self.chain.simulate(&self.stranger, &self.token, "mint", &args)?;
        if sim.ok() && !sim.signers.contains(&Some(self.operator.sc())) {
            return Err(violation("IV-T57-12", "mint naming the operator did not require the operator to authorise"));
        }
        self.mark(&["IV-T57-12"], None);
        eprintln!("[run] control calls by a non-operator rejected (IV-T57-12)");
        Ok(())
    }

    fn sep57(&mut self) -> Step {
        let (a, b, c, s) = (self.address(A), self.address(B), self.address(C), self.address(S));
        self.operator_only()?;

        self.verify(B, false)?;
        let to_b = [self.val(A), self.val(B), i(1)];
        self.rejected(&["IV-T57-11"], By::Actor(A), "transfer", &to_b, Some(ERR_IDENTITY))?;
        self.verify(B, true)?;

        let freeze = [self.val(B), ScVal::Bool(true), self.op()];
        self.ok(&["IV-T57-06"], By::Operator, On::Token, "set_address_frozen", &freeze, &[frozen_event(&b, true)])?;
        self.rejected(&["IV-T57-06"], By::Actor(A), "transfer", &to_b, Some(ERR_FROZEN))?;
        let from_b = [self.val(B), self.val(A), i(1)];
        self.rejected(&["IV-T57-06"], By::Actor(B), "transfer", &from_b, Some(ERR_FROZEN))?;
        let unfreeze = [self.val(B), ScVal::Bool(false), self.op()];
        self.ok(&["IV-T57-06"], By::Operator, On::Token, "set_address_frozen", &unfreeze, &[frozen_event(&b, false)])?;
        self.check("IV-T57-06")?;

        // Partial freeze: leave A exactly 5 free.
        let hold = self.model.balances[A] - 5;
        let args = [self.val(A), i(hold), self.op()];
        self.ok(
            &["IV-T57-07"],
            By::Operator,
            On::Token,
            "freeze_partial_tokens",
            &args,
            &[ev("tokens_frozen", &[&a], Data::Amount(hold))],
        )?;
        let over = [self.val(A), self.val(B), i(10)];
        self.rejected(&["IV-T57-07"], By::Actor(A), "transfer", &over, Some(ERR_FREE))?;
        let over_freeze = [self.val(A), i(1_000_000), self.op()];
        self.rejected(&["IV-T57-07"], By::Operator, "freeze_partial_tokens", &over_freeze, None)?;
        self.token_action(&["IV-T57-07"], Action::Transfer { from: A, to: B, amount: 5 })?;
        let args = [self.val(A), i(5), self.op()];
        self.ok(
            &["IV-T57-07"],
            By::Operator,
            On::Token,
            "unfreeze_partial_tokens",
            &args,
            &[ev("tokens_unfrozen", &[&a], Data::Amount(5))],
        )?;
        let mut frozen = hold - 5;
        if self.read_i128("get_frozen_tokens", &[self.val(A)])? != frozen {
            return Err(violation("IV-T57-07", "get_frozen_tokens does not match what was frozen and unfrozen"));
        }

        // Forced transfer of more than the free balance unfreezes the shortfall first.
        let free = self.model.balances[A] - frozen;
        let amount = free + 15;
        let args = [self.val(A), self.val(B), i(amount), self.op()];
        let want = [ev("tokens_unfrozen", &[&a], Data::Amount(15)), ev("transfer", &[&a, &b], Data::Amount(amount))];
        self.ok(&["IV-T57-04", "IV-T57-05"], By::Operator, On::Token, "forced_transfer", &args, &want)?;
        self.move_balance(A, B, amount);
        frozen -= 15;
        self.check("IV-T57-04")?;

        // Operator burn, with nothing free left.
        let args = [self.val(A), i(10), self.op()];
        let want = [ev("tokens_unfrozen", &[&a], Data::Amount(10)), ev("burn", &[&a], Data::Amount(10))];
        self.ok(&["IV-T57-03", "IV-T57-05"], By::Operator, On::Token, "burn", &args, &want)?;
        self.model.balances[A] -= 10;
        self.model.supply -= 10;
        frozen -= 10;
        self.check("IV-T57-03")?;
        let args = [self.val(A), i(frozen), self.op()];
        self.ok(
            &["IV-T57-07"],
            By::Operator,
            On::Token,
            "unfreeze_partial_tokens",
            &args,
            &[ev("tokens_unfrozen", &[&a], Data::Amount(frozen))],
        )?;

        let op = [self.op()];
        self.ok(&["IV-T57-09"], By::Operator, On::Token, "pause", &op, &[ev("paused", &[], Data::Empty)])?;
        self.rejected(&["IV-T57-09"], By::Actor(A), "transfer", &to_b, Some(ERR_PAUSED))?;
        self.ok(&["IV-T57-09"], By::Operator, On::Token, "unpause", &op, &[ev("unpaused", &[], Data::Empty)])?;
        self.token_action(&["IV-T57-09"], Action::Transfer { from: A, to: B, amount: 1 })?;

        let registry = self.registry.clone();
        let args = [ScVal::Address(registry.clone()), self.op()];
        self.ok(&["IV-T57-13"], By::Operator, On::Token, "set_compliance", &args, &[ev("compliance_set", &[&registry], Data::Empty)])?;
        self.ok(
            &["IV-T57-13"],
            By::Operator,
            On::Token,
            "set_identity_verifier",
            &args,
            &[ev("identity_verifier_set", &[&registry], Data::Empty)],
        )?;

        // Recovery of C (partly and fully frozen) to S.
        let args = [self.val(C), self.val(S), self.op()];
        self.rejected(&["IV-T57-08"], By::Operator, "recover_balance", &args, None)?;
        let freeze = [self.val(C), i(5), self.op()];
        self.ok(&["IV-T57-07"], By::Operator, On::Token, "freeze_partial_tokens", &freeze, &[ev("tokens_frozen", &[&c], Data::Amount(5))])?;
        let freeze = [self.val(C), ScVal::Bool(true), self.op()];
        self.ok(&["IV-T57-06"], By::Operator, On::Token, "set_address_frozen", &freeze, &[frozen_event(&c, true)])?;
        let map = [self.val(C), self.val(S)];
        self.ok(&["IV-T57-08"], By::Operator, On::Registry, "set_recovery", &map, &[])?;
        let lost = self.model.balances[C];
        let want = [
            ev("tokens_unfrozen", &[&c], Data::Amount(5)),
            ev("transfer", &[&c, &s], Data::Amount(lost)),
            ev("tokens_frozen", &[&s], Data::Amount(5)),
            frozen_event(&s, true),
            ev("recovery_success", &[&c, &s], Data::Empty),
        ];
        let returned = self.ok(&["IV-T57-08", "IV-T57-05"], By::Operator, On::Token, "recover_balance", &args, &want)?;
        if returned != Some(ScVal::Bool(true)) {
            return Err(violation("IV-T57-08", format!("recover_balance returned {returned:?}, expected true")));
        }
        self.move_balance(C, S, lost);
        self.check("IV-T57-08")?;
        if !self.read_bool("is_frozen", &[self.val(S)])? || self.read_i128("get_frozen_tokens", &[self.val(S)])? != 5 {
            return Err(violation("IV-T57-08", "the frozen state did not follow the recovered balance"));
        }
        Ok(())
    }

    fn finish(&mut self) -> Step {
        if self.replay != self.model.balances {
            return Err(violation("IV-EVT-07", format!("events replay to {:?}, balances are {:?}", self.replay, self.model.balances)));
        }
        if self.metadata()? != self.meta0 {
            return Err(violation("IV-S41-19", "decimals, name or symbol changed"));
        }
        let never = self.stranger.val();
        if self.read_i128("balance", &[never])? != 0 {
            return Err(violation("IV-S41-18", "an address that never held tokens has a balance"));
        }
        self.mark(&["IV-EVT-07", "IV-S41-18", "IV-S41-19"], None);
        Ok(())
    }

    /// Leave the shared token as found: unpaused, actors empty, unfrozen and unverified.
    fn cleanup(&mut self) -> Result<Value, Stop> {
        let op = self.op();
        if self.read_bool("paused", &[])? {
            self.tidy("unpause", std::slice::from_ref(&op), On::Token)?;
        }
        for n in 0..ACTORS {
            let balance = self.read_i128("balance", &[self.val(n)])?;
            if balance > 0 {
                self.tidy("burn", &[self.val(n), i(balance), op.clone()], On::Token)?;
            }
            if self.read_bool("is_frozen", &[self.val(n)])? {
                self.tidy("set_address_frozen", &[self.val(n), ScVal::Bool(false), op.clone()], On::Token)?;
            }
            self.tidy("set_verified", &[self.val(n), ScVal::Bool(false)], On::Registry)?;
        }
        let supply = self.read_i128("total_supply", &[])?;
        Ok(json!({
            "supplyBefore": self.supply0.to_string(),
            "supplyAfter": supply.to_string(),
            "restored": supply == self.supply0,
            "left": "the run's accounts stay in the token's event history with zero balance",
        }))
    }

    fn tidy(&mut self, function: &str, args: &[ScVal], on: On) -> Step {
        let contract = if on == On::Token { self.token.clone() } else { self.registry.clone() };
        let sim = self.chain.simulate(&self.operator, &contract, function, args)?;
        if let Some(e) = &sim.error {
            return Err(Stop::Infra(Error::Other(format!("cleanup {function}: {}", first_line(e)))));
        }
        self.chain.submit(&self.operator, &contract, function, args, sim)?;
        eprintln!("[run] cleanup {function}");
        Ok(())
    }
}

/// Events as `name(amount) to_muxed_id=..` for a report line.
fn describe(events: &[Decoded]) -> String {
    events
        .iter()
        .map(|e| {
            let data = match &e.data {
                Data::Amount(x) => format!("({x})"),
                Data::AmountAndLedger(x, l) => format!("({x}, {l})"),
                Data::Empty => String::new(),
                Data::Other(o) => format!("({o})"),
            };
            let mux = e.to_muxed_id.as_deref().map(|m| format!(" to_muxed_id={m}")).unwrap_or_default();
            format!("{}{data}{mux}", e.name)
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn first_line(s: &str) -> &str {
    s.lines().next().unwrap_or(s)
}

/// Why an invariant of these packs is never reported as checked by this runner.
fn not_observable(id: &str) -> Option<&'static str> {
    Some(match id {
        "IV-S41-13" | "IV-EVT-04" => "not applicable: SEP-57 replaces SEP-41 burn with the operator burn (IV-T57-03)",
        "IV-S41-14" => "not applicable: SEP-57 has no burn_from",
        "IV-S41-16" | "IV-EVT-05" => "not applicable: the token has no clawback function",
        "IV-EVT-06" => "a failing call is rejected at simulation, so there is no applied transaction to inspect",
        "IV-EVT-08" | "IV-EVT-10" => "a property of the event checker, tested locally, not of a deployed token",
        "IV-T57-10" => "the deployed compliance contract allows everything and cannot be made to reject",
        _ => return None,
    })
}

fn note_for(id: &str) -> &'static str {
    match id {
        "IV-S41-20" | "IV-T57-01" => "checked as a change from the supply at the start; other holders cannot be enumerated",
        "IV-T57-14" => "the SEP-41 checks of this run, on a SEP-57 token",
        "IV-T57-12" => "non-operator calls rejected at simulation; operator authorisation required on every control call",
        _ => "",
    }
}

/// Run the scripted sequence against `target`, clean up, and report every invariant of `packs`.
pub fn run(url: &str, target: Target, packs: &[String]) -> Result<Report, Error> {
    for p in packs {
        if !PACKS.contains(&p.as_str()) {
            return Err(Error::Other(format!("pack {p:?} cannot run against a deployed token (use {})", PACKS.join(" or "))));
        }
    }
    let token = contract_address(&target.contract)?;
    let registry = contract_address(&target.registry)?;
    let chain = Chain::connect(url)?;
    let actors = (0..ACTORS).map(|_| Key::random()).collect::<Result<Vec<_>, _>>()?;
    let mut run = Run {
        chain,
        token,
        registry,
        operator: target.operator,
        actors,
        stranger: Key::random()?,
        model: Model::new(0),
        replay: [0; ACTORS],
        pairs: BTreeSet::new(),
        supply0: 0,
        meta0: vec![],
        seen: BTreeMap::new(),
        failed: BTreeMap::new(),
    };
    let wasm = run.chain.wasm_hash(&run.token)?;
    let start = run.chain.latest_ledger()?;
    eprintln!("[run] funding 5 throwaway accounts (keys stay in memory)");
    for n in 0..ACTORS {
        run.chain.fund(&run.actors[n])?;
    }
    run.chain.fund(&run.stranger)?;

    let infra = |s: Stop| match s {
        Stop::Infra(e) => e,
        Stop::Violation(id, d) => Error::Other(format!("{id}: {d}")),
    };
    // Preconditions: nothing is written to a token we cannot control or that is already paused.
    if run.read("operator", &[]).map_err(infra)? != run.operator.val() {
        return Err(Error::Other("the given key is not the token's operator".into()));
    }
    if run.read_bool("paused", &[]).map_err(infra)? {
        return Err(Error::Other("the token is paused; not touching it".into()));
    }
    run.supply0 = run.read_i128("total_supply", &[]).map_err(infra)?;
    run.meta0 = run.metadata().map_err(infra)?;

    let mut outcome: Step = (0..ACTORS).try_for_each(|n| run.verify(n, true));
    outcome = outcome.and_then(|()| run.sep41()).and_then(|()| run.sep57()).and_then(|()| run.finish());
    let cleanup = match run.cleanup() {
        Ok(v) => v,
        Err(e) => json!({"restored": false, "error": infra(e).to_string()}),
    };
    let end = run.chain.latest_ledger()?;

    let aborted = match outcome {
        Ok(()) => None,
        Err(Stop::Violation(id, detail)) => {
            let why = format!("{id}: {detail}");
            run.failed.insert(id, detail);
            Some(why)
        }
        Err(Stop::Infra(e)) => Some(e.to_string()),
    };
    let results: Vec<Outcome> = catalogue::CATALOGUE
        .iter()
        .filter(|inv| packs.iter().any(|p| p == inv.pack))
        .map(|inv| {
            let transactions = run.seen.get(inv.id).cloned().unwrap_or_default();
            let (status, note) = match run.failed.get(inv.id) {
                Some(detail) => (Status::Fail, detail.clone()),
                _ if not_observable(inv.id).is_some() => (Status::NotChecked, not_observable(inv.id).unwrap_or_default().into()),
                // A run that stopped early proves nothing about what it had only partly exercised.
                _ if aborted.is_some() => (Status::NotChecked, "the run stopped before finishing".into()),
                _ if run.seen.contains_key(inv.id) => (Status::Pass, note_for(inv.id).into()),
                _ => (Status::NotChecked, "the script does not exercise it".into()),
            };
            Outcome { id: inv.id, pack: inv.pack, status, note, transactions }
        })
        .collect();

    let count = |s: Status| results.iter().filter(|r| r.status == s).count();
    let json = json!({
        "schema": "sik.live-invariants/1",
        "disclaimer": "One scripted sequence on testnet. Not property-based, not an audit, not a certification.",
        "network": "testnet",
        "rpcUrl": url,
        "contract": target.contract,
        "wasmSha256": wasm,
        "identityRegistry": target.registry,
        "operator": run.operator.address(),
        "actors": run.actors.iter().map(Key::address).collect::<Vec<_>>(),
        "ledgers": {"start": start, "end": end},
        "transactionsApplied": run.chain.transactions,
        "packs": packs,
        "summary": {"pass": count(Status::Pass), "fail": count(Status::Fail), "notChecked": count(Status::NotChecked)},
        "aborted": aborted,
        "cleanup": cleanup,
        "results": results.iter().map(|r| json!({
            "id": r.id, "pack": r.pack, "status": r.status.as_str(), "note": r.note, "transactions": r.transactions,
        })).collect::<Vec<_>>(),
    });
    let failed = results.iter().any(|r| r.status == Status::Fail);
    Ok(Report { json, results, failed, aborted })
}
