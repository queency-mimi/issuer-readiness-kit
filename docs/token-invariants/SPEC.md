# token-invariants: SPEC (normative)

Status: MVP (2026-11-08), export format 0.1.0, pack content version 0.2.0. All 61 catalogue invariants are checked by the harness. MUST / SHOULD per RFC 2119. Fact tags: [P] primary source read by the scaffold agent on the stated date, [S] secondary, [V] vendor, [I] inference, [E] estimate, [U] unverified (spike ticket named). Evidence is in `SOURCES.md`.

## 0. What this is, and is not

`token-invariants` is a catalogue of **properties that a Stellar token must satisfy**, a **proptest harness** that checks them against a token running in `soroban-sdk` testutils, and an **export format** that carries the catalogue and curated scenarios to other tools (dtc-kit/conformance). Target standards: SEP-41 (token interface and events), SEP-57 (T-REX / RWA tokens), and the OpenZeppelin `stellar-contracts` fungible allowlist and blocklist extensions.

It is a test library, not a harness product: it deliberately does **not** reimplement fuzzing, mutation testing or fork testing (SDF docs teach cargo-fuzz and cargo-mutants; Breakwater, Soroban-Fuzzer, soro-mutants exist: PRIOR-ART). The contribution is the standards-derived invariant packs and their portable export.

Not in scope: the runner for `ScenarioPack` (owned by `dtc-kit/conformance`), formal verification, gas/budget measurement, upgradeability, access-control design review, anything on mainnet (G-VALUE), anything claiming privacy (G-ZK).

## 1. Versions pinned (checked 2026-10-31)

| Item | Version | Evidence |
|---|---|---|
| Rust | 1.97.1 (`rust-toolchain.toml`, targets `wasm32v1-none`) | docs/CONVENTIONS.md; `rustup toolchain list` on this machine |
| Stellar CLI | 25.2.0 (`stellar --version` -> `stellar 25.2.0 (28484880...)`, `stellar-xdr 25.0.0`) | [P] run locally |
| `soroban-sdk` | `"25"` in the workspace manifest, resolved to **25.3.2** in `Cargo.lock` | `stellar contract init` with CLI 25.2.0 writes `soroban-sdk = "25"` in the workspace `Cargo.toml` [P, run 2026-10-31]. crates.io lists 25.3.2 as the newest 25.x (2026-07-21, rust-version 1.91) [P]. Newer lines exist (26.1.1, 27.0.6, 28.0.0, 29.0.1, 30.0.0-rc.1 [P: crates.io]) but are not what the pinned CLI scaffolds |
| SEP-41 | v0.5.2, Draft, file last changed in stellar-protocol commit `4db3e802b2929c865a27bd43f2544c979150137d` (2026-09-15); master at read time `62a67297ea14562ada30702d7e0f9d1cfbbfd2fa` | [P] `gh api` 2026-10-31 |
| SEP-57 | v0.4.0, Draft, file last changed in commit `2b45c64ef4efee873a405fb261113b13bc381758` (2026-09-09) | [P] |
| OpenZeppelin `stellar-contracts` | v0.8.0 (published 2026-10-20), tag commit `ddc327eb92d63709436da3a8455f641c2d5476c5`, licence MIT, uses `soroban-sdk = "28.0.0"` | [P] |
| OZ v0.7.0 | tag commit `9e8df92a065bff9ffa595b3697f4bd3c243a6d02`, uses `soroban-sdk = 25.3.0` (the SDK line of CLI 25.2.0) | [P] |
| OZ crates on crates.io | `stellar-tokens` 0.8.0 (2026-10-20), `stellar-contract-utils`, `stellar-access`, `stellar-macros` 0.8.0 | [P: crates.io API] |

**Consequence of the SDK pin.** `soroban-sdk` 25 compiles contracts for the host interface of protocol 25. Mainnet runs protocol 29 and protocol 30 votes on 2026-11-03 (testnet) and 2026-11-23 (mainnet) [P: docs/CONVENTIONS.md]; older-interface contracts keep running [I, not tested]. Anything depending on newer host features is out of reach until the pin moves; a pin move is a one-line change plus a re-run (INV-003 records the check that the OZ line you test against and the SDK line agree).

## 2. Test subject decision

The scaffold's smoke-test subject is a **minimal SEP-41 token written in this project** (`crates/subject-min`, from the SEP-41 text, no third-party code), not the OZ crate. Reasons:

1. **Version coupling.** OZ v0.8.0 (current) needs `soroban-sdk` 28; the pinned CLI scaffolds 25. OZ v0.7.0 declares `soroban-sdk` 25.3.0 (same line; that it builds with our pin is not yet verified: INV-003) but it is two minor releases behind [P]. Pinning the test project to an old OZ to avoid the mismatch would test a version nobody will deploy.
2. **OZ ships building blocks, not a deployable token.** `stellar-tokens` provides traits (`FungibleToken`, `FungibleBurnable`, `FungibleAllowList`, `RWAToken`) and storage helpers; a contract wrapper still has to be written, and the RWA token additionally needs deployed identity-verifier, compliance and claim-topics contracts. That is a test-fixture project of its own (INV-016, INV-019).
3. **Planted bugs.** Proving that invariants can fail needs a subject we can break deliberately (`bug-*` cargo features, INV-006). That needs source we own.
4. **Speed and stability.** The smoke test must compile and run quickly and not move when an external API moves.

