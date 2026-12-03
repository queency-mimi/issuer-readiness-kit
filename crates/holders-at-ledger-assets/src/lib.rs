// SPDX-License-Identifier: Apache-2.0
//! Per-asset-class holder resolvers (SPEC section 5).
//!
//! A resolver is seeded from baseline rows, fed ledger-entry changes in apply
//! order, then yields holders. Which resolvers an asset needs is the
//! "holder-completeness" rule and is implemented and tested here.

mod look_through;
pub use look_through::{look_through, Shareholder, METHOD as LOOK_THROUGH_METHOD};

use hal_core::asset::AssetId;
use hal_core::error::Result;
use hal_core::snapshot::Holder;
use hal_sources::{BaselineRow, EntryChange};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResolverClass {
    /// Native XLM balances on accounts.
    NativeAccount,
    /// Classic trustlines for a credit asset.
    Trustline,
    /// Claimable balances denominated in the asset.
    ClaimableBalance,
    /// Asset reserves held by liquidity pools (pool as holder).
    LiquidityPoolReserve,
    /// Balances of `C` addresses on the Stellar Asset Contract of a classic asset / XLM.
    SacContract,
    /// Balances of a SEP-41 / SEP-57 contract token (events or contract storage).
    Sep41Contract,
}

pub trait HolderResolver {
    fn class(&self) -> ResolverClass;
    /// Load one baseline row (rows of other classes are ignored).
    fn seed(&mut self, row: &BaselineRow) -> Result<()>;
    /// Apply one ledger-entry change. Changes arrive in apply order.
    fn apply(&mut self, change: &EntryChange) -> Result<()>;
    /// Holders as of the last applied change, zero balances dropped.
    fn finish(self: Box<Self>) -> Result<Vec<Holder>>;
}

use hal_core::amount::Amount;
use hal_core::error::{ErrorCode, HalError};
use hal_core::snapshot::{Claimant, HolderType};
use hal_sources::{BaselineClass, ChangeKind, Entry};
use std::collections::BTreeMap;
use stellar_xdr::{Limits, ReadXdr, ScVal};

/// Holder state keyed by address; `BTreeMap` so output order never depends on hashing.
type Book = BTreeMap<String, Holder>;

fn finish_book(book: Book) -> Vec<Holder> {
    book.into_values().filter(|h| h.balance != Amount::ZERO).collect()
}

fn account_holder(address: &str, balance: Amount, flags: Option<u32>) -> Holder {
    Holder {
        address: address.to_string(),
        holder_type: HolderType::Account,
        balance,
        trustline_flags: flags,
        claimants: None,
        pool_total_shares: None,
    }
}

/// HAL-013: classic trustlines of one credit asset (`CODE:ISSUER`).
#[derive(Debug)]
pub struct TrustlineResolver {
    pub asset: String,
    book: Book,
}

impl TrustlineResolver {
    pub fn new(asset: &str) -> Self {
        Self { asset: asset.to_string(), book: Book::new() }
    }
}

impl HolderResolver for TrustlineResolver {
    fn class(&self) -> ResolverClass {
        ResolverClass::Trustline
    }
    fn seed(&mut self, row: &BaselineRow) -> Result<()> {
        if row.class == BaselineClass::Trustline && row.asset == self.asset {
            self.book.insert(row.address.clone(), account_holder(&row.address, row.balance, Some(row.flags.unwrap_or(0))));
        }
        Ok(())
    }
    fn apply(&mut self, c: &EntryChange) -> Result<()> {
        if let Entry::Trustline { account_id, asset, balance, flags } = &c.entry {
            if *asset != self.asset {
                return Ok(());
            }
            match c.kind {
                ChangeKind::Created | ChangeKind::Updated => {
                    self.book.insert(account_id.clone(), account_holder(account_id, *balance, Some(*flags)));
                }
                ChangeKind::Removed => {
                    self.book.remove(account_id);
                }
                ChangeKind::State => {}
            }
        }
        Ok(())
    }
    fn finish(self: Box<Self>) -> Result<Vec<Holder>> {
        Ok(finish_book(self.book))
    }
}

/// HAL-013: native XLM on accounts (entry balance, reserves included).
#[derive(Debug, Default)]
pub struct NativeAccountResolver {
    book: Book,
}

