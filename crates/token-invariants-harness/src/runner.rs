// SPDX-License-Identifier: Apache-2.0
//! Executes action sequences against a token under test and checks the
//! implemented invariants after every step. Returns the first violation.

use crate::events::{self, Data};
use crate::model::{Action, Model, ACTORS};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _, MuxedAddress as _},
    token::TokenClient,
    Address, Env, MuxedAddress, String,
};

/// A violated invariant, with the step that exposed it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{invariant} violated at step {step}: {detail}")]
pub struct Violation {
    pub invariant: &'static str,
    pub step: usize,
    pub detail: std::string::String,
}

fn v(invariant: &'static str, step: usize, detail: impl Into<std::string::String>) -> Violation {
    Violation { invariant, step, detail: detail.into() }
}

/// Result of one contract call: success, or failure with the contract error code when the
/// token reported one (`panic_with_error!` / a `#[contracterror]`), `None` for a plain panic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub ok: bool,
    pub code: Option<u32>,
}

impl Outcome {
    pub const OK: Outcome = Outcome { ok: true, code: None };
}

/// Convert a generated client's `try_*` result into an [`Outcome`].
pub fn outcome<T, X, E: Into<soroban_sdk::Error>>(r: Result<Result<T, X>, Result<E, soroban_sdk::InvokeError>>) -> Outcome {
    match r {
        Ok(Ok(_)) => Outcome::OK,
        Ok(Err(_)) => Outcome { ok: false, code: None },
        Err(Ok(e)) => {
            let e: soroban_sdk::Error = e.into();
            let code = e.is_type(soroban_sdk::xdr::ScErrorType::Contract).then(|| e.get_code());
            Outcome { ok: false, code }
        }
        Err(Err(soroban_sdk::InvokeError::Contract(c))) => Outcome { ok: false, code: Some(c) },
        Err(Err(soroban_sdk::InvokeError::Abort)) => Outcome { ok: false, code: None },
    }
}

/// An extension forbids a SEP-41 action the base model would allow (list gate, freeze, pause, ...).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gate {
    /// The invariant a successful call (or a state change) violates.
    pub invariant: &'static str,
    /// Expected contract error code, and the invariant that pins it (e.g. 113, IV-OZA-08).
    pub code: Option<(u32, &'static str)>,
}

/// One step of a run: a SEP-41 action or a subject-specific one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step<X> {
    Token(Action),
    Ext(X),
}

/// Subject-specific actions and model state plugged into the SEP-41 runner (INV-007).
/// The SEP-41 checks (outcome, events, auth, balances, allowances, replay, supply) run
/// unchanged after every step; an extension adds gates, its own actions and its own views.
pub trait Extension {
    type Action: Clone + std::fmt::Debug;
    type State: Clone + std::fmt::Debug;
    fn init(&self, sut: &Sut) -> Self::State;
    /// Is this SEP-41 action available on the subject at all?
    fn supports(&self, _a: &Action) -> bool {
        true
    }
    /// Gate on a SEP-41 action (evaluated before the action, whatever the base model says).
    fn gate(&self, _st: &Self::State, _base: &Model, _a: &Action) -> Option<Gate> {
        None
    }
    /// Invariant for a SEP-41 action whose outcome differs from the prediction when no gate
    /// applied (default: the base attribution).
    fn mismatch(&self, _st: &Self::State, _a: &Action) -> Option<&'static str> {
        None
    }
    /// Execute an extension action: check its outcome and events, update `st` and `base`.
    /// Returns the events it observed (fed to the event-replay check, IV-EVT-07).
    fn step(
        &self,
        sut: &Sut,
        st: &mut Self::State,
        base: &mut Model,
        a: &Self::Action,
        step: usize,
    ) -> Result<Vec<events::Decoded>, Violation>;
    /// The invariant a state mismatch after this extension action is attributed to.
    fn attribute(&self, a: &Self::Action) -> &'static str;
    /// Extension views checked after every step.
    fn check(&self, _sut: &Sut, _st: &Self::State, _base: &Model, _step: usize) -> Result<(), Violation> {
        Ok(())
    }
    /// Invariant name for the supply check (IV-S41-20 by default; SEP-57 uses IV-T57-01).
    fn supply_invariant(&self) -> &'static str {
        "IV-S41-20"
    }
}