**INV-003 result (2026-11-08) [P, run locally].** crates.io dependency data: `stellar-tokens` 0.7.0 and 0.7.1 declare `soroban-sdk ^25.3.0`; 0.7.2 and 0.7.3 declare `^26.1.0`; 0.8.0 declares `28.0.0`. A workspace crate (`crates/subject-oz`) with `stellar-tokens = "=0.7.1"`, `stellar-macros = "=0.7.1"`, `stellar-contract-utils = "=0.7.1"` resolves against our `soroban-sdk` 25.3.2 and `cargo check` passes on Rust 1.97.1 with no second `soroban-env-host` in `Cargo.lock` (only 4 new packages). One trap: `stellar-governance ^0.7.1` (a transitive dependency of `stellar-tokens` 0.7.1) resolves to 0.7.3, which pulls `soroban-sdk` 26 and a second host stack; pinning `stellar-governance = "=0.7.1"` avoids it. Decision: OZ subjects use 0.7.1 (newest OZ on our SDK line); 0.8.0 is read as source for comparison only. The list logic of 0.7.1 and 0.8.0 is identical apart from 0.8.0's `MintOverrides` pass-through (diffed 2026-11-08); the RWA module differs (below, section 4 notes).

OZ is added as a **second subject** in later tickets: allowlist/blocklist (INV-016, INV-017) and RWA (INV-019) as dev-dependencies, pinned to an OZ release whose `soroban-sdk` line equals ours, after INV-003 (spike) confirms they build together. The licence is not the blocker: OZ is MIT (permissive, G-LICENCE satisfied with attribution) [P: repo licence].

## 3. Model of a conforming token

The harness keeps a reference model (`crates/harness/src/model.rs`) of balances, allowances and supply for four fungible actors (`alice`, `bob`, `carol`, `spender`) plus an `admin`. After each action the model predicts success or failure and the new state; the runner executes the action on the token, then compares (1) the outcome, (2) events, (3) every balance and allowance, (4) event replay and (5) supply. A mismatch is reported as a `Violation { invariant, step, detail }`.

Actions today: `Mint`, `Transfer`, `TransferMuxed`, `Approve`, `TransferFrom`, `Burn`, `BurnFrom`, `Clawback`, `Advance` (SEP-41 runner), plus list-management actions (`listed.rs`) and SEP-57 control and fixture actions (`rwa.rs`) through the `Extension` trait.

**Subject adapter (`Sut`).** SEP-41 calls go through `soroban_sdk::token::TokenClient` (works for any SEP-41 contract). Two non-standard operations are supplied as closures: `mint(env, contract, to, amount) -> bool` and optional `total_supply(env, contract) -> i128` (IV-S41-20 is only checked if it is provided). A subject crate depends on the harness as a dev-dependency and runs `run_actions` inside a proptest, exactly as `crates/subject-min/tests/invariants.rs` does.

**Determinism.** proptest is deterministic per seed; failing seeds persist under `proptest-regressions/` (commit them). Every `Violation` message contains the action, step number and observed vs expected values so a failure can be turned into a curated scenario (INV-014).

## 4. Invariant catalogue

Columns: id, title, basis (`sep-text` explicit in the standard; `sep-implied` follows from it or from host semantics; `oz-observed` seen in OZ code at the recorded commit, standard silent; `project-policy` our choice where the standard is silent), level (`must`/`should`), status (`implemented` = checked by the harness today; `planned` = ticket exists), pack. Full statements and sources are in `crates/spec/src/catalogue.rs` and in every export; a test fails if this table and the code list different ids.

