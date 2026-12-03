// SPDX-License-Identifier: Apache-2.0
//! Invariant catalogue and scenario-pack export for `token-invariants`.
//!
//! No Soroban dependency here: this crate is pure data so that other tools
//! (dtc-kit's conformance runner, a TypeScript consumer) can read the same
//! catalogue through the exported JSON.

pub mod catalogue;
pub mod pack;
pub mod scenario_pack;

pub use catalogue::{Basis, Invariant, Level, Status, CATALOGUE};
