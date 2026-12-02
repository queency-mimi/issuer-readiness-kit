// SPDX-License-Identifier: Apache-2.0
//! List-managed tokens: the OpenZeppelin allowlist and blocklist extensions
//! (packs `oz-allowlist`, `oz-blocklist`; IV-OZA-01..08, IV-OZB-01..07).
//!
//! The extension adds list-management actions and a list model to the SEP-41
//! runner. The subject supplies its list functions through [`ListCalls`], so the
//! harness stays independent of OZ.

use crate::events::{self, Data};
use crate::model::{Action, Model, ACTORS};
use crate::runner::{Extension, Gate, Outcome, Sut, Violation};
use soroban_sdk::{testutils::Address as _, Address, Env};

/// Allowlist (default deny) or blocklist (default allow).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Allow,
    Block,
}

impl Mode {
    /// Contract error code OZ uses for a list rejection.
    pub fn code(self) -> u32 {
        match self {
            Mode::Allow => 113,
            Mode::Block => 114,
        }
    }
    fn inv(self, allow: &'static str, block: &'static str) -> &'static str {
        match self {
            Mode::Allow => allow,
            Mode::Block => block,
        }
    }
    /// Event name for setting (`on`) or clearing the list flag.
    fn event(self, on: bool) -> &'static str {
        match (self, on) {
            (Mode::Allow, true) => "user_allowed",
            (Mode::Allow, false) => "user_disallowed",
            (Mode::Block, true) => "user_blocked",
            (Mode::Block, false) => "user_unblocked",
        }
    }
}

/// The subject's list functions. `on = true` is `allow_user` / `block_user`.
pub trait ListCalls {
    fn set(&self, env: &Env, contract: &Address, user: &Address, on: bool, operator: &Address) -> Outcome;
    /// `allowed(user)` / `blocked(user)`.
    fn listed(&self, env: &Env, contract: &Address, user: &Address) -> bool;
}

/// List-management actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListAction {
    /// The operator sets or clears the flag of an actor.
    Set { user: usize, on: bool },
    /// A non-operator tries (and must fail, IV-OZA-06 / IV-OZB-06).
    SetByStranger { user: usize, on: bool },
    /// The operator is named but does not sign (must fail).
    SetWithoutAuth { user: usize, on: bool },
}

#[derive(Debug, Clone)]
pub struct ListState {
    pub listed: [bool; ACTORS],
    /// Has the flag of this actor ever been set by the operator?
    pub touched: [bool; ACTORS],
    stranger: Address,
}

pub struct ListExt {
    pub mode: Mode,
    pub operator: Address,
    pub calls: Box<dyn ListCalls>,
    /// Does the subject declare that `mint` is list-gated (IV-OZA-07 probe)? OZ does not gate
    /// mint; a deployment claiming allowlist-only holders must. The harness checks that the
    /// subject behaves as declared.
    pub mint_gated: bool,
}

impl ListExt {
    fn blocked_by_list(&self, st: &ListState, i: usize) -> bool {
        match self.mode {
            Mode::Allow => !st.listed[i],
            Mode::Block => st.listed[i],
        }
    }
}

fn v(invariant: &'static str, step: usize, detail: impl Into<String>) -> Violation {
    Violation { invariant, step, detail: detail.into() }
}

impl Extension for ListExt {
    type Action = ListAction;
    type State = ListState;

    fn init(&self, sut: &Sut) -> ListState {
        ListState { listed: [false; ACTORS], touched: [false; ACTORS], stranger: Address::generate(&sut.env) }
    }

    fn gate(&self, st: &ListState, _base: &Model, a: &Action) -> Option<Gate> {
        let m = self.mode;
        let code = Some((m.code(), m.inv("IV-OZA-08", "IV-OZB-07")));
        let ends = |from: usize, to: usize| self.blocked_by_list(st, from) || self.blocked_by_list(st, to);
        match *a {
            Action::Transfer { from, to, .. } | Action::TransferMuxed { from, to, .. } | Action::TransferFrom { from, to, .. }
                if ends(from, to) =>
            {
                Some(Gate { invariant: m.inv("IV-OZA-01", "IV-OZB-01"), code })
            }
            Action::Approve { from, .. } | Action::Burn { from, .. } | Action::BurnFrom { from, .. } if self.blocked_by_list(st, from) => {
                Some(Gate { invariant: m.inv("IV-OZA-02", "IV-OZB-02"), code })
            }
            // IV-OZA-07: mint is gated only if the subject declares it.
            Action::Mint { to, .. } if m == Mode::Allow && self.mint_gated && self.blocked_by_list(st, to) => {
                Some(Gate { invariant: "IV-OZA-07", code })
            }
            _ => None,
        }
    }

