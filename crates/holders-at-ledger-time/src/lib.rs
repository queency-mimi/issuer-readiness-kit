// SPDX-License-Identifier: Apache-2.0
//! Time to ledger resolution (SPEC section 6).
//!
//! Contract: for a UTC instant `T`, return the greatest ledger whose close time
//! is `<= T` (the ledger that was current at `T`). A record date is therefore
//! "state after the last ledger closed at or before T".

use hal_core::error::{ErrorCode, HalError, Result};
use hal_core::timefmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LedgerRef {
    pub sequence: u32,
    pub closed_at_unix: u64,
}

/// What the user asked for: a ledger, or an instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeSpec {
    Ledger(u32),
    Unix(u64),
}

impl TimeSpec {
    /// Accepts `ledger:60559443`, `@1767225600` or `2026-01-01T00:00:00Z`.
    /// Date-only input is rejected: it would hide a close-of-business choice.
    pub fn parse(s: &str) -> Result<TimeSpec> {
        if let Some(n) = s.strip_prefix("ledger:") {
            let seq: u32 = n.parse().map_err(|_| HalError::new(ErrorCode::InvalidArgument, format!("bad ledger number {n:?}")))?;
            return Ok(TimeSpec::Ledger(seq));
        }
        if let Some(n) = s.strip_prefix('@') {
            let t: u64 = n.parse().map_err(|_| HalError::new(ErrorCode::InvalidArgument, format!("bad unix time {n:?}")))?;
            return Ok(TimeSpec::Unix(t));
        }
        timefmt::rfc3339_to_unix(s).map(TimeSpec::Unix)
    }
}

/// A source of ledger close times. Implementations: Stellar Expert (HAL-004),
/// lake HEAD bisection (HAL-005), a fallback chain (HAL-006).
pub trait LedgerResolver {
    /// Short stable name recorded in `provenance.resolver.method`.
    fn name(&self) -> &'static str;
    /// Greatest ledger with `closed_at <= unix`.
    fn ledger_at_or_before(&self, unix: u64) -> Result<LedgerRef>;
    /// Close time of an exact ledger.
    fn ledger(&self, sequence: u32) -> Result<LedgerRef>;
}

/// Pure bisection over a monotone `closed_at(seq)` function on `[lo, hi]`.
///
/// Returns the greatest `s` in `[lo, hi]` with `closed_at(s) <= target`.
/// `E_TIME_BEFORE_GENESIS` if even `lo` closes after `target`;
/// `E_TIME_FUTURE` if `target` is after `hi`'s close time (the lake may simply
/// not have caught up; the message says so).
/// Cost: at most `2 + ceil(log2(hi - lo + 1))` calls to `closed_at`.
pub fn bisect_at_or_before(lo: u32, hi: u32, target: u64, closed_at: &mut dyn FnMut(u32) -> Result<u64>) -> Result<LedgerRef> {
    if lo > hi {
        return Err(HalError::new(ErrorCode::InvalidArgument, "empty ledger range"));
    }
    let lo_t = closed_at(lo)?;
    if lo_t > target {
        return Err(HalError::new(ErrorCode::TimeBeforeGenesis, format!("{target} is before ledger {lo} (closed {lo_t})")));
    }
    let hi_t = closed_at(hi)?;
    if hi_t <= target {
        // `hi` closed at or before target. If target is strictly later, newer
        // ledgers may exist that we cannot see.
        if hi_t < target {
            return Err(HalError::new(
                ErrorCode::TimeFuture,
                format!("{target} is after the newest known ledger {hi} (closed {hi_t}); the source may lag the network"),
            ));
        }
        return Ok(LedgerRef { sequence: hi, closed_at_unix: hi_t });
    }
    // Invariant: closed_at(a) <= target < closed_at(b).
    let (mut a, mut a_t, mut b) = (lo, lo_t, hi);
    while b - a > 1 {
        let mid = a + (b - a) / 2;
        let t = closed_at(mid)?;
        if t <= target {
            a = mid;
            a_t = t;
        } else {
            b = mid;
        }
    }
    Ok(LedgerRef { sequence: a, closed_at_unix: a_t })
}

fn not_built<T>(task: &str) -> Result<T> {
    Err(HalError::new(ErrorCode::NotImplemented, format!("ledger resolver not built yet ({task})")))
}

/// Stellar Expert public API (primary resolver). Not built yet (HAL-004): calls return `E_NOT_IMPLEMENTED`.
#[derive(Debug, Clone)]
pub struct StellarExpertResolver {
    /// e.g. `https://api.stellar.expert/explorer/public`
    pub base_url: String,
}