| Id | Title | Basis | Level | Status | Pack |
|---|---|---|---|---|---|
| IV-S41-01 | Transfer conserves balances | sep-implied | must | implemented | sep41-core |
| IV-S41-02 | Self-transfer neither mints nor burns | project-policy | must | implemented | sep41-core |
| IV-S41-03 | Balances never negative | sep-implied | must | implemented | sep41-core |
| IV-S41-04 | Insufficient balance fails atomically | sep-implied | must | implemented | sep41-core |
| IV-S41-05 | Negative amounts rejected | oz-observed | should | implemented | sep41-core |
| IV-S41-06 | Zero-amount operations change nothing | project-policy | must | implemented | sep41-core |
| IV-S41-07 | Approve overwrites | sep-text | must | implemented | sep41-core |
| IV-S41-08 | Allowance is a limit, not a reservation | sep-text | must | implemented | sep41-core |
| IV-S41-09 | transfer_from consumes allowance exactly | sep-text | must | implemented | sep41-core |
| IV-S41-10 | transfer_from checks allowance and balance atomically | sep-text | must | implemented | sep41-core |
| IV-S41-11 | Expired allowance reads as zero | sep-text | must | implemented | sep41-core |
| IV-S41-12 | Approve rejects past expiry unless amount is 0 | sep-text | must | implemented | sep41-core |
| IV-S41-13 | Burn is exact | sep-implied | must | implemented | sep41-core |
| IV-S41-14 | burn_from consumes allowance exactly | sep-text | must | implemented | sep41-core |
| IV-S41-15 | Mint is exact | sep-text | must | implemented | sep41-core |
| IV-S41-16 | Clawback is exact | sep-text | must | implemented | sep41-core |
| IV-S41-17 | Authorisation requirements | sep-text | must | implemented | sep41-core |
| IV-S41-18 | Unknown address has balance 0 | sep-text | must | implemented | sep41-core |
| IV-S41-19 | Metadata is stable | sep-implied | should | implemented | sep41-core |
| IV-S41-20 | Supply equals sum of balances | project-policy | must | implemented | sep41-core |
| IV-S41-21 | Muxed destination credits the base address | sep-text | must | implemented | sep41-core |
| IV-S41-22 | Read-only functions are pure | project-policy | should | implemented | sep41-core |
| IV-EVT-01 | Transfer event shape and amount | sep-text | must | implemented | sep41-core |
| IV-EVT-02 | Approve event shape | sep-text | must | implemented | sep41-core |
| IV-EVT-03 | Mint event shape | sep-text | must | implemented | sep41-core |
| IV-EVT-04 | Burn event shape | sep-text | must | implemented | sep41-core |
| IV-EVT-05 | Clawback emits only clawback | sep-text | must | implemented | sep41-core |
| IV-EVT-06 | Failed calls emit nothing | sep-implied | must | implemented | sep41-core |
| IV-EVT-07 | Events replay to state | sep-implied | must | implemented | sep41-core |
| IV-EVT-08 | Both data formats accepted by the checker | sep-text | must | implemented | sep41-core |
| IV-EVT-09 | transfer_from emits a transfer event | sep-text | must | implemented | sep41-core |
| IV-EVT-10 | Extra topics allowed after the defined ones | sep-text | should | implemented | sep41-core |
| IV-T57-01 | total_supply equals sum of balances | sep-text | must | implemented | sep57-trex |
| IV-T57-02 | Mint: exact, verified recipient only, event | sep-text | must | implemented | sep57-trex |
| IV-T57-03 | Burn: exact and event | sep-text | must | implemented | sep57-trex |
| IV-T57-04 | forced_transfer conserves supply and emits transfer | sep-text | must | implemented | sep57-trex |
| IV-T57-05 | forced_transfer/burn unfreeze the shortfall first | oz-observed | must | implemented | sep57-trex |
| IV-T57-06 | Frozen address cannot send or receive | sep-text | must | implemented | sep57-trex |
| IV-T57-07 | Partial freeze bounds free balance | sep-text | must | implemented | sep57-trex |
| IV-T57-08 | recover_balance moves everything and signals | sep-text | must | implemented | sep57-trex |
| IV-T57-09 | Pause blocks transfers | sep-implied | must | implemented | sep57-trex |
| IV-T57-10 | Compliance rejection reverts atomically | sep-text | must | implemented | sep57-trex |
| IV-T57-11 | Unverified recipient rejected | sep-text | must | implemented | sep57-trex |
| IV-T57-12 | Control functions require operator authority | sep-text | must | implemented | sep57-trex |
| IV-T57-13 | Connection setters emit events | sep-text | should | implemented | sep57-trex |
| IV-T57-14 | SEP-41 invariants hold on non-privileged paths | sep-text | must | implemented | sep57-trex |
| IV-OZA-01 | Transfer needs both ends allowed | oz-observed | must | implemented | oz-allowlist |
| IV-OZA-02 | Approve and burn need an allowed owner | oz-observed | must | implemented | oz-allowlist |
| IV-OZA-03 | List changes do not move value | oz-observed | must | implemented | oz-allowlist |
| IV-OZA-04 | List events are emitted once per state change | oz-observed | must | implemented | oz-allowlist |
| IV-OZA-05 | Default deny | oz-observed | must | implemented | oz-allowlist |
| IV-OZA-06 | List management needs operator authority | oz-observed | must | implemented | oz-allowlist |
| IV-OZA-07 | Mint to a non-allowed address | project-policy | should | implemented | oz-allowlist |
| IV-OZA-08 | Allowlist failure code | oz-observed | should | implemented | oz-allowlist |
| IV-OZB-01 | Transfer fails if either end blocked | oz-observed | must | implemented | oz-blocklist |
| IV-OZB-02 | Approve and burn need an unblocked owner | oz-observed | must | implemented | oz-blocklist |
| IV-OZB-03 | List changes do not move value | oz-observed | must | implemented | oz-blocklist |
| IV-OZB-04 | List events are emitted once per state change | oz-observed | must | implemented | oz-blocklist |
| IV-OZB-05 | Default allow | oz-observed | must | implemented | oz-blocklist |
| IV-OZB-06 | List management needs operator authority | oz-observed | must | implemented | oz-blocklist |
| IV-OZB-07 | Blocklist failure code | oz-observed | should | implemented | oz-blocklist |

Notes on the table:

* **Supply.** SEP-41 has **no `total_supply`**; OZ treats it as an opt-in extension (`FungibleTotalSupply`); SEP-57 adds `total_supply()` as a function [P]. IV-S41-20 therefore runs only when the subject exposes a supply function; for tokens without one, supply is checked through event replay (IV-EVT-07).
* **Events are part of the contract.** SEP-41 allows two data formats (single value/vec and a map with possibly extra keys). The checker accepts both; the minimal subject emits single-value for `transfer`/`mint`/`burn` and vec for `approve`, while OZ v0.8.0 emits `transfer` as single-value but `approve`, `mint` and `burn` through `#[contractevent]` defaults (map data) even though its trait docs say `[amount, live_until_ledger]` [P: `packages/tokens/src/fungible/mod.rs` at v0.8.0]. Both are SEP-legal; a consumer that parses only one format is wrong.
* **Forced operations and freezing.** SEP-57 v0.4.0 is silent on what happens to partially frozen tokens when `forced_transfer` or `burn` needs them; OZ v0.8.0 unfreezes the shortfall first and emits `tokens_unfrozen` before the transfer/burn event [P: rwa/mod.rs docs]. IV-T57-05 records that as `oz-observed`, not as SEP text.
* **Idempotent list changes.** OZ's `allow_user`/`disallow_user`/`block_user`/`unblock_user` emit an event only when the state changes [P: allowlist/storage.rs `allow_user`]. Event-count invariants (IV-OZA-04, IV-OZB-04) must account for this.
* **Stellar Asset Contract (INV-013, 2026-11-03).** The unchanged runner passes against `register_stellar_asset_contract_v2` (soroban-env-host 25.2.2): fixed sequence + 16 proptest cases [P, test run]. Differences handled by the SEP-41 tolerance rules, not by special-casing: the SAC appends the SEP-11 asset string as an extra topic (IV-EVT-10). Not exercised on the SAC: muxed destinations (contract-address holders cannot be muxed in testutils), clawback (needs issuer flags), `total_supply` (none).
* **Self-transfer and zero amounts (INV-009, done 2026-11-08).** The subject, the SAC and OZ 0.7.1 all accept `transfer(a,a,x)` with x <= balance and zero-amount operations, change no balance and emit the event [P, test runs 2026-11-03 and 2026-11-08]. Per the INV-009 decision rule IV-S41-02/06 now state that behaviour as `must`; mutants `bug-self-transfer-stale-read` and `bug-zero-spend-clears-allowance` trip them.
* **Auth (IV-S41-17)** is checked with `env.auths()` immediately after each successful call; mint/clawback (admin functions, non-SEP-41) are not auth-checked.
* **OZ subjects (INV-016..021, 2026-11-08).** `crates/subject-oz` wraps OZ `stellar-tokens` 0.7.1: `OzFungible` (base + burnable + total supply), `OzAllowList`, `OzBlockList`, `OzRwa` (RWAToken + Pausable) with stub identity-verifier and compliance contracts (`stubs.rs`, about 100 lines: SEP-57 section 10 open item answered). The harness reaches them through `Extension` implementations (`listed::ListExt`, `rwa::RwaExt`; INV-007). All 61 invariants are checked by the harness. 55 have a planted bug that trips them (list/SEP-57 bugs live in the wrappers, never in OZ code). Six have none: IV-EVT-06 (the test host returns no events for a failed call, so a contract cannot reach it), IV-EVT-08 and IV-EVT-10 (checker tolerance rules, covered by unit tests of the event matcher; the runner never reports those ids), IV-EVT-07 and IV-S41-18 (runner guards that an earlier state check pre-empts; no bug found that reaches them) and IV-T57-14 (defined as the IV-S41/IV-EVT rules holding on a SEP-57 token; its bug `bug-oz-rwa-transfer-from-keeps-allowance` trips IV-S41-09).
* **OZ 0.7.1 deviations reproduced by the harness [P, test run 2026-11-08].** (1) `RWA::forced_transfer` does not verify the recipient's identity; SEP-57 v0.4.0 says forced transfers move tokens "between two whitelisted wallets" and IV-T57-04 requires it; OZ 0.8.0 calls `verify_identity(to)` first [P: 0.8.0 `rwa/storage.rs`, source read, not run]. The conforming-subject runs set `RwaExt::forced_requires_verified_to = false` for 0.7.1 and the test `oz_0_7_1_rwa_forced_transfer_accepts_unverified_recipient` pins the gap. (2) The 0.7.1 RWA `transfer` passes `to.address()` and emits the plain transfer event, dropping `to_muxed_id` (IV-S41-21 fires); 0.8.0 passes the `MuxedAddress` [P, source read]. Pinned by `oz_0_7_1_rwa_drops_to_muxed_id`; the SEP-57 property runs skip muxed transfers for that reason. Both are recorded for the user; no outreach (G-OUTREACH).
* **SEP-57 burn vs SEP-41 burn.** SEP-57's `burn(user, amount, operator)` replaces SEP-41 `burn(from, amount)` (same name, different arity), so an RWA token has no holder burn; `RwaExt::supports` excludes `Burn`/`BurnFrom`/`Clawback` from IV-T57-14 runs. OZ 0.7.1 also has no `batch_*` functions (added in 0.8.0): the batch part of INV-020 is not tested.
* **Error-code order on SEP-57 transfers (oz-observed).** OZ checks pause (1000), frozen ends (302), free balance (303, which also covers a plain overdraft), identity of both ends (304), then compliance (305). The gate in `rwa.rs` follows that order and asserts the code.
* **OZ mint gating.** OZ's allowlist `mint` delegates to the base mint with no allowlist check; a deployment that must hold only allowed addresses has to gate mint in the contract. IV-OZA-07 is a `project-policy` probe, not a pass/fail on OZ.