impl HolderResolver for NativeAccountResolver {
    fn class(&self) -> ResolverClass {
        ResolverClass::NativeAccount
    }
    fn seed(&mut self, row: &BaselineRow) -> Result<()> {
        if row.class == BaselineClass::NativeAccount {
            self.book.insert(row.address.clone(), account_holder(&row.address, row.balance, None));
        }
        Ok(())
    }
    fn apply(&mut self, c: &EntryChange) -> Result<()> {
        if let Entry::Account { account_id, balance } = &c.entry {
            match c.kind {
                ChangeKind::Created | ChangeKind::Updated => {
                    self.book.insert(account_id.clone(), account_holder(account_id, *balance, None));
                }
                ChangeKind::Removed => {
                    self.book.remove(account_id);
                }
                ChangeKind::State => {}
            }
        }
        Ok(())
    }
    fn finish(self: Box<Self>) -> Result<Vec<Holder>> {
        Ok(finish_book(self.book))
    }
}

/// HAL-014: claimable balances denominated in the asset (claimants kept, predicates not evaluated).
#[derive(Debug)]
pub struct ClaimableBalanceResolver {
    pub asset: String,
    book: Book,
}

impl ClaimableBalanceResolver {
    pub fn new(asset: &str) -> Self {
        Self { asset: asset.to_string(), book: Book::new() }
    }
}

impl HolderResolver for ClaimableBalanceResolver {
    fn class(&self) -> ResolverClass {
        ResolverClass::ClaimableBalance
    }
    fn seed(&mut self, row: &BaselineRow) -> Result<()> {
        if row.class == BaselineClass::ClaimableBalance && row.asset == self.asset {
            self.book.insert(
                row.address.clone(),
                Holder {
                    address: row.address.clone(),
                    holder_type: HolderType::ClaimableBalance,
                    balance: row.balance,
                    trustline_flags: None,
                    claimants: Some(vec![]),
                    pool_total_shares: None,
                },
            );
        }
        Ok(())
    }
    fn apply(&mut self, c: &EntryChange) -> Result<()> {
        if let Entry::ClaimableBalance { balance_id, asset, amount, claimants } = &c.entry {
            match c.kind {
                ChangeKind::Created | ChangeKind::Updated if *asset == self.asset => {
                    let claimants = claimants.iter().map(|(d, p)| Claimant { destination: d.clone(), predicate_xdr: p.clone() }).collect();
                    self.book.insert(
                        balance_id.clone(),
                        Holder {
                            address: balance_id.clone(),
                            holder_type: HolderType::ClaimableBalance,
                            balance: *amount,
                            trustline_flags: None,
                            claimants: Some(claimants),
                            pool_total_shares: None,
                        },
                    );
                }
                ChangeKind::Removed => {
                    self.book.remove(balance_id);
                }
                _ => {}
            }
        }
        Ok(())
    }
    fn finish(self: Box<Self>) -> Result<Vec<Holder>> {
        Ok(finish_book(self.book))
    }
}

/// HAL-015: the asset's reserve in each constant-product pool (the pool is the holder).
#[derive(Debug)]
pub struct LiquidityPoolReserveResolver {
    pub asset: String,
    book: Book,
}

impl LiquidityPoolReserveResolver {
    pub fn new(asset: &str) -> Self {
        Self { asset: asset.to_string(), book: Book::new() }
    }
}

impl HolderResolver for LiquidityPoolReserveResolver {
    fn class(&self) -> ResolverClass {
        ResolverClass::LiquidityPoolReserve
    }
    fn seed(&mut self, row: &BaselineRow) -> Result<()> {
        if row.class == BaselineClass::PoolReserve && row.asset == self.asset {
            self.book.insert(
                row.address.clone(),
                Holder {
                    address: row.address.clone(),
                    holder_type: HolderType::LiquidityPool,
                    balance: row.balance,
                    trustline_flags: None,
                    claimants: None,
                    pool_total_shares: Some(Amount::ZERO),
                },
            );
        }
        Ok(())
    }
    fn apply(&mut self, c: &EntryChange) -> Result<()> {
        if let Entry::LiquidityPool { pool_id, asset_a, asset_b, reserve_a, reserve_b, total_shares } = &c.entry {
            match c.kind {
                ChangeKind::Created | ChangeKind::Updated => {
                    let reserve = if *asset_a == self.asset {
                        *reserve_a
                    } else if *asset_b == self.asset {
                        *reserve_b
                    } else {
                        return Ok(());
                    };
                    self.book.insert(
                        pool_id.clone(),
                        Holder {
                            address: pool_id.clone(),
                            holder_type: HolderType::LiquidityPool,
                            balance: reserve,
                            trustline_flags: None,
                            claimants: None,
                            pool_total_shares: Some(*total_shares),
                        },
                    );
                }
                ChangeKind::Removed => {
                    self.book.remove(pool_id);
                }
                ChangeKind::State => {}
            }
        }
        Ok(())
    }
    fn finish(self: Box<Self>) -> Result<Vec<Holder>> {
        Ok(finish_book(self.book))
    }
}

