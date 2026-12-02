// SPDX-License-Identifier: Apache-2.0
//! SEP-57 (T-REX / RWA) tokens: pack `sep57-trex`, IV-T57-01..14.
//!
//! The extension adds the SEP-57 control functions (forced transfer, operator
//! burn, recovery, freezing, pause, setters) and the identity/compliance
//! fixtures to the SEP-41 runner, plus a model of verification, freezing and
//! pause. The model follows SEP-57 v0.4.0 text; where SEP-57 is silent it
//! follows OZ (`oz-observed`, IV-T57-05). The subject supplies its functions
//! through [`RwaCalls`].

use crate::events::{self, Data, Decoded};
use crate::model::{Action, Model, ACTORS};
use crate::runner::{Extension, Gate, Outcome, Sut, Violation};
use soroban_sdk::{testutils::Address as _, Address, Env};

/// OZ `RWAError` / `PausableError` codes asserted on gated transfers.
pub const ERR_ADDRESS_FROZEN: u32 = 302;
pub const ERR_INSUFFICIENT_FREE: u32 = 303;
pub const ERR_IDENTITY: u32 = 304;
pub const ERR_NOT_COMPLIANT: u32 = 305;
pub const ERR_PAUSED: u32 = 1000;

/// The subject's SEP-57 functions and its identity/compliance fixtures.
pub trait RwaCalls {
    fn forced_transfer(&self, env: &Env, c: &Address, from: &Address, to: &Address, amount: i128, op: &Address) -> Outcome;
    fn burn(&self, env: &Env, c: &Address, user: &Address, amount: i128, op: &Address) -> Outcome;
    /// Outcome and the returned bool on success.
    fn recover_balance(&self, env: &Env, c: &Address, old: &Address, new: &Address, op: &Address) -> (Outcome, Option<bool>);
    fn set_address_frozen(&self, env: &Env, c: &Address, user: &Address, freeze: bool, op: &Address) -> Outcome;
    fn freeze_partial(&self, env: &Env, c: &Address, user: &Address, amount: i128, op: &Address) -> Outcome;
    fn unfreeze_partial(&self, env: &Env, c: &Address, user: &Address, amount: i128, op: &Address) -> Outcome;
    fn pause(&self, env: &Env, c: &Address, op: &Address) -> Outcome;
    fn unpause(&self, env: &Env, c: &Address, op: &Address) -> Outcome;
    fn set_compliance(&self, env: &Env, c: &Address, compliance: &Address, op: &Address) -> Outcome;
    fn set_identity_verifier(&self, env: &Env, c: &Address, verifier: &Address, op: &Address) -> Outcome;
    fn is_frozen(&self, env: &Env, c: &Address, user: &Address) -> bool;
    fn frozen_tokens(&self, env: &Env, c: &Address, user: &Address) -> i128;
    fn paused(&self, env: &Env, c: &Address) -> bool;
    fn compliance(&self) -> Address;
    fn identity_verifier(&self) -> Address;
    // Fixtures (the stub identity verifier and compliance contracts).
    fn set_verified(&self, env: &Env, user: &Address, ok: bool);
    fn set_recovery(&self, env: &Env, old: &Address, new: &Address);
    fn set_transfer_ok(&self, env: &Env, ok: bool);
    fn set_hooks_panic(&self, env: &Env, on: bool);
}

/// SEP-57 actions (operator = the subject's admin unless wrapped in `Unauthorised`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RwaAction {
    Forced {
        from: usize,
        to: usize,
        amount: i128,
    },
    Burn {
        user: usize,
        amount: i128,
    },
    /// `mapped`: the identity verifier names `new` as the recovery target of `old` first.
    Recover {
        old: usize,
        new: usize,
        mapped: bool,
    },
    SetFrozen {
        user: usize,
        freeze: bool,
    },
    FreezePartial {
        user: usize,
        amount: i128,
    },
    UnfreezePartial {
        user: usize,
        amount: i128,
    },
    Pause,
    Unpause,
    /// Re-set the compliance / identity verifier contract to the same address (setter events).
    ResetCompliance,
    ResetIdentityVerifier,
    /// Fixture: identity verification result for an actor.
    SetVerified {
        user: usize,
        ok: bool,
    },
    /// Fixture: compliance `can_transfer` result.
    SetTransferOk(bool),
    /// Fixture: compliance hooks (`transferred/created/destroyed`) panic.
    HooksPanic(bool),
    /// The same control call made with a non-operator as `operator` (must fail, IV-T57-12).
    Unauthorised(Box<RwaAction>),
}

