// SPDX-License-Identifier: Apache-2.0
//! Core types for holders-at-ledger: errors, amounts, addresses, assets,
//! canonical JSON, hashing, the `HoldersSnapshot` document and lake layout.
//!
//! Normative behaviour is in SPEC.md. Everything here is pure (no I/O).

pub mod amount;
pub mod asset;
pub mod canonical;
pub mod error;
pub mod lake;
pub mod snapshot;
pub mod strkey;
pub mod timefmt;

pub use amount::Amount;
pub use asset::AssetId;
pub use error::{ErrorCode, HalError, Result};
pub use snapshot::HoldersSnapshot;

/// Schema version written into every snapshot (SPEC section 3).
pub const SCHEMA_VERSION: &str = "1.0.0";

/// Pubnet network passphrase (SPEC section 3.2).
pub const PUBNET_PASSPHRASE: &str = "Public Global Stellar Network ; September 2015";
/// Testnet network passphrase.
pub const TESTNET_PASSPHRASE: &str = "Test SDF Network ; September 2015";
