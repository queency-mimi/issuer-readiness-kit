// SPDX-License-Identifier: Apache-2.0
//! The invariant catalogue. SPEC.md section 4 lists the same ids; a test keeps
//! the two in sync. `status` says whether the harness checks the invariant today.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// Stated in the standard's text.
    SepText,
    /// Follows from the standard's text or from the host's semantics.
    SepImplied,
    /// Observed in OpenZeppelin stellar-contracts at the recorded commit; the standard is silent.
    OzObserved,
    /// A policy this project chose; the standard is silent or ambiguous.
    ProjectPolicy,
}

impl Basis {
    pub fn as_str(self) -> &'static str {
        match self {
            Basis::SepText => "sep-text",
            Basis::SepImplied => "sep-implied",
            Basis::OzObserved => "oz-observed",
            Basis::ProjectPolicy => "project-policy",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Must,
    Should,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Must => "must",
            Level::Should => "should",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Checked by the harness today.
    Implemented,
    /// Specified, not yet checked (a ticket exists).
    Planned,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Implemented => "implemented",
            Status::Planned => "planned",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Invariant {
    pub id: &'static str,
    /// Pack ids that include it (`sep41-core`, `sep57-trex`, `oz-allowlist`, `oz-blocklist`).
    pub pack: &'static str,
    pub title: &'static str,
    pub statement: &'static str,
    pub basis: Basis,
    pub level: Level,
    pub status: Status,
    /// Where the rule comes from (standard + version, or OZ file).
    pub source: &'static str,
}

use Basis::*;
use Level::*;
use Status::*;

macro_rules! iv {
    ($id:literal, $pack:literal, $title:literal, $basis:expr, $level:expr, $status:expr, $source:literal, $stmt:literal) => {
        Invariant { id: $id, pack: $pack, title: $title, statement: $stmt, basis: $basis, level: $level, status: $status, source: $source }
    };
}

pub const CATALOGUE: &[Invariant] = &[
    // ---- SEP-41 core ----
    iv!("IV-S41-01", "sep41-core", "Transfer conserves balances", SepImplied, Must, Implemented, "SEP-41 v0.5.2 transfer", "A successful transfer(from,to,x) with from != to lowers balance(from) by x, raises balance(to) by x and leaves every other balance and the total supply unchanged."),
    iv!("IV-S41-02", "sep41-core", "Self-transfer neither mints nor burns", ProjectPolicy, Must, Implemented, "SEP-41 silent; observed behaviour of the minimal subject, the Stellar Asset Contract and OZ stellar-tokens 0.7.1 (INV-009)", "transfer(a,a,x) with 0 <= x <= balance(a) succeeds, emits the transfer event and leaves balance(a) and the total supply unchanged; with x > balance(a) it fails atomically."),
    iv!("IV-S41-03", "sep41-core", "Balances never negative", SepImplied, Must, Implemented, "SEP-41 v0.5.2 balance", "After every call (successful or not) balance(a) >= 0 for every address a."),
    iv!("IV-S41-04", "sep41-core", "Insufficient balance fails atomically", SepImplied, Must, Implemented, "SEP-41 v0.5.2 transfer_from ('Fails if ... from's balance is less than amount')", "A transfer, transfer_from, burn or burn_from for more than the holder's balance fails and changes no balance, allowance or supply and emits no event."),
    iv!("IV-S41-05", "sep41-core", "Negative amounts rejected", OzObserved, Should, Implemented, "OZ fungible FungibleTokenError::LessThanZero", "transfer, transfer_from, burn, burn_from and approve with amount < 0 fail with no state change."),
    iv!("IV-S41-06", "sep41-core", "Zero-amount operations change nothing", ProjectPolicy, Must, Implemented, "SEP-41 silent; observed behaviour of the minimal subject, the Stellar Asset Contract and OZ stellar-tokens 0.7.1 (INV-009)", "A zero-amount transfer, transfer_from, burn or burn_from succeeds (given the authorisation and, for the list and SEP-57 packs, the participant rules) and leaves all balances, the supply and all allowances unchanged."),
    iv!("IV-S41-07", "sep41-core", "Approve overwrites", SepText, Must, Implemented, "SEP-41 v0.5.1 changelog + approve doc", "After approve(from,spender,A,L) with L >= current ledger, allowance(from,spender) == A irrespective of the previous allowance."),
    iv!("IV-S41-08", "sep41-core", "Allowance is a limit, not a reservation", SepText, Must, Implemented, "SEP-41 v0.5.1 approve NOTE", "approve with amount greater than balance(from) succeeds and does not change balance(from)."),
    iv!("IV-S41-09", "sep41-core", "transfer_from consumes allowance exactly", SepText, Must, Implemented, "SEP-41 v0.5.2 transfer_from", "A successful transfer_from(spender,from,to,x) lowers allowance(from,spender) by exactly x, leaves its expiry unchanged, and moves x as in IV-S41-01."),
    iv!("IV-S41-10", "sep41-core", "transfer_from checks allowance and balance atomically", SepText, Must, Implemented, "SEP-41 v0.5.2 transfer_from", "transfer_from fails when allowance < x or balance(from) < x, with no state change and no event."),
    iv!("IV-S41-11", "sep41-core", "Expired allowance reads as zero", SepText, Must, Implemented, "SEP-41 v0.5.2 approve live_until_ledger", "When the current ledger is greater than live_until_ledger, allowance() returns 0 and transfer_from/burn_from fail."),
    iv!("IV-S41-12", "sep41-core", "Approve rejects past expiry unless amount is 0", SepText, Must, Implemented, "SEP-41 v0.5.2 approve live_until_ledger", "approve(amount > 0, live_until_ledger < current ledger) fails; approve(0, any) succeeds."),
    iv!("IV-S41-13", "sep41-core", "Burn is exact", SepImplied, Must, Implemented, "SEP-41 v0.5.2 burn + burn event", "A successful burn(from,x) lowers balance(from) and the total supply by exactly x."),
    iv!("IV-S41-14", "sep41-core", "burn_from consumes allowance exactly", SepText, Must, Implemented, "SEP-41 v0.5.2 burn_from", "A successful burn_from(spender,from,x) lowers allowance(from,spender), balance(from) and total supply by exactly x."),
    iv!("IV-S41-15", "sep41-core", "Mint is exact", SepText, Must, Implemented, "SEP-41 v0.5.2 Mint Event ('A mint increases total supply and the balance of the to address by the amount minted')", "A successful mint(to,x) raises balance(to) and the total supply by exactly x."),
    iv!("IV-S41-16", "sep41-core", "Clawback is exact", SepText, Must, Implemented, "SEP-41 v0.5.2 Clawback Event", "A clawback of x lowers the holder's balance and the total supply by exactly x."),
    iv!("IV-S41-17", "sep41-core", "Authorisation requirements", SepText, Must, Implemented, "SEP-41 v0.5.2 transfer_from ('Authorized by spender')", "transfer, burn and approve require auth of `from`; transfer_from and burn_from require auth of `spender` and not of `from`."),
    iv!("IV-S41-18", "sep41-core", "Unknown address has balance 0", SepText, Must, Implemented, "SEP-41 v0.5.2 balance ('If the address has no existing balance, returns 0')", "balance(a) == 0 for an address that never held tokens."),
    iv!("IV-S41-19", "sep41-core", "Metadata is stable", SepImplied, Should, Implemented, "SEP-41 v0.5.2 decimals/name/symbol", "decimals(), name() and symbol() return the same values before and after any call sequence."),
    iv!("IV-S41-20", "sep41-core", "Supply equals sum of balances", ProjectPolicy, Must, Implemented, "SEP-41 has no total_supply; OZ total_supply extension", "For tokens exposing total_supply(): total_supply() == sum of balance(a) over all addresses that ever held tokens."),
    iv!("IV-S41-21", "sep41-core", "Muxed destination credits the base address", SepText, Must, Implemented, "SEP-41 v0.5.2 transfer + Transfer Event", "transfer to a MuxedAddress credits the underlying Address; the event carries the muxed id in the map data format."),
    iv!("IV-S41-22", "sep41-core", "Read-only functions are pure", ProjectPolicy, Should, Implemented, "SEP-41 interface", "balance, allowance, decimals, name and symbol change no state and emit no events."),
    // ---- SEP-41 events ----
    iv!("IV-EVT-01", "sep41-core", "Transfer event shape and amount", SepText, Must, Implemented, "SEP-41 v0.5.2 Transfer Event", "A successful transfer emits exactly one event with topics [transfer, from, to] and data amount (single-value) or a map with key amount (and optional to_muxed_id); amount equals the balance delta."),
    iv!("IV-EVT-02", "sep41-core", "Approve event shape", SepText, Must, Implemented, "SEP-41 v0.5.2 Approve Event", "A successful approve emits exactly one event with topics [approve, from, spender] and data [amount, live_until_ledger] (vec) or the equivalent map."),
    iv!("IV-EVT-03", "sep41-core", "Mint event shape", SepText, Must, Implemented, "SEP-41 v0.5.2 Mint Event", "A successful mint emits exactly one event with topics [mint, to] and data amount or a map with key amount."),
    iv!("IV-EVT-04", "sep41-core", "Burn event shape", SepText, Must, Implemented, "SEP-41 v0.5.2 Burn Event", "A successful burn or burn_from emits exactly one event with topics [burn, from] and data amount or a map with key amount."),
    iv!("IV-EVT-05", "sep41-core", "Clawback emits only clawback", SepText, Must, Implemented, "SEP-41 v0.4.1 changelog, Clawback Event", "A clawback emits one clawback event and no burn or transfer event."),
    iv!("IV-EVT-06", "sep41-core", "Failed calls emit nothing", SepImplied, Must, Implemented, "soroban-sdk testutils Events::all docs", "A call that fails leaves no events."),
    iv!("IV-EVT-07", "sep41-core", "Events replay to state", SepImplied, Must, Implemented, "CAP-67 intent; discovery note P015", "Folding transfer, mint, burn and clawback events from genesis yields balance(a) for every address after every call."),
    iv!("IV-EVT-08", "sep41-core", "Both data formats accepted by the checker", SepText, Must, Implemented, "SEP-41 v0.5.0 changelog", "The event checker accepts single-value and map data formats and ignores unknown map keys."),
    iv!("IV-EVT-09", "sep41-core", "transfer_from emits a transfer event", SepText, Must, Implemented, "SEP-41 v0.5.2 transfer_from", "transfer_from emits topics [transfer, from, to] (the spender is not a topic) with data amount."),
    iv!("IV-EVT-10", "sep41-core", "Extra topics allowed after the defined ones", SepText, Should, Implemented, "SEP-41 v0.5.2 Events preamble", "The checker accepts additional topics after the defined topics and rejects different leading topics."),
    // ---- SEP-57 (T-REX) ----
    iv!("IV-T57-01", "sep57-trex", "total_supply equals sum of balances", SepText, Must, Implemented, "SEP-57 v0.4.0 RWAToken::total_supply; checked against OZ stellar-tokens 0.7.1", "total_supply() equals the sum of balances over all addresses that ever held tokens."),
    iv!("IV-T57-02", "sep57-trex", "Mint: exact, verified recipient only, event", SepText, Must, Implemented, "SEP-57 v0.4.0 mint; checked against OZ stellar-tokens 0.7.1", "mint(to,x,operator) raises balance(to) and supply by x only if `to` passes identity verification, and emits [mint,to] with data amount."),
    iv!("IV-T57-03", "sep57-trex", "Burn: exact and event", SepText, Must, Implemented, "SEP-57 v0.4.0 burn; checked against OZ stellar-tokens 0.7.1", "burn(user,x,operator) lowers balance(user) and supply by x and emits [burn,user] with data amount."),
    iv!("IV-T57-04", "sep57-trex", "forced_transfer conserves supply and emits transfer", SepText, Must, Implemented, "SEP-57 v0.4.0 forced_transfer; checked against OZ stellar-tokens 0.7.1", "forced_transfer(from,to,x,operator) moves exactly x, leaves total supply unchanged, emits [transfer,from,to] with data amount, succeeds when `from` is frozen or unverified, requires `to` verified (OZ 0.7.1 does not verify `to`: recorded deviation, test oz_0_7_1_rwa_forced_transfer_accepts_unverified_recipient)."),
    iv!("IV-T57-05", "sep57-trex", "forced_transfer/burn unfreeze the shortfall first", OzObserved, Must, Implemented, "OZ stellar-contracts v0.8.0 packages/tokens/src/rwa/mod.rs forced_transfer docs; checked against OZ stellar-tokens 0.7.1", "When x exceeds the free balance, the needed part of the partially frozen tokens is unfrozen before the move and tokens_unfrozen [user] with data amount is emitted before the transfer or burn event."),
    iv!("IV-T57-06", "sep57-trex", "Frozen address cannot send or receive", SepText, Must, Implemented, "SEP-57 v0.4.0 set_address_frozen; checked against OZ stellar-tokens 0.7.1", "While is_frozen(a), transfer and transfer_from from or to `a` fail atomically; set_address_frozen emits [address_frozen, a, is_frozen] with empty data."),
    iv!("IV-T57-07", "sep57-trex", "Partial freeze bounds free balance", SepText, Must, Implemented, "SEP-57 v0.4.0 freeze_partial_tokens; checked against OZ stellar-tokens 0.7.1", "get_frozen_tokens(a) <= balance(a); a transfer larger than balance(a) - frozen fails; freeze/unfreeze emit tokens_frozen / tokens_unfrozen [a] with data amount."),
    iv!("IV-T57-08", "sep57-trex", "recover_balance moves everything and signals", SepText, Must, Implemented, "SEP-57 v0.4.0 recover_balance; checked against OZ stellar-tokens 0.7.1", "recover_balance(old,new,operator) returns true, moves the whole balance, leaves supply unchanged, emits [transfer,old,new] then [recovery_success,old,new]."),
    iv!("IV-T57-09", "sep57-trex", "Pause blocks transfers", SepImplied, Must, Implemented, "SEP-57 v0.4.0 pause/unpause; checked against OZ stellar-tokens 0.7.1", "While paused, transfer and transfer_from fail atomically; after unpause they work again."),
    iv!("IV-T57-10", "sep57-trex", "Compliance rejection reverts atomically", SepText, Must, Implemented, "SEP-57 changelog v0.3.0 ('panicking to reject, which reverts the whole operation atomically'); checked against OZ stellar-tokens 0.7.1", "If the compliance hook panics, no balance, supply or event from the operation persists."),
    iv!("IV-T57-11", "sep57-trex", "Unverified recipient rejected", SepText, Must, Implemented, "SEP-57 v0.4.0 Compliance + IdentityVerifier; checked against OZ stellar-tokens 0.7.1", "transfer to an address failing identity verification fails atomically."),
    iv!("IV-T57-12", "sep57-trex", "Control functions require operator authority", SepText, Must, Implemented, "SEP-57 v0.4.0 operator parameter docs; checked against OZ stellar-tokens 0.7.1", "mint, burn, forced_transfer, recover_balance, freeze functions, set_compliance and set_identity_verifier fail without the operator's authorisation and change no state."),
    iv!("IV-T57-13", "sep57-trex", "Connection setters emit events", SepText, Should, Implemented, "SEP-57 v0.4.0 Compliance Set / Identity Verifier Set events; checked against OZ stellar-tokens 0.7.1", "set_compliance emits [compliance_set, address]; set_identity_verifier emits [identity_verifier_set, address]."),
    iv!("IV-T57-14", "sep57-trex", "SEP-41 invariants hold on non-privileged paths", SepText, Must, Implemented, "SEP-57 v0.4.0 'extends the fungible token (SEP-41)'; checked against OZ stellar-tokens 0.7.1", "Every IV-S41 and IV-EVT invariant holds for transfer, transfer_from, approve, burn paths of a SEP-57 token for verified, unfrozen participants."),
    // ---- OZ allowlist ----
    iv!("IV-OZA-01", "oz-allowlist", "Transfer needs both ends allowed", OzObserved, Must, Implemented, "OZ v0.8.0 fungible/extensions/allowlist/storage.rs transfer; checked against OZ stellar-tokens 0.7.1", "transfer and transfer_from succeed only if from and to are both allowed; the spender need not be; otherwise they fail atomically."),
    iv!("IV-OZA-02", "oz-allowlist", "Approve and burn need an allowed owner", OzObserved, Must, Implemented, "OZ v0.8.0 allowlist/storage.rs approve, burn, burn_from; checked against OZ stellar-tokens 0.7.1", "approve requires the owner allowed; burn and burn_from require `from` allowed."),
    iv!("IV-OZA-03", "oz-allowlist", "List changes do not move value", OzObserved, Must, Implemented, "OZ v0.8.0 allowlist/storage.rs allow_user, disallow_user; checked against OZ stellar-tokens 0.7.1", "allow_user and disallow_user change no balance, allowance or supply and take effect on the next call."),
    iv!("IV-OZA-04", "oz-allowlist", "List events are emitted once per state change", OzObserved, Must, Implemented, "OZ v0.8.0 allowlist/mod.rs + storage.rs; checked against OZ stellar-tokens 0.7.1", "allow_user emits [user_allowed,user] and disallow_user [user_disallowed,user] with empty data only when the state actually changes; repeating the call emits nothing."),
    iv!("IV-OZA-05", "oz-allowlist", "Default deny", OzObserved, Must, Implemented, "OZ v0.8.0 allowlist/storage.rs allowed; checked against OZ stellar-tokens 0.7.1", "allowed(a) is false for an address never allowed."),
    iv!("IV-OZA-06", "oz-allowlist", "List management needs operator authority", OzObserved, Must, Implemented, "OZ v0.8.0 allowlist/mod.rs operator parameter docs; checked against OZ stellar-tokens 0.7.1", "allow_user and disallow_user fail without the operator's authorisation."),
    iv!("IV-OZA-07", "oz-allowlist", "Mint to a non-allowed address", ProjectPolicy, Should, Implemented, "OZ v0.8.0 allowlist/storage.rs mint delegates to Base::mint without a check [U: contract-level gate]; checked against OZ stellar-tokens 0.7.1", "Record whether mint to a non-allowed address succeeds; a deployment claiming allowlist-only holders must reject it."),
    iv!("IV-OZA-08", "oz-allowlist", "Allowlist failure code", OzObserved, Should, Implemented, "OZ v0.8.0 FungibleTokenError::UserNotAllowed = 113; checked against OZ stellar-tokens 0.7.1", "A transfer blocked by the allowlist fails with error code 113."),
    // ---- OZ blocklist ----
    iv!("IV-OZB-01", "oz-blocklist", "Transfer fails if either end blocked", OzObserved, Must, Implemented, "OZ v0.8.0 blocklist/storage.rs transfer; checked against OZ stellar-tokens 0.7.1", "transfer and transfer_from fail atomically if from or to is blocked."),
    iv!("IV-OZB-02", "oz-blocklist", "Approve and burn need an unblocked owner", OzObserved, Must, Implemented, "OZ v0.8.0 blocklist/storage.rs approve, burn, burn_from; checked against OZ stellar-tokens 0.7.1", "approve requires the owner unblocked; burn and burn_from require `from` unblocked."),
    iv!("IV-OZB-03", "oz-blocklist", "List changes do not move value", OzObserved, Must, Implemented, "OZ v0.8.0 blocklist/storage.rs; checked against OZ stellar-tokens 0.7.1", "block_user and unblock_user change no balance, allowance or supply."),
    iv!("IV-OZB-04", "oz-blocklist", "List events are emitted once per state change", OzObserved, Must, Implemented, "OZ v0.8.0 blocklist/mod.rs; checked against OZ stellar-tokens 0.7.1", "block_user emits [user_blocked,user] and unblock_user [user_unblocked,user] with empty data only on an actual change."),
    iv!("IV-OZB-05", "oz-blocklist", "Default allow", OzObserved, Must, Implemented, "OZ v0.8.0 blocklist/storage.rs blocked; checked against OZ stellar-tokens 0.7.1", "blocked(a) is false for an address never blocked."),
    iv!("IV-OZB-06", "oz-blocklist", "List management needs operator authority", OzObserved, Must, Implemented, "OZ v0.8.0 blocklist/mod.rs; checked against OZ stellar-tokens 0.7.1", "block_user and unblock_user fail without the operator's authorisation."),
    iv!("IV-OZB-07", "oz-blocklist", "Blocklist failure code", OzObserved, Should, Implemented, "OZ v0.8.0 FungibleTokenError::UserBlocked = 114; checked against OZ stellar-tokens 0.7.1", "A transfer blocked by the blocklist fails with error code 114."),
];

pub const PACKS: &[(&str, &str)] = &[
    ("sep41-core", "SEP-41 token interface and events"),
    ("sep57-trex", "SEP-57 (T-REX) control functions and events"),
    ("oz-allowlist", "OpenZeppelin fungible allowlist extension"),
    ("oz-blocklist", "OpenZeppelin fungible blocklist extension"),
];

pub fn find(id: &str) -> Option<&'static Invariant> {
    CATALOGUE.iter().find(|i| i.id == id)
}

pub fn in_pack(pack: &str) -> impl Iterator<Item = &'static Invariant> + '_ {
    CATALOGUE.iter().filter(move |i| i.pack == pack)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn ids_are_unique_well_formed_and_in_known_packs() {
        let mut seen = BTreeSet::new();
        for i in CATALOGUE {
            assert!(seen.insert(i.id), "duplicate {}", i.id);
            let ok = i.id.starts_with("IV-") && i.id.len() >= 9 && i.id[i.id.len() - 2..].bytes().all(|b| b.is_ascii_digit());
            assert!(ok, "malformed id {}", i.id);
            assert!(PACKS.iter().any(|(p, _)| *p == i.pack), "unknown pack for {}", i.id);
            assert!(!i.statement.is_empty() && !i.source.is_empty());
        }
    }

    #[test]
    fn spec_md_lists_exactly_the_catalogue() {
        // The specification is one section of the tool's document; other sections also have `| IV-` rows.
        let doc = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/token-invariants/README.md")).unwrap();
        let spec: Vec<&str> =
            doc.lines().skip_while(|l| *l != "## Specification (normative)").skip(1).take_while(|l| !l.starts_with("## ")).collect();
        assert!(!spec.is_empty(), "no \"## Specification (normative)\" section in docs/token-invariants/README.md");
        let in_spec: BTreeSet<String> =
            spec.iter().filter(|l| l.starts_with("| IV-")).filter_map(|l| l.split('|').nth(1)).map(|s| s.trim().to_string()).collect();
        let in_code: BTreeSet<String> = CATALOGUE.iter().map(|i| i.id.to_string()).collect();
        assert_eq!(in_spec, in_code, "specification catalogue table and code differ");
    }
}
