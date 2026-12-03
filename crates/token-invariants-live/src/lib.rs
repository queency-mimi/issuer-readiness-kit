// SPDX-License-Identifier: Apache-2.0
//! `token-invariants run`: the `sep41-core` and `sep57-trex` packs against a SEP-57 token that is
//! deployed on testnet (INV-022).
//!
//! The oracle is the same as in the local harness: the reference [`Model`] and the SEP-41 event
//! matching. What differs is the transport, and therefore what can be observed:
//!
//! * One scripted sequence, not property-based: every successful action is a real transaction.
//! * A failing call is rejected at simulation, so nothing is applied (IV-EVT-06 is not observable).
//! * The token's other holders cannot be enumerated: supply is checked as a delta from the start.
//! * The caller holds the operator key. The identity verifier must offer `set_verified(account,
//!   bool)` and `set_recovery(old, new)`, as the kit's demo registry does.

pub mod chain;
mod script;

pub use chain::{Chain, Error, Key, DEFAULT_RPC};
pub use script::{run, Outcome, Report, Status, Target, PACKS};