/// The plain SEP-41 runner: no extension.
pub struct NoExt;

impl Extension for NoExt {
    type Action = ();
    type State = ();
    fn init(&self, _: &Sut) {}
    fn step(&self, _: &Sut, _: &mut (), _: &mut Model, _: &(), _: usize) -> Result<Vec<events::Decoded>, Violation> {
        Ok(vec![])
    }
    fn attribute(&self, _: &()) -> &'static str {
        "IV-S41-01"
    }
}

/// Non-standard `mint(env, contract, to, amount)`; returns whether the call succeeded.
pub type MintFn = Box<dyn Fn(&Env, &Address, &Address, i128) -> bool>;
/// Non-standard `total_supply(env, contract)`.
pub type SupplyFn = Box<dyn Fn(&Env, &Address) -> i128>;
/// Non-standard admin `clawback(env, contract, from, amount)`; returns whether the call succeeded.
pub type ClawbackFn = Box<dyn Fn(&Env, &Address, &Address, i128) -> bool>;

/// System under test.
pub struct Sut {
    pub env: Env,
    pub contract: Address,
    pub actors: [Address; ACTORS],
    /// Non-standard `mint(to, amount)`; returns whether the call succeeded.
    pub mint: MintFn,
    /// Non-standard `total_supply()`, if the token exposes it (IV-S41-20).
    pub total_supply: Option<SupplyFn>,
    /// Non-standard admin clawback, if the token exposes it (IV-S41-16, IV-EVT-05).
    pub clawback: Option<ClawbackFn>,
    /// Actors are `G...` accounts, so muxed destinations can be built (IV-S41-21).
    pub muxed_ok: bool,
    /// Check required authorisers with `env.auths()` (IV-S41-17).
    pub check_auth: bool,
}

impl Sut {
    /// Actors are generated `G...` accounts (muxed transfers possible).
    pub fn new(
        env: Env,
        contract: Address,
        mint: impl Fn(&Env, &Address, &Address, i128) -> bool + 'static,
        total_supply: Option<SupplyFn>,
    ) -> Sut {
        env.mock_all_auths();
        let g = || MuxedAddress::generate(&env).address();
        let actors = [g(), g(), g(), g()];
        Sut { env, contract, actors, mint: Box::new(mint), total_supply, clawback: None, muxed_ok: true, check_auth: true }
    }

    /// Actors are generated contract addresses (needed for the Stellar Asset Contract in testutils,
    /// where `G...` holders would need trustlines). Muxed transfers are skipped.
    pub fn with_contract_actors(mut self) -> Sut {
        self.actors =
            [Address::generate(&self.env), Address::generate(&self.env), Address::generate(&self.env), Address::generate(&self.env)];
        self.muxed_ok = false;
        self
    }

    pub fn with_clawback(mut self, f: impl Fn(&Env, &Address, &Address, i128) -> bool + 'static) -> Sut {
        self.clawback = Some(Box::new(f));
        self
    }

    pub fn client(&self) -> TokenClient<'_> {
        TokenClient::new(&self.env, &self.contract)
    }

    fn supports(&self, a: &Action) -> bool {
        match a {
            Action::Clawback { .. } => self.clawback.is_some(),
            Action::TransferMuxed { .. } => self.muxed_ok,
            _ => true,
        }
    }
}

/// Who must authorise the call (SEP-41 v0.5.2): `from` for transfer/approve/burn, `spender` for the `_from` variants.
fn required_signer(a: &Action) -> Option<(usize, Option<usize>)> {
    match *a {
        Action::Transfer { from, .. } | Action::TransferMuxed { from, .. } | Action::Approve { from, .. } | Action::Burn { from, .. } => {
            Some((from, None))
        }
        Action::TransferFrom { spender, from, .. } | Action::BurnFrom { spender, from, .. } => {
            Some((spender, (spender != from).then_some(from)))
        }
        _ => None,
    }
}