    fn mismatch(&self, st: &ListState, a: &Action) -> Option<&'static str> {
        match *a {
            Action::Mint { to, .. } if self.mode == Mode::Allow && self.blocked_by_list(st, to) => Some("IV-OZA-07"),
            _ => None,
        }
    }

    fn step(
        &self,
        sut: &Sut,
        st: &mut ListState,
        _base: &mut Model,
        a: &ListAction,
        step: usize,
    ) -> Result<Vec<events::Decoded>, Violation> {
        let env = &sut.env;
        let m = self.mode;
        let auth_inv = m.inv("IV-OZA-06", "IV-OZB-06");
        match *a {
            ListAction::Set { user, on } => {
                let out = self.calls.set(env, &sut.contract, &sut.actors[user], on, &self.operator);
                let auths: Vec<Address> = env.auths().into_iter().map(|(x, _)| x).collect();
                let observed = events::decode_last(env, &sut.contract);
                if !out.ok {
                    return Err(v(auth_inv, step, format!("{a:?}: the operator's call failed (code {:?})", out.code)));
                }
                if !auths.contains(&self.operator) {
                    return Err(v(auth_inv, step, format!("{a:?}: succeeded without the operator's authorisation")));
                }
                if let Some(e) = observed.iter().find(|e| matches!(e.name.as_str(), "transfer" | "mint" | "burn" | "clawback")) {
                    return Err(v(m.inv("IV-OZA-03", "IV-OZB-03"), step, format!("{a:?}: a list change emitted a value event {e:?}")));
                }
                let changed = st.listed[user] != on;
                let want = events::expected(m.event(on), &[&sut.actors[user]], Data::Empty);
                let shape_ok =
                    |o: &[events::Decoded]| o.len() == 1 && o[0].name == want.name && o[0].addrs == want.addrs && o[0].data == Data::Empty;
                if changed && !shape_ok(&observed) {
                    return Err(v(
                        m.inv("IV-OZA-04", "IV-OZB-04"),
                        step,
                        format!("{a:?}: expected exactly one [{}, user] with empty data, observed {observed:?}", want.name),
                    ));
                }
                if !changed && !observed.is_empty() {
                    return Err(v(m.inv("IV-OZA-04", "IV-OZB-04"), step, format!("{a:?}: no state change but events {observed:?}")));
                }
                st.listed[user] = on;
                st.touched[user] = true;
                Ok(observed)
            }
            ListAction::SetByStranger { user, on } => {
                let out = self.calls.set(env, &sut.contract, &sut.actors[user], on, &st.stranger);
                let observed = events::decode_last(env, &sut.contract);
                if out.ok || !observed.is_empty() {
                    return Err(v(auth_inv, step, format!("{a:?}: a non-operator call returned ok={} with events {observed:?}", out.ok)));
                }
                Ok(vec![])
            }
            ListAction::SetWithoutAuth { user, on } => {
                env.set_auths(&[]);
                let out = self.calls.set(env, &sut.contract, &sut.actors[user], on, &self.operator);
                let observed = events::decode_last(env, &sut.contract);
                env.mock_all_auths();
                if out.ok || !observed.is_empty() {
                    return Err(v(
                        auth_inv,
                        step,
                        format!("{a:?}: an unsigned operator call returned ok={} with events {observed:?}", out.ok),
                    ));
                }
                Ok(vec![])
            }
        }
    }

    fn attribute(&self, _a: &ListAction) -> &'static str {
        // A list action that changes a balance, allowance or the supply.
        self.mode.inv("IV-OZA-03", "IV-OZB-03")
    }

    fn check(&self, sut: &Sut, st: &ListState, _base: &Model, step: usize) -> Result<(), Violation> {
        let m = self.mode;
        for i in 0..ACTORS {
            let got = self.calls.listed(&sut.env, &sut.contract, &sut.actors[i]);
            if got != st.listed[i] {
                let inv = if st.touched[i] { m.inv("IV-OZA-03", "IV-OZB-03") } else { m.inv("IV-OZA-05", "IV-OZB-05") };
                return Err(v(inv, step, format!("listed(actor {i}) is {got}, model says {}", st.listed[i])));
            }
        }
        if self.calls.listed(&sut.env, &sut.contract, &st.stranger) {
            return Err(v(m.inv("IV-OZA-05", "IV-OZB-05"), step, "an address never listed reads as listed"));
        }
        if !events::decode_last(&sut.env, &sut.contract).is_empty() {
            return Err(v("IV-S41-22", step, "the list read function emitted an event"));
        }
        Ok(())
    }
}

