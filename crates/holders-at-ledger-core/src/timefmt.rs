// SPDX-License-Identifier: Apache-2.0
//! Civil-time conversion for UTC RFC 3339 timestamps with `Z` suffix and whole
//! seconds. No time-zone support on purpose: a record-date timestamp must be
//! unambiguous (SPEC section 6.1).

use crate::error::{ErrorCode, HalError, Result};

// Howard Hinnant's days_from_civil / civil_from_days.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `1767225596` -> `2025-12-31T23:59:56Z`.
pub fn unix_to_rfc3339(t: u64) -> String {
    let days = (t / 86_400) as i64;
    let rem = t % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, (rem % 3600) / 60, rem % 60)
}

/// Strict `YYYY-MM-DDTHH:MM:SSZ` -> unix seconds.
pub fn rfc3339_to_unix(s: &str) -> Result<u64> {
    let bad = || HalError::new(ErrorCode::InvalidArgument, format!("expected YYYY-MM-DDTHH:MM:SSZ (UTC), got {s:?}"));
    let b = s.as_bytes();
    if b.len() != 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' || b[16] != b':' || b[19] != b'Z' {
        return Err(bad());
    }
    let num = |r: std::ops::Range<usize>| -> Result<i64> {
        let part = &s[r];
        if !part.bytes().all(|c| c.is_ascii_digit()) {
            return Err(bad());
        }
        part.parse().map_err(|_| bad())
    };
    let (y, mo, d, h, mi, se) = (num(0..4)?, num(5..7)?, num(8..10)?, num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || se > 59 || y < 1970 {
        return Err(bad());
    }
    let days = days_from_civil(y, mo, d);
    // Reject impossible dates such as 2026-02-31 by round-tripping.
    if civil_from_days(days) != (y, mo, d) {
        return Err(bad());
    }
    Ok((days * 86_400 + h * 3600 + mi * 60 + se) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_measured_ledger_times() {
        // Values taken from Stellar Expert + Galexie object metadata, 2026-10-31.
        assert_eq!(unix_to_rfc3339(1_767_225_596), "2025-12-31T23:59:56Z");
        assert_eq!(unix_to_rfc3339(1_767_225_600), "2026-01-01T00:00:00Z");
        assert_eq!(unix_to_rfc3339(1_443_631_614), "2015-09-30T16:46:54Z");
        assert_eq!(rfc3339_to_unix("2026-01-01T00:00:00Z").unwrap(), 1_767_225_600);
        assert_eq!(rfc3339_to_unix("2024-02-29T12:00:00Z").unwrap(), 1_709_208_000);
    }

    #[test]
    fn rejects_ambiguous_input() {
        for bad in [
            "2026-01-01",
            "2026-01-01T00:00:00",
            "2026-01-01T00:00:00+00:00",
            "2026-02-30T00:00:00Z",
            "2026-13-01T00:00:00Z",
            "2026-01-01 00:00:00Z",
        ] {
            assert!(rfc3339_to_unix(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn round_trips_over_a_range() {
        let mut t = 1_443_631_614u64;
        while t < 1_900_000_000 {
            assert_eq!(rfc3339_to_unix(&unix_to_rfc3339(t)).unwrap(), t);
            t += 7_654_321;
        }
    }
}