fn check_auth(sut: &Sut, a: &Action, step: usize) -> Result<(), Violation> {
    let Some((signer, not_signer)) = required_signer(a) else { return Ok(()) };
    let auths: Vec<Address> = sut.env.auths().into_iter().map(|(addr, _)| addr).collect();
    if !auths.contains(&sut.actors[signer]) {
        return Err(v("IV-S41-17", step, format!("{a:?}: actor {signer} did not have to authorise (auths: {} entries)", auths.len())));
    }
    if let Some(n) = not_signer {
        if auths.contains(&sut.actors[n]) {
            return Err(v(
                "IV-S41-17",
                step,
                format!("{a:?}: `from` (actor {n}) was asked to authorise; SEP-41 requires only the spender"),
            ));
        }
    }
    Ok(())
}

/// Metadata captured at the start (IV-S41-19).
struct Meta {
    decimals: u32,
    name: String,
    symbol: String,
}

fn read_meta(c: &TokenClient) -> Meta {
    Meta { decimals: c.decimals(), name: c.name(), symbol: c.symbol() }
}

/// Run `actions`; check the implemented `sep41-core` invariants after each step.
pub fn run_actions(sut: &Sut, actions: &[Action]) -> Result<(), Violation> {
    let steps: Vec<Step<()>> = actions.iter().cloned().map(Step::Token).collect();
    run_with(sut, &NoExt, &steps)
}

