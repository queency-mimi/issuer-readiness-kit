// SPDX-License-Identifier: Apache-2.0
//! Reference model of a SEP-41 token: what balances, allowances and supply
//! should be after each action. Pure Rust, no Soroban types.

use std::collections::BTreeMap;

/// Number of fungible-holder actors (alice, bob, carol, spender).
pub const ACTORS: usize = 4;
pub const ACTOR_NAMES: [&str; ACTORS] = ["alice", "bob", "carol", "spender"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Mint {
        to: usize,
        amount: i128,
    },
    Transfer {
        from: usize,
        to: usize,
        amount: i128,
    },
    /// `transfer` to a muxed destination `M...` (base = actor `to`, multiplexing id `id`). IV-S41-21.
    TransferMuxed {
        from: usize,
        to: usize,
        id: u64,
        amount: i128,
    },
    /// `live_until_ledger = now + expires_in` (in the past when negative: IV-S41-12).
    Approve {
        from: usize,
        spender: usize,
        amount: i128,
        expires_in: i32,
    },
    TransferFrom {
        spender: usize,
        from: usize,
        to: usize,
        amount: i128,
    },
    Burn {
        from: usize,
        amount: i128,
    },
    BurnFrom {
        spender: usize,
        from: usize,
        amount: i128,
    },
    /// Admin clawback (non-SEP-41 function; only for subjects that expose it). IV-S41-16.
    Clawback {
        from: usize,
        amount: i128,
    },
    /// Advance the ledger sequence (allowance expiry, IV-S41-11).
    Advance {
        ledgers: u32,
    },
}

impl Action {
    pub fn amount(&self) -> i128 {
        match self {
            Action::Mint { amount, .. }
            | Action::Transfer { amount, .. }
            | Action::TransferMuxed { amount, .. }
            | Action::Approve { amount, .. }
            | Action::TransferFrom { amount, .. }
            | Action::Burn { amount, .. }
            | Action::BurnFrom { amount, .. }
            | Action::Clawback { amount, .. } => *amount,
            Action::Advance { .. } => 0,
        }
    }