/// Decode a SAC balance entry: key `Vec[Symbol("Balance"), Address]`, value
/// `Map{amount: i128, authorized: bool, clawback: bool}`. Returns `(holder, amount)`;
/// `None` for non-balance keys.
pub fn sac_balance(key_b64: &str, val_b64: &str) -> Result<Option<(String, Option<Amount>)>> {
    let bad = |m: String| HalError::new(ErrorCode::XdrDecode, m);
    let key = ScVal::from_xdr_base64(key_b64, Limits::none()).map_err(|e| bad(format!("SAC key: {e}")))?;
    let ScVal::Vec(Some(v)) = key else { return Ok(None) };
    let (Some(ScVal::Symbol(s)), Some(ScVal::Address(addr)), 2) = (v.first(), v.get(1), v.len()) else { return Ok(None) };
    if s.0.as_slice() != b"Balance" {
        return Ok(None);
    }
    if val_b64.is_empty() {
        return Ok(Some((addr.to_string(), None)));
    }
    let val = ScVal::from_xdr_base64(val_b64, Limits::none()).map_err(|e| bad(format!("SAC value: {e}")))?;
    let ScVal::Map(Some(m)) = val else { return Err(bad("SAC balance value is not a map".into())) };
    for e in m.iter() {
        if let (ScVal::Symbol(k), ScVal::I128(parts)) = (&e.key, &e.val) {
            if k.0.as_slice() == b"amount" {
                let v = ((parts.hi as i128) << 64) | parts.lo as i128;
                let a = u128::try_from(v).map_err(|_| HalError::new(ErrorCode::NegativeBalance, format!("SAC balance {v}")))?;
                return Ok(Some((addr.to_string(), Some(Amount(a)))));
            }
        }
    }
    Err(bad("SAC balance map has no amount".into()))
}

/// HAL-016: `C...` holders' balances on the asset's Stellar Asset Contract.
/// (`G` holders' SAC balances are their trustlines, counted by `TrustlineResolver`.)
#[derive(Debug)]
pub struct SacContractResolver {
    pub sac_id: String,
    book: Book,
}

impl SacContractResolver {
    pub fn new(sac_id: &str) -> Self {
        Self { sac_id: sac_id.to_string(), book: Book::new() }
    }
}

impl HolderResolver for SacContractResolver {
    fn class(&self) -> ResolverClass {
        ResolverClass::SacContract
    }
    fn seed(&mut self, row: &BaselineRow) -> Result<()> {
        if row.class == BaselineClass::ContractBalance && row.address.starts_with('C') {
            self.book.insert(
                row.address.clone(),
                Holder {
                    address: row.address.clone(),
                    holder_type: HolderType::Contract,
                    balance: row.balance,
                    trustline_flags: None,
                    claimants: None,
                    pool_total_shares: None,
                },
            );
        }
        Ok(())
    }
    fn apply(&mut self, c: &EntryChange) -> Result<()> {
        if let Entry::ContractData { contract_id, key_xdr, val_xdr, .. } = &c.entry {
            if *contract_id != self.sac_id || c.kind == ChangeKind::State {
                return Ok(());
            }
            let val = if c.kind == ChangeKind::Removed { "" } else { val_xdr.as_str() };
            if let Some((holder, amount)) = sac_balance(key_xdr, val)? {
                if !holder.starts_with('C') {
                    return Ok(());
                }
                match amount {
                    Some(a) => {
                        self.book.insert(
                            holder.clone(),
                            Holder {
                                address: holder,
                                holder_type: HolderType::Contract,
                                balance: a,
                                trustline_flags: None,
                                claimants: None,
                                pool_total_shares: None,
                            },
                        );
                    }
                    None => {
                        self.book.remove(&holder);
                    }
                }
            }
        }
        Ok(())
    }
    fn finish(self: Box<Self>) -> Result<Vec<Holder>> {
        Ok(finish_book(self.book))
    }
}