/// Run `steps` with an extension; the SEP-41 checks run after every step.
pub fn run_with<X: Extension>(sut: &Sut, ext: &X, steps: &[Step<X::Action>]) -> Result<(), Violation> {
    let env = &sut.env;
    let c = sut.client();
    // Start above ledger 0 so a `live_until_ledger` in the past is expressible (IV-S41-12).
    if env.ledger().sequence() < 100 {
        env.ledger().set_sequence_number(100);
    }
    let mut model = Model::new(env.ledger().sequence());
    let mut st = ext.init(sut);
    let mut replay = [0i128; ACTORS];
    let stranger = Address::generate(env);
    let meta0 = read_meta(&c);

    for (step, s) in steps.iter().enumerate() {
        // Invariant a wrong state after this step is attributed to.
        let attr_inv: &'static str = match s {
            Step::Ext(x) => {
                let observed = ext.step(sut, &mut st, &mut model, x, step)?;
                apply_replay(&mut replay, sut, &observed);
                ext.attribute(x)
            }
            Step::Token(a) => {
                if !sut.supports(a) || !ext.supports(a) {
                    continue;
                }
                let gate = ext.gate(&st, &model, a);
                let predicted = model.predict(a) && gate.is_none();
                let now = env.ledger().sequence();
                let out = match *a {
                    Action::Mint { to, amount } => Outcome { ok: (sut.mint)(env, &sut.contract, &sut.actors[to], amount), code: None },
                    Action::Transfer { from, to, amount } => outcome(c.try_transfer(&sut.actors[from], &sut.actors[to], &amount)),
                    Action::TransferMuxed { from, to, id, amount } => {
                        let m = MuxedAddress::new(&sut.actors[to], id);
                        outcome(c.try_transfer(&sut.actors[from], &m, &amount))
                    }
                    Action::Approve { from, spender, amount, expires_in } => {
                        outcome(c.try_approve(&sut.actors[from], &sut.actors[spender], &amount, &model.live_until(expires_in)))
                    }
                    Action::TransferFrom { spender, from, to, amount } => {
                        outcome(c.try_transfer_from(&sut.actors[spender], &sut.actors[from], &sut.actors[to], &amount))
                    }
                    Action::Burn { from, amount } => outcome(c.try_burn(&sut.actors[from], &amount)),
                    Action::BurnFrom { spender, from, amount } => {
                        outcome(c.try_burn_from(&sut.actors[spender], &sut.actors[from], &amount))
                    }
                    Action::Clawback { from, amount } => Outcome {
                        ok: (sut.clawback.as_ref().expect("supports"))(env, &sut.contract, &sut.actors[from], amount),
                        code: None,
                    },
                    Action::Advance { ledgers } => {
                        env.ledger().set_sequence_number(now + ledgers);
                        Outcome::OK
                    }
                };
                let actual = out.ok;
                if actual && sut.check_auth {
                    check_auth(sut, a, step)?;
                }
                if actual != predicted {
                    let inv = match gate {
                        Some(g) if actual => g.invariant,
                        None => ext.mismatch(&st, a).unwrap_or_else(|| a.invariant(predicted)),
                        _ => a.invariant(predicted),
                    };
                    return Err(v(
                        inv,
                        step,
                        format!("{a:?}: model predicted ok={predicted}, token returned ok={actual} (code {:?})", out.code),
                    ));
                }
                if let (Some(Gate { code: Some((want, inv)), .. }), false, Some(got)) = (gate, actual, out.code) {
                    if got != want {
                        return Err(v(inv, step, format!("{a:?}: failed with contract error {got}, expected {want}")));
                    }
                }

                if !matches!(a, Action::Advance { .. }) {
                    let observed = events::decode_last(env, &sut.contract);
                    if actual {
                        let want = expected_event(sut, a, &model);
                        if !events::exactly_one(&observed, &want) {
                            let inv = match a {
                                Action::Transfer { .. } => "IV-EVT-01",
                                Action::TransferMuxed { .. } => "IV-S41-21",
                                Action::TransferFrom { .. } => "IV-EVT-09",
                                Action::Approve { .. } => "IV-EVT-02",
                                Action::Mint { .. } => "IV-EVT-03",
                                Action::Burn { .. } | Action::BurnFrom { .. } => "IV-EVT-04",
                                Action::Clawback { .. } => "IV-EVT-05",
                                Action::Advance { .. } => unreachable!(),
                            };
                            return Err(v(inv, step, format!("{a:?}: expected exactly {want:?}, observed {observed:?}")));
                        }
                        apply_replay(&mut replay, sut, &observed);
                    } else if !observed.is_empty() {
                        return Err(v("IV-EVT-06", step, format!("{a:?} failed but left events {observed:?}")));
                    }
                }
                if actual {
                    model.apply(a);
                }
                match gate {
                    Some(g) => g.invariant,
                    None if matches!(a, Action::Approve { .. }) => "IV-S41-08",
                    None => a.invariant(actual),
                }
            }
        };
        let label = format!("{s:?}");

        // IV-S41-19 metadata stable, IV-S41-22 read-only functions emit nothing.
        let m = read_meta(&c);
        if !events::decode_last(env, &sut.contract).is_empty() {
            return Err(v("IV-S41-22", step, "symbol() emitted an event"));
        }
        if m.decimals != meta0.decimals || m.name != meta0.name || m.symbol != meta0.symbol {
            return Err(v("IV-S41-19", step, format!("{label}: metadata changed (decimals {} -> {})", meta0.decimals, m.decimals)));
        }

        // State checks against the model (also catches state change on failure).
        let mut sum = 0i128;
        for (i, replayed) in replay.iter().enumerate() {
            let b = c.balance(&sut.actors[i]);
            if i == 0 && !events::decode_last(env, &sut.contract).is_empty() {
                return Err(v("IV-S41-22", step, "balance() emitted an event"));
            }
            if b < 0 {
                return Err(v("IV-S41-03", step, format!("balance of actor {i} is {b}")));
            }
            if b != model.balances[i] {
                return Err(v(attr_inv, step, format!("{label}: balance of actor {i} is {b}, model says {}", model.balances[i])));
            }
            if *replayed != b {
                return Err(v("IV-EVT-07", step, format!("events replay to {replayed} for actor {i} but balance() is {b}")));
            }
            sum += b;
        }
        for from in 0..ACTORS {
            for spender in 0..ACTORS {
                let al = c.allowance(&sut.actors[from], &sut.actors[spender]);
                if al != model.allowance(from, spender) {
                    return Err(v(
                        attr_inv,
                        step,
                        format!("{label}: allowance({from},{spender}) is {al}, model says {}", model.allowance(from, spender)),
                    ));
                }
            }
        }
        if c.balance(&stranger) != 0 {
            return Err(v("IV-S41-18", step, "an address that never held tokens has a non-zero balance"));
        }
        if let Some(ts) = &sut.total_supply {
            let s = ts(env, &sut.contract);
            if s != sum || s != model.supply {
                return Err(v(
                    ext.supply_invariant(),
                    step,
                    format!("total_supply()={s}, sum of balances={sum}, model supply={}", model.supply),
                ));
            }
        }
        ext.check(sut, &st, &model, step)?;
    }
    Ok(())
}

