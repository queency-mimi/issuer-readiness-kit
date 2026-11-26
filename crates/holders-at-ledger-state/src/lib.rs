// SPDX-License-Identifier: Apache-2.0
//! State at any past ledger (idea A1, stellar-rpc#375): a ledger-entry version
//! index built from the public Galexie lake, `getLedgerEntries` at ledger N
//! (library, CLI and a local JSON-RPC server), and a fork export in the
//! soroban-ledger-snapshot format. SPEC section 14 is normative.

pub mod compare;
pub mod fork;
pub mod holders;
pub mod index;
pub mod ingest;
pub mod query;
pub mod rpc_client;
pub mod server;

pub use index::{Resolved, StateIndex};
pub use query::{get_ledger_entries, LedgerEntriesAt};
