// SPDX-License-Identifier: Apache-2.0
//! proptest harness running the invariant catalogue against a token under test.
//!
//! The harness never depends on a particular token implementation: a
//! [`Sut`] is an `Env` plus the contract address plus two closures for the
//! operations SEP-41 does not standardise (mint, total supply). SEP-41 calls go
//! through `soroban_sdk::token::TokenClient`, which works for any SEP-41
//! contract.

pub mod events;
pub mod model;
pub mod runner;
pub mod scenario;

pub use model::{Action, Model, ACTORS};
pub use runner::{outcome, run_actions, run_with, Extension, Gate, NoExt, Outcome, Step, Sut, Violation};

pub mod listed;
pub mod rwa;