/// Expected event for a successful action. `model` is the state before the action is applied.
fn expected_event(sut: &Sut, a: &Action, model: &Model) -> events::Decoded {
    let ac = &sut.actors;
    match *a {
        Action::Mint { to, amount } => events::expected("mint", &[&ac[to]], Data::Amount(amount)),
        Action::Transfer { from, to, amount } | Action::TransferFrom { from, to, amount, .. } => {
            events::expected("transfer", &[&ac[from], &ac[to]], Data::Amount(amount))
        }
        Action::TransferMuxed { from, to, id, amount } => {
            let mut e = events::expected("transfer", &[&ac[from], &ac[to]], Data::Amount(amount));
            e.to_muxed_id = Some(format!("u64:{id}"));
            e
        }
        Action::Approve { from, spender, amount, expires_in } => {
            events::expected("approve", &[&ac[from], &ac[spender]], Data::AmountAndLedger(amount, model.live_until(expires_in)))
        }
        Action::Burn { from, amount } | Action::BurnFrom { from, amount, .. } => {
            events::expected("burn", &[&ac[from]], Data::Amount(amount))
        }
        Action::Clawback { from, amount } => events::expected("clawback", &[&ac[from]], Data::Amount(amount)),
        Action::Advance { .. } => unreachable!("no event expected"),
    }
}

/// Fold observed events into `replay` (IV-EVT-07). Uses what the token emitted, not what we expected.
fn apply_replay(replay: &mut [i128; ACTORS], sut: &Sut, observed: &[events::Decoded]) {
    let idx = |a: &soroban_sdk::xdr::ScAddress| sut.actors.iter().position(|x| &events::sc(x) == a);
    for e in observed {
        let Data::Amount(x) = e.data else { continue };
        match (e.name.as_str(), e.addrs.as_slice()) {
            ("transfer", [f, t, ..]) => {
                if let Some(i) = idx(f) {
                    replay[i] -= x;
                }
                if let Some(i) = idx(t) {
                    replay[i] += x;
                }
            }
            ("mint", [t, ..]) => {
                if let Some(i) = idx(t) {
                    replay[i] += x;
                }
            }
            ("burn", [f, ..]) | ("clawback", [f, ..]) => {
                if let Some(i) = idx(f) {
                    replay[i] -= x;
                }
            }
            _ => {}
        }
    }
}

/// proptest strategies for action sequences.
pub mod strategies {
    use super::*;
    use proptest::prelude::*;

    fn actor() -> impl Strategy<Value = usize> {
        0..ACTORS
    }

    /// Mostly 0..=300 so both successes and failures are common; some zero, some large, some negative (IV-S41-05).
    fn amount() -> impl Strategy<Value = i128> {
        prop_oneof![16 => 0i128..=300, 2 => Just(0i128), 2 => 301i128..=2_000, 1 => -50i128..=-1]
    }

    pub fn action() -> impl Strategy<Value = Action> {
        prop_oneof![
            3 => (actor(), 1i128..=500).prop_map(|(to, amount)| Action::Mint { to, amount }),
            4 => (actor(), actor(), amount()).prop_map(|(from, to, amount)| Action::Transfer { from, to, amount }),
            1 => (actor(), actor(), 0u64..=3, amount()).prop_map(|(from, to, id, amount)| Action::TransferMuxed { from, to, id, amount }),
            2 => (actor(), actor(), amount(), -20i32..=300).prop_map(|(from, spender, amount, expires_in)| Action::Approve { from, spender, amount, expires_in }),
            3 => (actor(), actor(), actor(), amount()).prop_map(|(spender, from, to, amount)| Action::TransferFrom { spender, from, to, amount }),
            1 => (actor(), amount()).prop_map(|(from, amount)| Action::Burn { from, amount }),
            1 => (actor(), actor(), amount()).prop_map(|(spender, from, amount)| Action::BurnFrom { spender, from, amount }),
            1 => (actor(), amount()).prop_map(|(from, amount)| Action::Clawback { from, amount }),
            1 => (1u32..=60).prop_map(|ledgers| Action::Advance { ledgers }),
        ]
    }

    pub fn sequence() -> impl Strategy<Value = Vec<Action>> {
        proptest::collection::vec(action(), 1..24)
    }
}