## 5. Standards reference (events and functions the invariants rely on)

### 5.1 SEP-41 v0.5.2 [P]

Functions: `allowance(from, spender)`, `approve(from, spender, amount, live_until_ledger)`, `balance(id)`, `transfer(from, to: MuxedAddress, amount)`, `transfer_from(spender, from, to, amount)`, `burn(from, amount)`, `burn_from(spender, from, amount)`, `decimals()`, `name()`, `symbol()`. `mint`, `clawback`, `init_asset` are deliberately not in the interface.

Events (topics; data in single-value/vec form or map form):

| Event | Topics | Data |
|---|---|---|
| approve | `["approve", from, spender]` | `[amount: i128, live_until_ledger: u32]` or `{amount, live_until_ledger}` |
| transfer | `["transfer", from, to]` | `amount: i128` or `{amount, to_muxed_id: Option<u64 \| String \| BytesN<32>>}` |
| burn | `["burn", from]` | `amount` or `{amount}` |
| mint | `["mint", to]` | `amount` or `{amount, to_muxed_id}` |
| clawback | `["clawback", from]` | `amount` or `{amount}` |

Rules stated in the text: a `mint` that emits a mint event must increase total supply; a `clawback` that emits a clawback event must reduce it and emits no `burn` or `transfer`; `approve` overwrites and an allowance is a limit, not a reservation; `transfer_from` and `burn_from` reduce the allowance without changing its expiry and fail if the allowance or balance is short; implementers may emit additional topics (v0.5.2).

### 5.2 SEP-57 v0.4.0 (`RWAToken`, extends SEP-41) [P]

Functions beyond SEP-41: `total_supply`, `forced_transfer(from,to,amount,operator)`, `mint(to,amount,operator)`, `burn(user_address,amount,operator)`, `recover_balance(old,new,operator) -> bool`, `set_address_frozen(user,freeze,operator)`, `freeze_partial_tokens`, `unfreeze_partial_tokens`, `is_frozen`, `get_frozen_tokens`, `version`, `onchain_id`, `set_compliance`, `set_identity_verifier`, `compliance`, `identity_verifier`, `pause(caller)`, `unpause(caller)`.

Events: `transfer` (`from`,`to` topics; `amount`; plus `MuxedTransfer` with `to_muxed_id` since v0.4.0), `mint` (`to`; `amount`), `burn` (`from`; `amount`), `recovery_success` (`old_account`,`new_account` topics), `address_frozen` (`user_address`, `is_frozen` topics), `tokens_frozen` and `tokens_unfrozen` (`user_address` topic; `amount`), `compliance_set`, `identity_verifier_set` (address topic). Compliance hooks `transferred`, `created`, `destroyed` run after balance changes and reject by panicking, which reverts the operation atomically (changelog v0.3.0).

The SEP text has a copy-paste slip: the doc comments of `pause` say "Returns true if the contract is paused" [P: sep-0057.md]. Treat `pause`/`unpause` as state-changing.

### 5.3 OpenZeppelin `stellar-contracts` v0.8.0 [P]

`FungibleToken` (`balance`, `allowance`, `transfer`, `transfer_from`, `approve`, `decimals`, `name`, `symbol`), `FungibleBurnable` (`burn`, `burn_from`), `FungibleTotalSupply` (`total_supply`), `FungibleAllowList` (`allowed`, `allow_user(user, operator)`, `disallow_user`; events `user_allowed`, `user_disallowed`), `FungibleBlockList` (`blocked`, `block_user`, `unblock_user`; events `user_blocked`, `user_unblocked`), `RWAToken` (SEP-57 plus `batch_*` variants). Errors: `InsufficientBalance=100`, `InsufficientAllowance=101`, `InvalidLiveUntilLedger=102`, `LessThanZero=103`, `MathOverflow=104`, `UserNotAllowed=113`, `UserBlocked=114`. Allowlist semantics: `transfer`/`transfer_from` require both `from` and `to` allowed (spender not required); `approve` requires the owner; `burn`/`burn_from` require `from`. Blocklist is the mirror.

## 6. Export format (`schemas/invariant-pack.schema.json`)

JSON Schema 2020-12, `$id` `urn:sik:token-invariants:schema:invariant-pack:0.1.0`. One document per pack (`sep41-core`, `sep57-trex`, `oz-allowlist`, `oz-blocklist`):