/// proptest strategies mixing SEP-41 actions and list management.
pub mod strategies {
    use super::*;
    use crate::runner::{strategies::action, Step};
    use proptest::prelude::*;

    pub fn list_action() -> impl Strategy<Value = ListAction> {
        prop_oneof![
            8 => (0..ACTORS, any::<bool>()).prop_map(|(user, on)| ListAction::Set { user, on }),
            1 => (0..ACTORS, any::<bool>()).prop_map(|(user, on)| ListAction::SetByStranger { user, on }),
            1 => (0..ACTORS, any::<bool>()).prop_map(|(user, on)| ListAction::SetWithoutAuth { user, on }),
        ]
    }

    pub fn sequence() -> impl Strategy<Value = Vec<Step<ListAction>>> {
        let step = prop_oneof![3 => action().prop_map(Step::Token), 2 => list_action().prop_map(Step::Ext)];
        proptest::collection::vec(step, 1..28)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoCalls;
    impl ListCalls for NoCalls {
        fn set(&self, _: &Env, _: &Address, _: &Address, _: bool, _: &Address) -> Outcome {
            Outcome::OK
        }
        fn listed(&self, _: &Env, _: &Address, _: &Address) -> bool {
            false
        }
    }

    fn ext(env: &Env, mode: Mode, mint_gated: bool) -> (ListExt, ListState) {
        let e = ListExt { mode, operator: Address::generate(env), calls: Box::new(NoCalls), mint_gated };
        let st = ListState { listed: [true, false, false, false], touched: [true, false, false, false], stranger: Address::generate(env) };
        (e, st)
    }

    #[test]
    fn allowlist_gates_both_ends_and_owner_paths() {
        let env = Env::default();
        let (e, st) = ext(&env, Mode::Allow, false);
        let m = Model::new(100);
        let g = e.gate(&st, &m, &Action::Transfer { from: 0, to: 1, amount: 1 }).unwrap();
        assert_eq!((g.invariant, g.code), ("IV-OZA-01", Some((113, "IV-OZA-08"))));
        // The spender need not be allowed.
        assert!(e.gate(&st, &m, &Action::TransferFrom { spender: 3, from: 0, to: 0, amount: 1 }).is_none());
        assert_eq!(e.gate(&st, &m, &Action::Approve { from: 2, spender: 0, amount: 1, expires_in: 5 }).unwrap().invariant, "IV-OZA-02");
        assert_eq!(e.gate(&st, &m, &Action::BurnFrom { spender: 0, from: 1, amount: 1 }).unwrap().invariant, "IV-OZA-02");
        // Mint is not gated unless the subject declares it (IV-OZA-07 probe).
        assert!(e.gate(&st, &m, &Action::Mint { to: 2, amount: 1 }).is_none());
        assert_eq!(e.mismatch(&st, &Action::Mint { to: 2, amount: 1 }), Some("IV-OZA-07"));
        let (gated, st2) = ext(&env, Mode::Allow, true);
        assert_eq!(gated.gate(&st2, &m, &Action::Mint { to: 2, amount: 1 }).unwrap().invariant, "IV-OZA-07");
    }

    #[test]
    fn blocklist_is_the_mirror() {
        let env = Env::default();
        let (e, st) = ext(&env, Mode::Block, false);
        let m = Model::new(100);
        // Actor 0 is blocked; 1..3 are not.
        let g = e.gate(&st, &m, &Action::Transfer { from: 1, to: 0, amount: 1 }).unwrap();
        assert_eq!((g.invariant, g.code), ("IV-OZB-01", Some((114, "IV-OZB-07"))));
        assert!(e.gate(&st, &m, &Action::Transfer { from: 1, to: 2, amount: 1 }).is_none());
        assert_eq!(e.gate(&st, &m, &Action::Burn { from: 0, amount: 1 }).unwrap().invariant, "IV-OZB-02");
        assert_eq!(e.mismatch(&st, &Action::Mint { to: 0, amount: 1 }), None);
    }
}