#[derive(Debug, Clone)]
pub struct RwaState {
    pub verified: [bool; ACTORS],
    pub frozen: [bool; ACTORS],
    pub frozen_tokens: [i128; ACTORS],
    pub recovery: [Option<usize>; ACTORS],
    pub paused: bool,
    pub transfer_ok: bool,
    pub hooks_panic: bool,
    stranger: Address,
}

pub struct RwaExt {
    pub operator: Address,
    pub calls: Box<dyn RwaCalls>,
    /// Actors verified by `init` (the identity fixture is set accordingly).
    pub initially_verified: [bool; ACTORS],
    /// SEP-57 v0.4.0: forced_transfer moves tokens "between two whitelisted wallets", so the
    /// recipient must pass identity verification. OZ 0.7.1 does not check it (0.8.0 does,
    /// source read); a subject on 0.7.1 sets this to `false` and a separate test pins the gap.
    pub forced_requires_verified_to: bool,
}

/// (predicted ok, outcome, invariant for a wrong outcome, (returned bool, expected bool) for recover).
type Control = (bool, Outcome, &'static str, Option<(Option<bool>, bool)>);

fn v(invariant: &'static str, step: usize, detail: impl Into<String>) -> Violation {
    Violation { invariant, step, detail: detail.into() }
}

fn ev(name: &str, addrs: &[&Address], data: Data) -> Decoded {
    events::expected(name, addrs, data)
}

/// `observed` equals `want` event by event (SEP-41 tolerance rules per event, flags exact).
fn same_sequence(observed: &[Decoded], want: &[Decoded]) -> bool {
    observed.len() == want.len()
        && observed.iter().zip(want).all(|(o, w)| events::matches(o, w) && (w.flags.is_empty() || o.flags == w.flags))
}

impl RwaExt {
    fn op<'a>(&'a self, st: &'a RwaState, unauthorised: bool) -> &'a Address {
        if unauthorised {
            &st.stranger
        } else {
            &self.operator
        }
    }

    /// Unfreeze the shortfall when `amount` exceeds the free balance (IV-T57-05, oz-observed).
    fn shortfall(st: &mut RwaState, base: &Model, user: usize, amount: i128, sut: &Sut, want: &mut Vec<Decoded>) {
        let free = base.balances[user] - st.frozen_tokens[user];
        if free < amount {
            let short = amount - free;
            st.frozen_tokens[user] -= short;
            want.push(ev("tokens_unfrozen", &[&sut.actors[user]], Data::Amount(short)));
        }
    }

    /// Predict, execute and check one control action. `unauth`: called by a non-operator.
    fn control(
        &self,
        sut: &Sut,
        st: &mut RwaState,
        base: &mut Model,
        a: &RwaAction,
        unauth: bool,
        step: usize,
    ) -> Result<Vec<Decoded>, Violation> {
        let env = &sut.env;
        let c = &sut.contract;
        let ac = &sut.actors;
        let op = self.op(st, unauth).clone();
        let mut next = st.clone();
        let mut nbase = base.clone();
        let mut want: Vec<Decoded> = vec![];
        let (predicted, out, inv, ret_check): Control = match *a {
            RwaAction::Forced { from, to, amount } => {
                let p = amount >= 0
                    && base.balances[from] >= amount
                    && !st.hooks_panic
                    && (!self.forced_requires_verified_to || st.verified[to]);
                if p {
                    Self::shortfall(&mut next, base, from, amount, sut, &mut want);
                    nbase.balances[from] -= amount;
                    nbase.balances[to] += amount;
                    want.push(ev("transfer", &[&ac[from], &ac[to]], Data::Amount(amount)));
                }
                (p, self.calls.forced_transfer(env, c, &ac[from], &ac[to], amount, &op), "IV-T57-04", None)
            }
            RwaAction::Burn { user, amount } => {
                let p = amount >= 0 && base.balances[user] >= amount && !st.hooks_panic;
                if p {
                    Self::shortfall(&mut next, base, user, amount, sut, &mut want);
                    nbase.balances[user] -= amount;
                    nbase.supply -= amount;
                    want.push(ev("burn", &[&ac[user]], Data::Amount(amount)));
                }
                (p, self.calls.burn(env, c, &ac[user], amount, &op), "IV-T57-03", None)
            }
            RwaAction::Recover { old, new, mapped } => {
                if mapped && !unauth {
                    self.calls.set_recovery(env, &ac[old], &ac[new]);
                    st.recovery[old] = Some(new);
                    next.recovery[old] = Some(new);
                }
                let lost = base.balances[old];
                let p = st.verified[new] && st.recovery[old] == Some(new) && (lost == 0 || !st.hooks_panic);
                if p && lost > 0 {
                    let f = st.frozen_tokens[old];
                    Self::shortfall(&mut next, base, old, lost, sut, &mut want);
                    nbase.balances[old] = 0;
                    nbase.balances[new] += lost;
                    want.push(ev("transfer", &[&ac[old], &ac[new]], Data::Amount(lost)));
                    if f > 0 {
                        next.frozen_tokens[new] += f;
                        want.push(ev("tokens_frozen", &[&ac[new]], Data::Amount(f)));
                    }
                    if st.frozen[old] {
                        next.frozen[new] = true;
                        let mut e = ev("address_frozen", &[&ac[new]], Data::Empty);
                        e.flags = vec![true];
                        want.push(e);
                    }
                    want.push(ev("recovery_success", &[&ac[old], &ac[new]], Data::Empty));
                }
                let (o, r) = self.calls.recover_balance(env, c, &ac[old], &ac[new], &op);
                (p, o, "IV-T57-08", Some((r, lost > 0)))
            }
            RwaAction::SetFrozen { user, freeze } => {
                next.frozen[user] = freeze;
                let mut e = ev("address_frozen", &[&ac[user]], Data::Empty);
                e.flags = vec![freeze];
                want.push(e);
                (true, self.calls.set_address_frozen(env, c, &ac[user], freeze, &op), "IV-T57-06", None)
            }
            RwaAction::FreezePartial { user, amount } => {
                let p = amount >= 0 && st.frozen_tokens[user] + amount <= base.balances[user];
                if p {
                    next.frozen_tokens[user] += amount;
                    want.push(ev("tokens_frozen", &[&ac[user]], Data::Amount(amount)));
                }
                (p, self.calls.freeze_partial(env, c, &ac[user], amount, &op), "IV-T57-07", None)
            }
            RwaAction::UnfreezePartial { user, amount } => {
                let p = amount >= 0 && st.frozen_tokens[user] >= amount;
                if p {
                    next.frozen_tokens[user] -= amount;
                    want.push(ev("tokens_unfrozen", &[&ac[user]], Data::Amount(amount)));
                }
                (p, self.calls.unfreeze_partial(env, c, &ac[user], amount, &op), "IV-T57-07", None)
            }
            RwaAction::Pause => {
                let p = !st.paused;
                next.paused = true;
                want.push(ev("paused", &[], Data::Empty));
                (p, self.calls.pause(env, c, &op), "IV-T57-09", None)
            }
            RwaAction::Unpause => {
                let p = st.paused;
                next.paused = false;
                want.push(ev("unpaused", &[], Data::Empty));
                (p, self.calls.unpause(env, c, &op), "IV-T57-09", None)
            }
            RwaAction::ResetCompliance => {
                let x = self.calls.compliance();
                want.push(ev("compliance_set", &[&x], Data::Empty));
                (true, self.calls.set_compliance(env, c, &x, &op), "IV-T57-13", None)
            }
            RwaAction::ResetIdentityVerifier => {
                let x = self.calls.identity_verifier();
                want.push(ev("identity_verifier_set", &[&x], Data::Empty));
                (true, self.calls.set_identity_verifier(env, c, &x, &op), "IV-T57-13", None)
            }
            RwaAction::SetVerified { .. } | RwaAction::SetTransferOk(_) | RwaAction::HooksPanic(_) | RwaAction::Unauthorised(_) => {
                unreachable!("not a control action")
            }
        };
        let observed = events::decode_last(env, c);
        if unauth {
            if out.ok || !observed.is_empty() {
                return Err(v("IV-T57-12", step, format!("{a:?} by a non-operator: ok={}, events {observed:?}", out.ok)));
            }
            return Ok(vec![]);
        }
        if out.ok && !env.auths().iter().any(|(x, _)| *x == self.operator) {
            return Err(v("IV-T57-12", step, format!("{a:?}: succeeded without the operator's authorisation")));
        }
        if out.ok != predicted {
            return Err(v(inv, step, format!("{a:?}: model predicted ok={predicted}, token returned ok={} (code {:?})", out.ok, out.code)));
        }
        if !out.ok {
            if !observed.is_empty() {
                return Err(v("IV-EVT-06", step, format!("{a:?} failed but left events {observed:?}")));
            }
            return Ok(vec![]);
        }
        if let Some((ret, moved)) = ret_check {
            if ret != Some(moved) {
                return Err(v("IV-T57-08", step, format!("{a:?}: returned {ret:?}, expected {moved} (whole balance moved)")));
            }
        }
        if !same_sequence(&observed, &want) {
            let inv = match a {
                RwaAction::Forced { .. } | RwaAction::Burn { .. } if want.first().is_some_and(|e| e.name == "tokens_unfrozen") => {
                    "IV-T57-05"
                }
                _ => inv,
            };
            return Err(v(inv, step, format!("{a:?}: expected events {want:?}, observed {observed:?}")));
        }
        *st = next;
        *base = nbase;
        Ok(observed)
    }
}

impl Extension for RwaExt {
    type Action = RwaAction;
    type State = RwaState;

    fn init(&self, sut: &Sut) -> RwaState {
        for (i, ok) in self.initially_verified.iter().enumerate() {
            self.calls.set_verified(&sut.env, &sut.actors[i], *ok);
        }
        RwaState {
            verified: self.initially_verified,
            frozen: [false; ACTORS],
            frozen_tokens: [0; ACTORS],
            recovery: [None; ACTORS],
            paused: false,
            transfer_ok: true,
            hooks_panic: false,
            stranger: Address::generate(&sut.env),
        }
    }

    fn supports(&self, a: &Action) -> bool {
        // SEP-57 replaces SEP-41 burn/burn_from with operator `burn(user, amount, operator)`;
        // clawback is not part of SEP-57.
        !matches!(a, Action::Burn { .. } | Action::BurnFrom { .. } | Action::Clawback { .. })
    }

    fn gate(&self, st: &RwaState, base: &Model, a: &Action) -> Option<Gate> {
        let g = |invariant, code: Option<u32>| Some(Gate { invariant, code: code.map(|c| (c, invariant)) });
        match *a {
            Action::Transfer { from, to, amount }
            | Action::TransferMuxed { from, to, amount, .. }
            | Action::TransferFrom { from, to, amount, .. } => {
                // Order follows OZ `validate_transfer`: pause, frozen, free balance, identity, compliance.
                if st.paused {
                    g("IV-T57-09", Some(ERR_PAUSED))
                } else if st.frozen[from] || st.frozen[to] {
                    g("IV-T57-06", Some(ERR_ADDRESS_FROZEN))
                } else if base.balances[from] - st.frozen_tokens[from] < amount {
                    // OZ checks the free balance before identity and before the plain balance
                    // check, so an ordinary overdraft also fails with 303.
                    g(if st.frozen_tokens[from] > 0 { "IV-T57-07" } else { "IV-S41-04" }, Some(ERR_INSUFFICIENT_FREE))
                } else if !st.verified[from] || !st.verified[to] {
                    g("IV-T57-11", Some(ERR_IDENTITY))
                } else if !st.transfer_ok {
                    g("IV-T57-10", Some(ERR_NOT_COMPLIANT))
                } else if st.hooks_panic && base.predict(a) {
                    g("IV-T57-10", None)
                } else {
                    None
                }
            }
            Action::Mint { to, .. } => {
                if !st.verified[to] {
                    g("IV-T57-02", None)
                } else if st.hooks_panic && base.predict(a) {
                    g("IV-T57-10", None)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn step(&self, sut: &Sut, st: &mut RwaState, base: &mut Model, a: &RwaAction, step: usize) -> Result<Vec<Decoded>, Violation> {
        let env = &sut.env;
        let fixture_done = |step: usize| {
            let observed = events::decode_last(env, &sut.contract);
            if observed.is_empty() {
                Ok(vec![])
            } else {
                Err(v("IV-T57-14", step, format!("a fixture call made the token emit {observed:?}")))
            }
        };
        match a {
            RwaAction::SetVerified { user, ok } => {
                self.calls.set_verified(env, &sut.actors[*user], *ok);
                st.verified[*user] = *ok;
                fixture_done(step)
            }
            RwaAction::SetTransferOk(ok) => {
                self.calls.set_transfer_ok(env, *ok);
                st.transfer_ok = *ok;
                fixture_done(step)
            }
            RwaAction::HooksPanic(on) => {
                self.calls.set_hooks_panic(env, *on);
                st.hooks_panic = *on;
                fixture_done(step)
            }
            RwaAction::Unauthorised(inner) => match **inner {
                RwaAction::SetVerified { .. } | RwaAction::SetTransferOk(_) | RwaAction::HooksPanic(_) | RwaAction::Unauthorised(_) => {
                    Ok(vec![])
                }
                ref x => self.control(sut, st, base, x, true, step),
            },
            x => self.control(sut, st, base, x, false, step),
        }
    }

    fn attribute(&self, a: &RwaAction) -> &'static str {
        match a {
            RwaAction::Forced { .. } => "IV-T57-04",
            RwaAction::Burn { .. } => "IV-T57-03",
            RwaAction::Recover { .. } => "IV-T57-08",
            RwaAction::SetFrozen { .. } => "IV-T57-06",
            RwaAction::FreezePartial { .. } | RwaAction::UnfreezePartial { .. } => "IV-T57-07",
            RwaAction::Pause | RwaAction::Unpause => "IV-T57-09",
            RwaAction::ResetCompliance | RwaAction::ResetIdentityVerifier => "IV-T57-13",
            RwaAction::SetVerified { .. } | RwaAction::SetTransferOk(_) | RwaAction::HooksPanic(_) => "IV-T57-14",
            RwaAction::Unauthorised(_) => "IV-T57-12",
        }
    }

    fn check(&self, sut: &Sut, st: &RwaState, base: &Model, step: usize) -> Result<(), Violation> {
        let env = &sut.env;
        let c = &sut.contract;
        for i in 0..ACTORS {
            let a = &sut.actors[i];
            let f = self.calls.is_frozen(env, c, a);
            if f != st.frozen[i] {
                return Err(v("IV-T57-06", step, format!("is_frozen(actor {i}) is {f}, model says {}", st.frozen[i])));
            }
            let ft = self.calls.frozen_tokens(env, c, a);
            if ft != st.frozen_tokens[i] {
                return Err(v("IV-T57-07", step, format!("get_frozen_tokens(actor {i}) is {ft}, model says {}", st.frozen_tokens[i])));
            }
            if ft > base.balances[i] || ft < 0 {
                return Err(v("IV-T57-07", step, format!("actor {i}: frozen {ft} outside 0..=balance {}", base.balances[i])));
            }
        }
        let p = self.calls.paused(env, c);
        if p != st.paused {
            return Err(v("IV-T57-09", step, format!("paused() is {p}, model says {}", st.paused)));
        }
        if !events::decode_last(env, c).is_empty() {
            return Err(v("IV-S41-22", step, "a SEP-57 read function emitted an event"));
        }
        Ok(())
    }

    fn supply_invariant(&self) -> &'static str {
        "IV-T57-01"
    }
}

/// proptest strategies for SEP-57 runs.
pub mod strategies {
    use super::*;
    use crate::runner::{strategies::action, Step};
    use proptest::prelude::*;

    fn amount() -> impl Strategy<Value = i128> {
        prop_oneof![12 => 0i128..=300, 1 => Just(0i128), 2 => 301i128..=1_000, 1 => -20i128..=-1]
    }

    fn distinct() -> impl Strategy<Value = (usize, usize)> {
        (0..ACTORS, 1..ACTORS).prop_map(|(a, d)| (a, (a + d) % ACTORS))
    }

    pub fn control() -> impl Strategy<Value = RwaAction> {
        prop_oneof![
            3 => (0..ACTORS, 0..ACTORS, amount()).prop_map(|(from, to, amount)| RwaAction::Forced { from, to, amount }),
            2 => (0..ACTORS, amount()).prop_map(|(user, amount)| RwaAction::Burn { user, amount }),
            2 => (distinct(), prop::bool::weighted(0.8)).prop_map(|((old, new), mapped)| RwaAction::Recover { old, new, mapped }),
            2 => (0..ACTORS, any::<bool>()).prop_map(|(user, freeze)| RwaAction::SetFrozen { user, freeze }),
            3 => (0..ACTORS, amount()).prop_map(|(user, amount)| RwaAction::FreezePartial { user, amount }),
            2 => (0..ACTORS, amount()).prop_map(|(user, amount)| RwaAction::UnfreezePartial { user, amount }),
            1 => Just(RwaAction::Pause),
            2 => Just(RwaAction::Unpause),
            1 => Just(RwaAction::ResetCompliance),
            1 => Just(RwaAction::ResetIdentityVerifier),
        ]
    }

    pub fn rwa_action() -> impl Strategy<Value = RwaAction> {
        prop_oneof![
            10 => control(),
            2 => (0..ACTORS, prop::bool::weighted(0.7)).prop_map(|(user, ok)| RwaAction::SetVerified { user, ok }),
            1 => prop::bool::weighted(0.6).prop_map(RwaAction::SetTransferOk),
            1 => prop::bool::weighted(0.3).prop_map(RwaAction::HooksPanic),
            2 => control().prop_map(|x| RwaAction::Unauthorised(Box::new(x))),
        ]
    }

    pub fn sequence() -> impl Strategy<Value = Vec<Step<RwaAction>>> {
        let step = prop_oneof![3 => action().prop_map(Step::Token), 2 => rwa_action().prop_map(Step::Ext)];
        proptest::collection::vec(step, 1..28)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(env: &Env) -> RwaState {
        RwaState {
            verified: [true, true, true, false],
            frozen: [false; ACTORS],
            frozen_tokens: [0; ACTORS],
            recovery: [None; ACTORS],
            paused: false,
            transfer_ok: true,
            hooks_panic: false,
            stranger: Address::generate(env),
        }
    }

    struct Dummy;
    fn ext() -> RwaExt {
        // Calls are never made by `gate`; a dummy adapter is enough.
        RwaExt {
            operator: Address::generate(&Env::default()),
            calls: Box::new(Dummy),
            initially_verified: [true; ACTORS],
            forced_requires_verified_to: true,
        }
    }
    impl RwaCalls for Dummy {
        fn forced_transfer(&self, _: &Env, _: &Address, _: &Address, _: &Address, _: i128, _: &Address) -> Outcome {
            unreachable!()
        }
        fn burn(&self, _: &Env, _: &Address, _: &Address, _: i128, _: &Address) -> Outcome {
            unreachable!()
        }
        fn recover_balance(&self, _: &Env, _: &Address, _: &Address, _: &Address, _: &Address) -> (Outcome, Option<bool>) {
            unreachable!()
        }
        fn set_address_frozen(&self, _: &Env, _: &Address, _: &Address, _: bool, _: &Address) -> Outcome {
            unreachable!()
        }
        fn freeze_partial(&self, _: &Env, _: &Address, _: &Address, _: i128, _: &Address) -> Outcome {
            unreachable!()
        }
        fn unfreeze_partial(&self, _: &Env, _: &Address, _: &Address, _: i128, _: &Address) -> Outcome {
            unreachable!()
        }
        fn pause(&self, _: &Env, _: &Address, _: &Address) -> Outcome {
            unreachable!()
        }
        fn unpause(&self, _: &Env, _: &Address, _: &Address) -> Outcome {
            unreachable!()
        }
        fn set_compliance(&self, _: &Env, _: &Address, _: &Address, _: &Address) -> Outcome {
            unreachable!()
        }
        fn set_identity_verifier(&self, _: &Env, _: &Address, _: &Address, _: &Address) -> Outcome {
            unreachable!()
        }
        fn is_frozen(&self, _: &Env, _: &Address, _: &Address) -> bool {
            unreachable!()
        }
        fn frozen_tokens(&self, _: &Env, _: &Address, _: &Address) -> i128 {
            unreachable!()
        }
        fn paused(&self, _: &Env, _: &Address) -> bool {
            unreachable!()
        }
        fn compliance(&self) -> Address {
            unreachable!()
        }
        fn identity_verifier(&self) -> Address {
            unreachable!()
        }
        fn set_verified(&self, _: &Env, _: &Address, _: bool) {}
        fn set_recovery(&self, _: &Env, _: &Address, _: &Address) {}
        fn set_transfer_ok(&self, _: &Env, _: bool) {}
        fn set_hooks_panic(&self, _: &Env, _: bool) {}
    }

    #[test]
    fn transfer_gates_follow_the_oz_check_order() {
        let env = Env::default();
        let e = ext();
        let mut st = state(&env);
        let mut m = Model::new(100);
        m.balances = [100, 0, 0, 0];
        let t = |to| Action::Transfer { from: 0, to, amount: 50 };
        assert!(e.gate(&st, &m, &t(1)).is_none());
        assert_eq!(e.gate(&st, &m, &t(3)).unwrap().code, Some((ERR_IDENTITY, "IV-T57-11")));
        st.frozen_tokens[0] = 60;
        assert_eq!(e.gate(&st, &m, &t(1)).unwrap().code, Some((ERR_INSUFFICIENT_FREE, "IV-T57-07")));
        st.frozen[1] = true;
        assert_eq!(e.gate(&st, &m, &t(1)).unwrap().invariant, "IV-T57-06");
        st.paused = true;
        assert_eq!(e.gate(&st, &m, &t(1)).unwrap().code, Some((ERR_PAUSED, "IV-T57-09")));
        // An ordinary overdraft also fails with 303 in OZ (free balance checked first).
        let st = state(&env);
        assert_eq!(e.gate(&st, &m, &Action::Transfer { from: 1, to: 2, amount: 1 }).unwrap().invariant, "IV-S41-04");
    }

    #[test]
    fn mint_requires_a_verified_recipient_and_burn_is_not_sep41() {
        let env = Env::default();
        let e = ext();
        let st = state(&env);
        let m = Model::new(100);
        assert_eq!(e.gate(&st, &m, &Action::Mint { to: 3, amount: 1 }).unwrap().invariant, "IV-T57-02");
        assert!(e.gate(&st, &m, &Action::Mint { to: 0, amount: 1 }).is_none());
        assert!(!e.supports(&Action::Burn { from: 0, amount: 1 }));
        assert!(e.supports(&Action::Approve { from: 0, spender: 1, amount: 1, expires_in: 1 }));
    }
}