* `format` = `sik.invariant-pack`, `formatVersion` = `0.1.0`.
* `pack {id, title, version}`; `specRefs[]` = the standards and the exact commits the invariants were derived from; `actors[]` = alias names a runner binds to funded accounts; `tags[]`.
* `invariants[]` = `{id, title, statement, basis, level, status, source, kind: "property", scenarios[]}`.
* `scenarios[]` = deterministic cases `{id, invariant, title, tags, steps[], assert}`; a step is `{op, args, expect: {ok, events?}}` with `op` in `mint|transfer|approve|transfer_from|burn|burn_from`; `args` values are **strings** (actor aliases or decimal amounts: i128 does not survive JSON numbers); `expect.events[]` is `{topics: [symbol, alias...], data: "<amount>"}`; `assert` has `balances`, `allowances`, `totalSupply`.
* `mapping.scenarioPack = "packages/scenario-pack/schema/scenario-pack.schema.json"`.
* `contentHash` = `sha256:` + hex of the SHA-256 of the compact JSON of the document without `contentHash` (keys sorted; keys are ASCII and values contain no floats, so this equals RFC 8785).

Scenarios shipped at scaffold: seven for `sep41-core` (SC-S41-01..07); they are executed against the minimal subject by `harness::scenario` in the smoke test, which is what makes the export a tested artefact rather than a document.

### 6.1 Relationship to `ScenarioPack` (the kit's shared format)

`token-invariants export-scenarios` writes all 61 invariants as one `ScenarioPack` (format owned by `packages/scenario-pack`): `packId "token-invariants"`, `idPrefix "TI"`, one scenario per invariant with ids `TI-001..TI-061` in catalogue order. The committed copy is `fixtures/token-invariants/packs/token-invariants.pack.json`; a test fails if it is stale. Scenarios carry no profile rows and no trust tag: they state SEP and OpenZeppelin behaviour, not DTC requirements. The dtc-kit runner loads the pack (`pnpm dtc:conformance run --pack <file>`) and reports each scenario as running in the Rust harness, because it cannot execute them itself.

## 7. CLI

```
token-invariants list [--pack <id>] [--format table|md]
token-invariants export --pack <id>          # JSON to stdout
token-invariants validate <file>             # parses, contentHash, known ids
token-invariants schema
token-invariants run --pack sep41-core|sep57-trex --contract <C...> --registry <C...>   # testnet only (INV-022)
```

Exit codes: 0 ok; 1 error, a failed invariant or a run that stopped early. Only `run` signs or sends transactions, on testnet only.

### 7.1 `run`: a deployed token on testnet (INV-022)

Runs one scripted sequence over Soroban RPC against a SEP-57 token whose operator you hold (`TOKEN_INVARIANTS_OPERATOR_SECRET`) and whose identity verifier offers `set_verified(account, bool)` and `set_recovery(old, new)`. Actor keys are generated at run time and kept in memory. `scripts/token-invariants/live-demo.sh` runs it against the shared demo token and writes `fixtures/testnet/token-invariants-run.json`.

Limits:

* One fixed sequence, not property-based; each successful action is a transaction (about 40, a few minutes).
* A failing call is rejected at simulation, so IV-EVT-06 is not observable.
* Other holders cannot be enumerated: supply is checked as a change from the start.
* `sep57-trex` and `sep41-core` only. IV-T57-10 needs a compliance contract that can be made to reject.
* Cleanup unpauses, burns what the run minted, unfreezes and unverifies its accounts. They remain in the event history with zero balance. A killed run leaves that to the operator.
* An event that has the wrong shape is a failure and the run continues; a wrong outcome or state stops it, and everything not proven is reported `not-checked`.

## 8. Harness requirements for new subjects

1. Register the contract in an `Env` with `mock_all_auths()` (the harness does this in `Sut::new`).
2. Provide `mint` (and `total_supply` if exposed).
3. Run `run_actions` inside `proptest!` with `strategies::sequence()`; keep `cases` small (24 in the smoke test) because each case deploys a contract.
4. A subject that is a SEP-57 or list-managed token supplies its extra calls through `listed::ListCalls` / `rwa::RwaCalls` and runs `run_with(&sut, &ext, &steps)` with `listed::ListExt` / `rwa::RwaExt` (the `Extension` trait, INV-007); the SEP-41 checks run unchanged after every step. Identity/compliance fixtures come from the subject crate.
5. Never commit private keys; actors are generated (`Address::generate`) (G-SECRETS).

## 9. Out of scope and non-goals

A fuzzer, a mutation tool, a fork-testing tool, budget/CPU measurement, a UI, a deployed service, mainnet or testnet writes in the scaffold, formal proofs, a new token standard, DTCC requirement claims (G-DTCC), privacy claims (G-ZK).

## 10. Open items

| Item | Ticket |
|---|---|
| ~~Do OZ `stellar-tokens` 0.7.0 and soroban-sdk 25.3.2 build together?~~ Yes for 0.7.1 with `stellar-governance` pinned (section 2) | INV-003 done |
| `ScenarioPack` schema from dtc-kit | INV-015 |
| ~~Behaviour of zero-amount operations and self-transfer on OZ~~ agrees with subject and SAC | INV-009 done |
| Allowance expiry modelling (temporary-storage TTL vs `live_until_ledger`) | INV-010 |
| ~~Whether SEP-57 identity/compliance can be stubbed minimally~~ yes, `crates/subject-oz/src/stubs.rs` | INV-019 done |
| Behaviour of OZ batch functions under the invariants (needs OZ 0.8.0, i.e. soroban-sdk 28) | INV-020 (batch part open) |
| Testnet and fork runs against deployed tokens | INV-022, INV-023 |