/// Balance entry of an OpenZeppelin `stellar-tokens` contract: key `Vec[Symbol("Balance"), Address]`, value
/// `i128`. Returns the holder and its balance (`None` for a removed entry); other keys give `None`.
pub fn token_balance(key_b64: &str, val_b64: &str) -> Result<Option<(String, Option<Amount>)>> {
    let bad = |m: String| HalError::new(ErrorCode::XdrDecode, m);
    let key = ScVal::from_xdr_base64(key_b64, Limits::none()).map_err(|e| bad(format!("token key: {e}")))?;
    let ScVal::Vec(Some(v)) = key else { return Ok(None) };
    let (Some(ScVal::Symbol(s)), Some(ScVal::Address(addr)), 2) = (v.first(), v.get(1), v.len()) else { return Ok(None) };
    if s.0.as_slice() != b"Balance" {
        return Ok(None);
    }
    if val_b64.is_empty() {
        return Ok(Some((addr.to_string(), None)));
    }
    let val = ScVal::from_xdr_base64(val_b64, Limits::none()).map_err(|e| bad(format!("token balance: {e}")))?;
    let ScVal::I128(parts) = val else { return Err(bad("token balance is not an i128".into())) };
    let n = (i128::from(parts.hi) << 64) | i128::from(parts.lo);
    let a = u128::try_from(n).map_err(|_| HalError::new(ErrorCode::NegativeBalance, format!("token balance {n}")))?;
    Ok(Some((addr.to_string(), Some(Amount(a)))))
}

/// HAL-017, first profile: balances held in the storage of an OpenZeppelin `stellar-tokens` contract
/// (v0.7 layout). `G` and `C` addresses are both holders.
#[derive(Debug)]
pub struct Sep41ContractResolver {
    pub contract_id: String,
    book: Book,
}

impl Sep41ContractResolver {
    pub fn new(contract_id: &str) -> Self {
        Self { contract_id: contract_id.to_string(), book: Book::new() }
    }
}

impl HolderResolver for Sep41ContractResolver {
    fn class(&self) -> ResolverClass {
        ResolverClass::Sep41Contract
    }
    fn seed(&mut self, _row: &BaselineRow) -> Result<()> {
        // There is no baseline format for custom tokens; the snapshot needs the token's whole history.
        Ok(())
    }
    fn apply(&mut self, c: &EntryChange) -> Result<()> {
        let Entry::ContractData { contract_id, key_xdr, val_xdr, .. } = &c.entry else { return Ok(()) };
        if *contract_id != self.contract_id || c.kind == ChangeKind::State {
            return Ok(());
        }
        let val = if c.kind == ChangeKind::Removed { "" } else { val_xdr.as_str() };
        if let Some((address, amount)) = token_balance(key_xdr, val)? {
            match amount {
                Some(balance) => {
                    let holder_type = if address.starts_with('C') { HolderType::Contract } else { HolderType::Account };
                    let holder = Holder {
                        address: address.clone(),
                        holder_type,
                        balance,
                        trustline_flags: None,
                        claimants: None,
                        pool_total_shares: None,
                    };
                    self.book.insert(address, holder);
                }
                None => {
                    self.book.remove(&address);
                }
            }
        }
        Ok(())
    }
    fn finish(self: Box<Self>) -> Result<Vec<Holder>> {
        Ok(finish_book(self.book))
    }
}

/// The resolver classes an asset requires for a holder-complete snapshot.
/// Omitting any of them must be recorded as an excluded class in `coverage`
/// and forces `reconciliation.status != exact` (SPEC 3.6).
pub fn required_classes(asset: &AssetId) -> Vec<ResolverClass> {
    match asset {
        AssetId::Native => vec![
            ResolverClass::NativeAccount,
            ResolverClass::ClaimableBalance,
            ResolverClass::LiquidityPoolReserve,
            ResolverClass::SacContract,
        ],
        AssetId::Classic { .. } => {
            vec![ResolverClass::Trustline, ResolverClass::ClaimableBalance, ResolverClass::LiquidityPoolReserve, ResolverClass::SacContract]
        }
        // A bare `C` address may be a SAC or a custom token; HAL-018 decides
        // by inspecting the contract instance executable. Until then the
        // custom-token class is the requirement.
        AssetId::Contract { .. } => vec![ResolverClass::Sep41Contract],
    }
}