    /// The invariant a wrong outcome or state of this action is attributed to.
    pub fn invariant(&self, predicted_ok: bool) -> &'static str {
        if self.amount() < 0 {
            return "IV-S41-05";
        }
        match self {
            Action::Transfer { from, to, .. } | Action::TransferMuxed { from, to, .. } if from == to => return "IV-S41-02",
            Action::Transfer { amount: 0, .. }
            | Action::TransferFrom { amount: 0, .. }
            | Action::Burn { amount: 0, .. }
            | Action::BurnFrom { amount: 0, .. } => return "IV-S41-06",
            _ => {}
        }
        match (self, predicted_ok) {
            (Action::Mint { .. }, _) => "IV-S41-15",
            (Action::Transfer { .. }, true) => "IV-S41-01",
            (Action::Transfer { .. }, false) => "IV-S41-04",
            (Action::TransferMuxed { .. }, _) => "IV-S41-21",
            (Action::Approve { expires_in, .. }, _) if *expires_in < 0 => "IV-S41-12",
            (Action::Approve { .. }, _) => "IV-S41-07",
            (Action::TransferFrom { .. }, true) => "IV-S41-09",
            (Action::TransferFrom { .. }, false) => "IV-S41-10",
            (Action::Burn { .. }, true) => "IV-S41-13",
            (Action::Burn { .. }, false) => "IV-S41-04",
            (Action::BurnFrom { .. }, true) => "IV-S41-14",
            (Action::BurnFrom { .. }, false) => "IV-S41-10",
            (Action::Clawback { .. }, _) => "IV-S41-16",
            (Action::Advance { .. }, _) => "IV-S41-11",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Model {
    pub balances: [i128; ACTORS],
    pub supply: i128,
    /// (from, spender) -> (amount, live_until_ledger).
    pub allowances: BTreeMap<(usize, usize), (i128, u32)>,
    /// Current ledger sequence as the model believes it.
    pub ledger: u32,
}

impl Model {
    pub fn new(ledger: u32) -> Model {
        Model { ledger, ..Model::default() }
    }

    /// Spendable allowance: 0 once `live_until_ledger` has passed (SEP-41: an expired allowance is 0).
    pub fn allowance(&self, from: usize, spender: usize) -> i128 {
        match self.allowances.get(&(from, spender)) {
            Some((a, live_until)) if *live_until >= self.ledger => *a,
            _ => 0,
        }
    }

    pub fn live_until(&self, expires_in: i32) -> u32 {
        (self.ledger as i64 + expires_in as i64).max(0) as u32
    }

    /// Would the action succeed on a conforming token?
    pub fn predict(&self, a: &Action) -> bool {
        match *a {
            Action::Mint { amount, .. } => amount >= 0,
            Action::Transfer { from, amount, .. } | Action::TransferMuxed { from, amount, .. } => {
                amount >= 0 && self.balances[from] >= amount
            }
            Action::Approve { amount, expires_in, .. } => amount >= 0 && (amount == 0 || self.live_until(expires_in) >= self.ledger),
            Action::TransferFrom { spender, from, amount, .. } | Action::BurnFrom { spender, from, amount } => {
                amount >= 0 && self.allowance(from, spender) >= amount && self.balances[from] >= amount
            }
            Action::Burn { from, amount } | Action::Clawback { from, amount } => amount >= 0 && self.balances[from] >= amount,
            Action::Advance { .. } => true,
        }
    }

    fn spend(&mut self, from: usize, spender: usize, amount: i128) {
        if let Some((a, _)) = self.allowances.get_mut(&(from, spender)) {
            *a -= amount; // expiry unchanged (SEP-41 v0.5.1)
        }
    }

    /// Apply the action's effect (call only when `predict` is true).
    pub fn apply(&mut self, a: &Action) {
        match *a {
            Action::Mint { to, amount } => {
                self.balances[to] += amount;
                self.supply += amount;
            }
            Action::Transfer { from, to, amount } | Action::TransferMuxed { from, to, amount, .. } => {
                self.balances[from] -= amount;
                self.balances[to] += amount;
            }
            Action::Approve { from, spender, amount, expires_in } => {
                let lu = self.live_until(expires_in);
                self.allowances.insert((from, spender), (amount, lu));
            }
            Action::TransferFrom { spender, from, to, amount } => {
                self.spend(from, spender, amount);
                self.balances[from] -= amount;
                self.balances[to] += amount;
            }
            Action::Burn { from, amount } | Action::Clawback { from, amount } => {
                self.balances[from] -= amount;
                self.supply -= amount;
            }
            Action::BurnFrom { spender, from, amount } => {
                self.spend(from, spender, amount);
                self.balances[from] -= amount;
                self.supply -= amount;
            }
            Action::Advance { ledgers } => self.ledger += ledgers,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_tracks_supply_and_allowance() {
        let mut m = Model::new(100);
        for a in [
            Action::Mint { to: 0, amount: 100 },
            Action::Approve { from: 0, spender: 3, amount: 60, expires_in: 10 },
            Action::TransferFrom { spender: 3, from: 0, to: 1, amount: 40 },
        ] {
            assert!(m.predict(&a));
            m.apply(&a);
        }
        assert_eq!((m.balances[0], m.balances[1], m.supply, m.allowance(0, 3)), (60, 40, 100, 20));
        assert!(!m.predict(&Action::TransferFrom { spender: 3, from: 0, to: 1, amount: 21 }));
        assert!(!m.predict(&Action::Transfer { from: 1, to: 0, amount: 41 }));
    }

    #[test]
    fn expiry_and_past_ledger_rules() {
        let mut m = Model::new(100);
        m.apply(&Action::Approve { from: 0, spender: 3, amount: 5, expires_in: 10 });
        assert_eq!(m.allowance(0, 3), 5);
        m.apply(&Action::Advance { ledgers: 10 });
        assert_eq!(m.allowance(0, 3), 5, "valid through live_until_ledger inclusive");
        m.apply(&Action::Advance { ledgers: 1 });
        assert_eq!(m.allowance(0, 3), 0, "expired allowance reads as zero");
        assert!(!m.predict(&Action::Approve { from: 0, spender: 3, amount: 1, expires_in: -1 }));
        assert!(m.predict(&Action::Approve { from: 0, spender: 3, amount: 0, expires_in: -1 }));
        assert_eq!(Action::Approve { from: 0, spender: 3, amount: 1, expires_in: -1 }.invariant(false), "IV-S41-12");
        assert_eq!(Action::Transfer { from: 0, to: 1, amount: -1 }.invariant(false), "IV-S41-05");
    }
}