## 11. SEP-41 token behaviour census (A3; added 2026-11-03)

Crate `crates/census` (`sik-token-invariants-census`, bin `token-census`). Read-only. It does **not** link `soroban-sdk`; it uses `stellar-xdr = "=28.0.0"` (the XDR line of soroban-env 28/29, which decodes protocol-29 mainnet meta; checked 2026-11-03 [P: `soroban-env-common-29.0.2/Cargo.toml`]). The census applies a subset of the `sep41-core` catalogue to mainnet data; it does not run the proptest packs against deployed tokens (that needs a fork, INV-023).

### 11.1 Commands

```
bash scripts/census.sh              # capture (network, read-only) + analyze
bash scripts/census.sh --offline    # analyze committed fixtures only
token-census enumerate [capture flags]       # population.json only
token-census capture   [--min-holders 100] [--sac-baseline 3] [--no-hubble-seed] [--sample-ledgers 6]
                       [--trailing-window 30] [--max-txs 40] [--tip-holders 3] [--rpc URL] [--limit N]
token-census analyze   [--fixtures fixtures/census] [--out census]
```

`analyze` is a pure function of `fixtures/census/population.json` + `fixtures/census/obs/*.json`: no clock, rows sorted, so its output is byte-identical on re-run (`scripts/check.sh` fails if `census/census.json` is stale).

### 11.2 Population

1. Stellar Expert public API `GET /explorer/public/asset?sort=trustlines&order=desc&limit=200`, paged; a record whose `asset` is a 56-char `C…` strkey is a contract token; included when `trustlines.total >= N`. **N = 100** by default. Paging stops when a whole page is below N/2 (the sort is not strictly monotonic, observed 2026-11-03) or after 100 pages.
2. Hubble seed `stellar/stellar-dbt-public/master/seeds/contract_token_balance_sources.csv` (raw GitHub GET): every row is added as a control (origin `hubble-seed`), whatever its holder count.
3. SAC baseline: the first `--sac-baseline` (3) classic assets on the same pages that carry a `contract` field; their SEP-11 asset string is recorded (`native` or `CODE:ISSUER`).

### 11.3 Observation file (`fixtures/census/obs/<contract>.json`, format `sik.census-observation` 0.1.0)

`{format, formatVersion, token{contract, holdersReported, code, origin[], sacAsset}, provenance{capturedAt, tool, rpcUrl, datalakeUrl, networkPassphrase, rpcOldestLedger, rpcLatestLedger, ledgersRead[], txsTruncated, notes[]}, executable{kind: wasm|stellar-asset|missing|external-ref|error, wasmHash, wasmSize, specXdr (base64 contractspecv0), meta[[k,v]] (contractmetav0), error}, decimals|name|symbol: SimResult, rpcEvents[RawEvent], txs[TxObs], tip[TipObs]}`.

* `SimResult {ok, retvalXdr, error, latestLedger}` from `simulateTransaction` with an unsigned envelope whose source is the all-zero ed25519 key (no account, no signature, never submitted).
* `RawEvent {ledger, txHash, topicsXdr[], dataXdr, inSuccessfulCall}`.
* `TxObs {ledger, closeTime, txHash, events[RawEvent], changes[{keyXdr, preXdr|null, postXdr|null}]}`: successful transactions that emitted an event from the token or changed one of its entries; changes are the token's contract-data entries (instance entry excluded) and, for SAC rows, trustlines of the asset; collapsed per transaction to first pre / last post; no-op pairs dropped.
* `TipObs {holder, balance: SimResult, keyXdr, entryXdr|null, entryLastModified, latestLedger}`.

All chain values stay base64 XDR; the analysis decodes them.

### 11.4 Capture method

1. `getHealth` -> RPC window `[oldest, latest]`.
2. Per token: `getLedgerEntries` for the instance (executable) and, for Wasm, the code entry; custom sections `contractspecv0` / `contractmetav0` parsed by a hand-written Wasm reader. `simulateTransaction` of `decimals`, `name`, `symbol`.
3. `getEvents` (contract filter, limit 50) twice: from `oldest+10` and from `latest-3000`. Duplicates removed.
4. Sample ledgers: up to `--sample-ledgers` (6) ledgers spread evenly over the ledgers of the SEP-41-named events in the sample (else 3 over any events).
5. Data lake (`https://aws-public-blockchain.s3.us-east-2.amazonaws.com/v1.1/stellar/ledgers/pubnet`, 1 ledger per object, 64,000 per partition, zstd XDR `LedgerCloseMetaBatch`): the union of all sample ledgers plus a trailing window of `--trailing-window` (30) ledgers ending at the newest exported ledger. Raw objects cached under `.cache/census/`.
6. Per token, at most `--max-txs` (40) transactions kept (spread across ledgers; the drop count is recorded).
7. Tip: up to `--tip-holders` (3) holders whose balance entry the sample touched: `getLedgerEntries` on that key and `simulateTransaction balance(holder)`.

