// SPDX-License-Identifier: Apache-2.0
//! Liquidity-pool look-through (SPEC section 5.4): a pure, deterministic
//! apportionment of a pool's reserve of one asset to its share holders.
//!
//! Rule `pro-rata-floor-largest-remainder/1`: each holder gets
//! `floor(reserve * shares / total_shares)`. The leftover units
//! (`reserve - sum(floor)`) are given one each to the holders with the largest
//! remainder `(reserve * shares) mod total_shares`; ties go to the holder with
//! the byte-wise smaller address. The result always sums to `reserve`.

use hal_core::amount::Amount;
use hal_core::error::{ErrorCode, HalError, Result};

pub const METHOD: &str = "pro-rata-floor-largest-remainder/1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shareholder {
    pub address: String,
    pub shares: Amount,
}

/// Returns `(address, amount)` sorted by address; zero amounts are kept so the
/// caller can decide whether to drop them.
pub fn look_through(reserve: Amount, total_shares: Amount, holders: &[Shareholder]) -> Result<Vec<(String, Amount)>> {
    let bad = |m: &str| HalError::new(ErrorCode::InvalidAmount, m.to_string());
    let sum_shares = holders.iter().try_fold(Amount::ZERO, |a, h| a.checked_add(h.shares))?;
    if sum_shares != total_shares {
        return Err(bad("sum of share balances does not equal pool total shares"));
    }
    if total_shares == Amount::ZERO {
        return if reserve == Amount::ZERO { Ok(vec![]) } else { Err(bad("pool has reserve but no shares")) };
    }
    let mut rows: Vec<(String, u128, u128)> = Vec::with_capacity(holders.len()); // (addr, floor, remainder)
    for h in holders {
        let prod = reserve.0.checked_mul(h.shares.0).ok_or_else(|| bad("reserve * shares overflows u128"))?;
        rows.push((h.address.clone(), prod / total_shares.0, prod % total_shares.0));
    }
    let floors: u128 = rows.iter().map(|r| r.1).sum();
    let mut leftover = reserve.0 - floors;
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by(|&i, &j| rows[j].2.cmp(&rows[i].2).then_with(|| rows[i].0.cmp(&rows[j].0)));
    for &i in order.iter() {
        if leftover == 0 {
            break;
        }
        rows[i].1 += 1;
        leftover -= 1;
    }
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(rows.into_iter().map(|(a, f, _)| (a, Amount(f))).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(a: &str, s: u128) -> Shareholder {
        Shareholder { address: a.to_string(), shares: Amount(s) }
    }

    #[test]
    fn always_sums_to_reserve_and_is_deterministic() {
        let hs = vec![sh("GB", 1), sh("GA", 1), sh("GC", 1)];
        let r = look_through(Amount(10), Amount(3), &hs).unwrap();
        // 10/3 = 3 rem 1 each; one leftover unit goes to the smallest address.
        assert_eq!(r, vec![("GA".into(), Amount(4)), ("GB".into(), Amount(3)), ("GC".into(), Amount(3))]);
        assert_eq!(r.iter().map(|x| x.1 .0).sum::<u128>(), 10);
        let mut rev = hs.clone();
        rev.reverse();
        assert_eq!(look_through(Amount(10), Amount(3), &rev).unwrap(), r);
    }

    #[test]
    fn largest_remainder_wins() {
        // reserve 10, shares 6/3/1 of 10 -> exact, no leftover.
        let r = look_through(Amount(10), Amount(10), &[sh("A", 6), sh("B", 3), sh("C", 1)]).unwrap();
        assert_eq!(r.iter().map(|x| x.1 .0).collect::<Vec<_>>(), vec![6, 3, 1]);
        // reserve 5, shares 2/1/1 of 4: floors 2,1,1 = 4, leftover 1; remainders 2,1,1 -> A.
        let r = look_through(Amount(5), Amount(4), &[sh("A", 2), sh("B", 1), sh("C", 1)]).unwrap();
        assert_eq!(r.iter().map(|x| x.1 .0).collect::<Vec<_>>(), vec![3, 1, 1]);
    }

    #[test]
    fn rejects_inconsistent_pools() {
        assert!(look_through(Amount(10), Amount(5), &[sh("A", 1)]).is_err());
        assert!(look_through(Amount(1), Amount(0), &[]).is_err());
        assert_eq!(look_through(Amount(0), Amount(0), &[]).unwrap(), vec![]);
    }
}
