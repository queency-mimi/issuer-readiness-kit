// SPDX-License-Identifier: Apache-2.0
//! Stable error codes (SPEC section 9). Codes never change meaning.

use thiserror::Error;

/// Machine-readable error code. The string form is part of the CLI contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    InvalidArgument,
    InvalidAddress,
    InvalidAmount,
    InvalidAsset,
    NonCanonicalValue,
    TimeFuture,
    TimeBeforeGenesis,
    ResolverUnavailable,
    ResolverDisagree,
    BaselineUnavailable,
    BaselineSchema,
    LakeUnavailable,
    LakeGap,
    XdrDecode,
    UnsupportedAssetClass,
    NegativeBalance,
    DuplicateHolder,
    SupplyMismatch,
    HashMismatch,
    SchemaViolation,
    NotImplemented,
}

impl ErrorCode {
    /// The stable string code, e.g. `E_TIME_FUTURE`.
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorCode::InvalidArgument => "E_INVALID_ARGUMENT",
            ErrorCode::InvalidAddress => "E_INVALID_ADDRESS",
            ErrorCode::InvalidAmount => "E_INVALID_AMOUNT",
            ErrorCode::InvalidAsset => "E_INVALID_ASSET",
            ErrorCode::NonCanonicalValue => "E_NON_CANONICAL_VALUE",
            ErrorCode::TimeFuture => "E_TIME_FUTURE",
            ErrorCode::TimeBeforeGenesis => "E_TIME_BEFORE_GENESIS",
            ErrorCode::ResolverUnavailable => "E_RESOLVER_UNAVAILABLE",
            ErrorCode::ResolverDisagree => "E_RESOLVER_DISAGREE",
            ErrorCode::BaselineUnavailable => "E_BASELINE_UNAVAILABLE",
            ErrorCode::BaselineSchema => "E_BASELINE_SCHEMA",
            ErrorCode::LakeUnavailable => "E_LAKE_UNAVAILABLE",
            ErrorCode::LakeGap => "E_LAKE_GAP",
            ErrorCode::XdrDecode => "E_XDR_DECODE",
            ErrorCode::UnsupportedAssetClass => "E_UNSUPPORTED_ASSET_CLASS",
            ErrorCode::NegativeBalance => "E_NEGATIVE_BALANCE",
            ErrorCode::DuplicateHolder => "E_DUPLICATE_HOLDER",
            ErrorCode::SupplyMismatch => "E_SUPPLY_MISMATCH",
            ErrorCode::HashMismatch => "E_HASH_MISMATCH",
            ErrorCode::SchemaViolation => "E_SCHEMA_VIOLATION",
            ErrorCode::NotImplemented => "E_NOT_IMPLEMENTED",
        }
    }

    /// Process exit code used by the CLI (SPEC section 8.4).
    pub fn exit_code(self) -> i32 {
        match self {
            ErrorCode::InvalidArgument | ErrorCode::InvalidAddress | ErrorCode::InvalidAmount | ErrorCode::InvalidAsset => 2,
            ErrorCode::SupplyMismatch => 3,
            ErrorCode::HashMismatch | ErrorCode::SchemaViolation => 4,
            ErrorCode::NotImplemented => 70,
            _ => 1,
        }
    }
}

/// Error carrying a stable code and a human message.
#[derive(Debug, Error)]
#[error("{}: {message}", code.as_str())]
pub struct HalError {
    pub code: ErrorCode,
    pub message: String,
}

impl HalError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }
}

pub type Result<T> = std::result::Result<T, HalError>;