Pacing: RPC 2 req/s, Stellar Expert 1 per 2 s (pages cached under `.cache/census/`; on persistent failure paging stops and the note is recorded in `population.sources`), raw GitHub 1 per 2 s, data lake 4 req/s; retries with back-off on 429/5xx.

### 11.5 Analysis (per token)

* **Event shapes.** Each event's `name [topic shapes] -> data shape` is counted. SEP-41-named events are classified: `conforming`, `conforming-extra-topics` (allowed since v0.5.2; the SAC's 4th topic), `legacy-admin-topic` (`mint`/`clawback` with an address topic before the holder [I: pre-CAP-67 shape]), `deviation:<reason>` (defined address topics missing or data not `i128`/`{amount}`/approve `[i128,u32]`/`{amount,live_until_ledger}`). `to_muxed_id` value types, `to_muxed_id = 0`, muxed (`M…`) topics and `B…`/`L…` counterparties are counted.
* **Replay drift (IV-EVT-07, INV-024)** — `drift::reconcile`: per transaction and holder, the delta implied by the token's own events vs. the delta of the holder's balance entry. Balance entries are recognised as contract data with key `Vec[Symbol(S), .., Address, ..]` (exactly one address) and value `i128|u128|i64|u64` or a map with an `amount`/`balance` number, or (SAC rows) trustlines of the asset. Layout choice: `Balance` (case-insensitive) if present, else the candidate with the most matches. Out of scope: native-XLM `G…` holders and the SAC issuer. Verdict: `consistent` (>=1 comparison, no mismatch), `drift`, `layout-unknown`, `no-comparable-change`, `no-activity-in-sample`.
* **Interface** — `contractspecv0` vs SEP-41 v0.5.2 signatures (missing functions, type deviations, parameter-name differences, `transfer.to` type) and SEP-57 v0.4.0 (claimed when >= 3 of its distinctive functions are declared; then missing functions and arity deviations). SAC rows: host-implemented, not checked.
* **Metadata** — `decimals()` is `u32`, `name()`/`symbol()` are non-empty `String`s; `decimals > 18` is flagged as project policy (SEP-41 sets no bound).
* **Tip** — `balance(holder)` equals the amount decoded from the holder's entry at the tip.
* **Invariants observed** — `IV-EVT-01/03/04` (shape of observed transfer/mint/burn events; legacy shapes count as fail), `IV-EVT-07` (replay verdict), `IV-S41-03` (no negative stored balance): `pass | fail | not-observed`.
* **Hubble seed suggestion** — for `drift` rows with a known contract-data layout: `contract_id, balance_key_symbol, holder_key_index, amount_value_type` (the seed's parser columns). Dates, metadata and reason are left to a human.

### 11.6 Output (`census/census.json`, format `sik.token-census` 0.1.0; `census/census.md`)

`{format, formatVersion, population{capturedAt, minHolders, sources[], tokens}, capture{capturedFrom, capturedTo, rpcUrls[], datalakeUrl, rpcLedgerRange, ledgersRead, ledgerMin, ledgerMax}, summary{tokens, byReplayVerdict, byEventShapeVerdict, drift[], mapShapedEvents[], legacyOrDeviatingShapes[], transferToIsAddress[], missingSep41Functions[], sep57Claimed[], toMuxedIdSeen[], zeroMuxedIdSeen[], metadataIssues[], tipDifferences[]}, tokens[Row], limits[]}`.

`Row = {contract, code, origin[], holdersReported, executable, wasmHash, sdkVersion, metadata{decimals, name, symbol, issues[]}, interface{functionsDeclared, sep41Missing[], sep41TypeDeviations[], sep41ParamNameDifferences[], transferToType, hasTotalSupply, hasMint, hasClawback, sep57Markers[], sep57Claimed, sep57Missing[], sep57ArityDeviations[]}|null, interfaceNote, events{rpcEventsSampled, ledgerEventsSampled, shapes{}, classes{}, dataFormats{}, toMuxedIdTypes{}, zeroMuxedId, muxedAddressTopics, nonHolderCounterparties{}, customEventNames[]}, reconciliation{candidateLayouts{}, chosenLayouts[], txsInSample, txsWithSep41Events, txsCompared, holderChecks, matches, mismatchCount, mismatches[{ledger, txHash, holder, eventDelta, storageDelta}] (first 20), silentStorageChanges, createdInSample, createdReconstructed, outOfScopeHolderDeltas, undecodableSep41Events}, tip{checked, matches, differences[]}, replayVerdict, eventShapeVerdict, invariantsObserved{}, hubbleSeedSuggestion|null, notes[]}`. Amounts in mismatches are decimal strings.

### 11.7 Limits (also printed in every census)

See `report::LIMITS`: population depends on Stellar Expert; sampled ledgers, not full history; ledgers chosen from the token's own events; inferred storage layout; native XLM out of scope; declared interface only; tip reads can race; not an audit.

### 11.8 Coordination with holders-at-ledger (#9)

The census needs only per-transaction pre/post entries, so it does not depend on #9. Absolute `balance()` at a past ledger L for every holder would need #9's state-at-ledger service; requested under "Cross-project requests" in `TASKS.md` (TIN-C01), not imported (ADR-0002: file interfaces only).