/// Instantiate the resolvers for `asset`. `sac_id` is the SAC contract id of a
/// native/classic asset (`hal_sources::decode::sac_contract_id`).
pub fn resolvers_for(asset: &AssetId, sac_id: Option<&str>) -> Vec<Box<dyn HolderResolver>> {
    let canonical = asset.canonical();
    required_classes(asset)
        .into_iter()
        .map(|c| -> Box<dyn HolderResolver> {
            match c {
                ResolverClass::NativeAccount => Box::new(NativeAccountResolver::default()),
                ResolverClass::Trustline => Box::new(TrustlineResolver::new(&canonical)),
                ResolverClass::ClaimableBalance => Box::new(ClaimableBalanceResolver::new(&canonical)),
                ResolverClass::LiquidityPoolReserve => Box::new(LiquidityPoolReserveResolver::new(&canonical)),
                ResolverClass::SacContract => Box::new(SacContractResolver::new(sac_id.unwrap_or(""))),
                ResolverClass::Sep41Contract => Box::new(Sep41ContractResolver::new(&canonical)),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const G0: &str = "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF";
    const C0: &str = "CAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAABSC4";

    #[test]
    fn classic_asset_requires_all_four_holder_classes() {
        let a = AssetId::parse(&format!("USDC:{G0}")).unwrap();
        let c = required_classes(&a);
        assert_eq!(
            c,
            vec![
                ResolverClass::Trustline,
                ResolverClass::ClaimableBalance,
                ResolverClass::LiquidityPoolReserve,
                ResolverClass::SacContract
            ]
        );
        assert_eq!(resolvers_for(&a, None).len(), 4);
    }

    fn tl(acct: &str, bal: u128, kind: ChangeKind) -> EntryChange {
        EntryChange {
            ledger_sequence: 1,
            ordinal: 0,
            kind,
            entry: Entry::Trustline { account_id: acct.into(), asset: format!("USDC:{G0}"), balance: Amount(bal), flags: 1 },
        }
    }

    #[test]
    fn trustline_fold_matches_a_reference_model() {
        // Deterministic pseudo-random change sequences (xorshift) vs a BTreeMap model.
        let accts =
            [G0, "GAAACAQDAQCQMBYIBEFAWDANBYHRAEISCMKBKFQXDAMRUGY4DUPB7JZX", "GD7777777777777777777777777777777777777777777777777773DB"];
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15;
        for _round in 0..200 {
            let mut r = Box::new(TrustlineResolver::new(&format!("USDC:{G0}")));
            let mut model: BTreeMap<String, u128> = BTreeMap::new();
            for _ in 0..30 {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                let a = accts[(x % 3) as usize];
                let bal = (x >> 8) % 5;
                if (x >> 4).is_multiple_of(4) {
                    r.apply(&tl(a, 0, ChangeKind::Removed)).unwrap();
                    model.remove(a);
                } else if (x >> 4) % 4 == 1 {
                    r.apply(&tl(a, 999, ChangeKind::State)).unwrap(); // pre-images never change state
                } else {
                    r.apply(&tl(a, bal as u128, ChangeKind::Updated)).unwrap();
                    model.insert(a.to_string(), bal as u128);
                }
            }
            let got: Vec<(String, u128)> = r.finish().unwrap().into_iter().map(|h| (h.address, h.balance.0)).collect();
            let want: Vec<(String, u128)> = model.into_iter().filter(|(_, b)| *b > 0).collect();
            assert_eq!(got, want);
        }
    }

    #[test]
    fn other_assets_and_zero_balances_are_ignored() {
        let mut r = Box::new(TrustlineResolver::new(&format!("USDC:{G0}")));
        let mut other = tl(G1X, 5, ChangeKind::Updated);
        if let Entry::Trustline { asset, .. } = &mut other.entry {
            *asset = format!("EURC:{G0}");
        }
        r.apply(&other).unwrap();
        r.apply(&tl(G0, 0, ChangeKind::Created)).unwrap(); // authorised but empty: not a holder
        assert!(r.finish().unwrap().is_empty());
    }

    const G1X: &str = "GAAACAQDAQCQMBYIBEFAWDANBYHRAEISCMKBKFQXDAMRUGY4DUPB7JZX";

    #[test]
    fn sac_balance_entries_decode() {
        use stellar_xdr::{Int128Parts, ScMap, ScMapEntry, ScSymbol, ScVec, WriteXdr};
        let addr: stellar_xdr::ScAddress = C0.parse().unwrap();
        let key =
            ScVal::Vec(Some(ScVec(vec![ScVal::Symbol(ScSymbol("Balance".try_into().unwrap())), ScVal::Address(addr)].try_into().unwrap())));
        let sym = |s: &str| ScVal::Symbol(ScSymbol(s.try_into().unwrap()));
        let val = ScVal::Map(Some(ScMap(
            vec![
                ScMapEntry { key: sym("amount"), val: ScVal::I128(Int128Parts { hi: 0, lo: 1234 }) },
                ScMapEntry { key: sym("authorized"), val: ScVal::Bool(true) },
                ScMapEntry { key: sym("clawback"), val: ScVal::Bool(false) },
            ]
            .try_into()
            .unwrap(),
        )));
        let kb = key.to_xdr_base64(Limits::none()).unwrap();
        let vb = val.to_xdr_base64(Limits::none()).unwrap();
        assert_eq!(sac_balance(&kb, &vb).unwrap(), Some((C0.to_string(), Some(Amount(1234)))));
        assert_eq!(sac_balance(&kb, "").unwrap(), Some((C0.to_string(), None)));
        let other = sym("Admin").to_xdr_base64(Limits::none()).unwrap();
        assert_eq!(sac_balance(&other, &vb).unwrap(), None);
        let mut r = Box::new(SacContractResolver::new(C0));
        let mk = |kind, v: &str| EntryChange {
            ledger_sequence: 1,
            ordinal: 0,
            kind,
            entry: Entry::ContractData { contract_id: C0.into(), key_xdr: kb.clone(), val_xdr: v.into(), persistent: true },
        };
        r.apply(&mk(ChangeKind::Created, &vb)).unwrap();
        assert_eq!(r.finish().unwrap()[0].balance, Amount(1234));
        let mut r = Box::new(SacContractResolver::new(C0));
        r.apply(&mk(ChangeKind::Created, &vb)).unwrap();
        r.apply(&mk(ChangeKind::Removed, "")).unwrap();
        assert!(r.finish().unwrap().is_empty());
    }

    #[test]
    fn contract_token_balances_cover_accounts_and_contracts() {
        use stellar_xdr::{Int128Parts, ScSymbol, ScVec, WriteXdr};
        let key = |a: &str| {
            let addr: stellar_xdr::ScAddress = a.parse().unwrap();
            let sym = ScVal::Symbol(ScSymbol("Balance".try_into().unwrap()));
            ScVal::Vec(Some(ScVec(vec![sym, ScVal::Address(addr)].try_into().unwrap()))).to_xdr_base64(Limits::none()).unwrap()
        };
        let val = |n: u64| ScVal::I128(Int128Parts { hi: 0, lo: n }).to_xdr_base64(Limits::none()).unwrap();
        let change = |kind, a: &str, v: String| EntryChange {
            ledger_sequence: 1,
            ordinal: 0,
            kind,
            entry: Entry::ContractData { contract_id: C0.into(), key_xdr: key(a), val_xdr: v, persistent: true },
        };
        let mut r = Box::new(Sep41ContractResolver::new(C0));
        r.apply(&change(ChangeKind::Created, G0, val(5))).unwrap();
        r.apply(&change(ChangeKind::Created, C0, val(7))).unwrap();
        r.apply(&change(ChangeKind::Updated, G0, val(0))).unwrap();
        let got = r.finish().unwrap();
        assert_eq!(got.len(), 1, "a zero balance is not a holder");
        assert_eq!((got[0].address.as_str(), got[0].holder_type, got[0].balance), (C0, HolderType::Contract, Amount(7)));
        // A SAC-shaped (map) value under the same key is not silently read as a token balance.
        assert!(token_balance(&key(G0), &ScVal::Bool(true).to_xdr_base64(Limits::none()).unwrap()).is_err());
    }

    #[test]
    fn contract_token_needs_contract_resolver() {
        let a = AssetId::parse(C0).unwrap();
        assert_eq!(required_classes(&a), vec![ResolverClass::Sep41Contract]);
    }
}