impl LedgerResolver for StellarExpertResolver {
    fn name(&self) -> &'static str {
        "stellar-expert"
    }
    fn ledger_at_or_before(&self, _unix: u64) -> Result<LedgerRef> {
        not_built("HAL-004")
    }
    fn ledger(&self, _sequence: u32) -> Result<LedgerRef> {
        not_built("HAL-004")
    }
}

/// Bisection over HEAD requests to the Galexie lake; reads the
/// `x-amz-meta-start-ledger-close-time` header, no body download.
/// Not built yet (HAL-005): calls return `E_NOT_IMPLEMENTED`.
#[derive(Debug, Clone)]
pub struct LakeBisectResolver {
    pub bucket_url: String,
}

impl LedgerResolver for LakeBisectResolver {
    fn name(&self) -> &'static str {
        "lake-bisect"
    }
    fn ledger_at_or_before(&self, _unix: u64) -> Result<LedgerRef> {
        not_built("HAL-005")
    }
    fn ledger(&self, _sequence: u32) -> Result<LedgerRef> {
        not_built("HAL-005")
    }
}

/// Try `primary`; on `E_RESOLVER_UNAVAILABLE` use `fallback`. If both answer and
/// differ, fail with `E_RESOLVER_DISAGREE` when cross-checking is on.
/// Not built yet (HAL-006): calls return `E_NOT_IMPLEMENTED`.
pub struct FallbackResolver<A: LedgerResolver, B: LedgerResolver> {
    pub primary: A,
    pub fallback: B,
    pub cross_check: bool,
}

impl<A: LedgerResolver, B: LedgerResolver> LedgerResolver for FallbackResolver<A, B> {
    fn name(&self) -> &'static str {
        "fallback"
    }
    fn ledger_at_or_before(&self, _unix: u64) -> Result<LedgerRef> {
        not_built("HAL-006")
    }
    fn ledger(&self, _sequence: u32) -> Result<LedgerRef> {
        not_built("HAL-006")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unbuilt_resolvers_return_an_error_instead_of_panicking() {
        let expert = || StellarExpertResolver { base_url: String::new() };
        let lake = || LakeBisectResolver { bucket_url: String::new() };
        let both = FallbackResolver { primary: expert(), fallback: lake(), cross_check: false };
        let resolvers: [&dyn LedgerResolver; 3] = [&expert(), &lake(), &both];
        for r in resolvers {
            assert_eq!(r.ledger_at_or_before(1).unwrap_err().code, ErrorCode::NotImplemented, "{}", r.name());
            assert_eq!(r.ledger(2).unwrap_err().code, ErrorCode::NotImplemented, "{}", r.name());
        }
    }

    /// Synthetic monotone chain: ledger s closes at 1_000 + 5*s + (s % 3 == 0) as jitter.
    fn close(s: u32) -> u64 {
        1_000 + 5 * s as u64 + u64::from(s.is_multiple_of(3))
    }

    fn run(lo: u32, hi: u32, target: u64) -> (Result<LedgerRef>, u32) {
        let mut calls = 0;
        let r = bisect_at_or_before(lo, hi, target, &mut |s| {
            calls += 1;
            Ok(close(s))
        });
        (r, calls)
    }

    #[test]
    fn exact_before_and_after_a_close_time() {
        let t = close(5_000);
        assert_eq!(run(2, 1_000_000, t).0.unwrap().sequence, 5_000);
        assert_eq!(run(2, 1_000_000, t - 1).0.unwrap().sequence, 4_999);
        assert_eq!(run(2, 1_000_000, t + 1).0.unwrap().sequence, 5_000);
    }

    #[test]
    fn boundaries() {
        assert_eq!(run(2, 100, close(2)).0.unwrap().sequence, 2);
        assert_eq!(run(2, 100, close(100)).0.unwrap().sequence, 100);
        assert_eq!(run(2, 100, close(2) - 1).0.unwrap_err().code, ErrorCode::TimeBeforeGenesis);
        assert_eq!(run(2, 100, close(100) + 1).0.unwrap_err().code, ErrorCode::TimeFuture);
    }

    #[test]
    fn probe_count_is_logarithmic() {
        let (r, calls) = run(2, 65_235_013, close(40_000_000));
        assert_eq!(r.unwrap().sequence, 40_000_000);
        assert!(calls <= 2 + 26, "{calls}");
    }

    #[test]
    fn parses_time_specs() {
        assert_eq!(TimeSpec::parse("ledger:60559443").unwrap(), TimeSpec::Ledger(60_559_443));
        assert_eq!(TimeSpec::parse("@1767225600").unwrap(), TimeSpec::Unix(1_767_225_600));
        assert_eq!(TimeSpec::parse("2026-01-01T00:00:00Z").unwrap(), TimeSpec::Unix(1_767_225_600));
        assert!(TimeSpec::parse("2026-01-01").is_err());
    }
}
