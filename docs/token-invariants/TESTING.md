# token-invariants: TESTING

## Principles

1. **Everything runs in `soroban-sdk` testutils.** No network, no keys, no deployment in default tests. Actors are `Address::generate` (G-SECRETS).
2. **An invariant is only `implemented` if it can fail.** Each implemented invariant is either caught by a planted-bug feature (table below) or, for checker properties (IV-EVT-08, IV-EVT-10), by negative unit tests of the decoder.
3. **The export is tested by executing it.** `harness::scenario` runs every shipped scenario against the subject; a scenario that does not pass on the conforming subject is a bug in the export.
4. **SPEC, code and export cannot drift.** `spec_md_lists_exactly_the_catalogue` compares the SPEC table with the code; `pack` tests check hash and determinism.
5. **Small proptest budgets.** Each case deploys a contract; the smoke test uses 24 cases of up to 23 actions. Override with `PROPTEST_CASES`.

## Layers and current status (2026-10-31)

| Layer | Where | What |
|---|---|---|
| Unit | `crates/spec/src/*` | ids unique and well formed; SPEC table equals catalogue; export determinism, hash, tamper detection; scenarios reference known ids and contain no floats |
| Unit | `crates/harness/src/*` | model arithmetic; XDR i128 decoding including negatives and values above 2^64 |
| Property | `crates/subject-min/tests/invariants.rs` | `sep41_core_invariants_hold`: random action sequences against the minimal subject |
| Scenario | same file | `exported_scenarios_execute_against_the_subject` (SC-S41-01..07) and a fixed mixed sequence |
| Mutant | same file, behind features | `cargo test -p sik-token-invariants-subject-min --features bug-transfer-burns-one` and `--features bug-approve-adds` each expect a detected violation; the default run skips them |
| CLI | (INV-002) | export validates against the schema |
| OZ subjects | `crates/subject-oz/tests/oz.rs` (2026-11-08) | OZ 0.7.1 fungible (sep41-core), allowlist, blocklist, RWA (sep57-trex + IV-T57-14 SEP-41 paths): 6 properties (`PROPTEST_CASES`, default 24 each) + 12 fixed sequences, including the two tests that pin OZ 0.7.1 RWA deviations |
| OZ mutants | `crates/subject-oz/tests/mutants.rs` | 29 `bug-oz-*` features in the wrappers (never in OZ code), one per list/SEP-57 invariant plus IV-S41-09 on the SEP-57 token |
| Testnet | `scripts/token-invariants/live-demo.sh` (INV-022) | recorded in `fixtures/testnet/token-invariants-run.json`; fork runs (INV-023) not yet |

## Commands

```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                                     # smoke: conforming subject
cargo test -p sik-token-invariants-subject-min --features bug-transfer-burns-one
cargo test -p sik-token-invariants-subject-min --features bug-approve-adds
cargo run -q -p sik-token-invariants-cli -- export --pack sep41-core | head
bash scripts/check.sh                                      # fmt + clippy + test
```

First build compiles `soroban-env-host` and takes many minutes (measured: 12.5 min `cargo check`, then several more for the test profile, on a 4-core machine). Do not abort it.

## Mutation-style checks before marking a ticket DONE

Break the code on purpose and confirm a test fails: make the model's `predict` accept a transfer above balance; drop the `Burn` event; make `decode_last` ignore map data; reorder the spec table so an id is missing; change an amount in a scenario. Record the result in the ticket note.

## Fixtures and standards captures

`scripts/capture-standards.sh` copies the SEP texts and the OZ source files the catalogue cites into `target/standards-capture/` (git-ignored) with a provenance file; it is read-only (`gh api`). We do not commit third-party text or OZ source (G-LICENCE; the stellar-protocol repo has no root licence file [U]). Scenario files under `crates/spec/scenarios/` are our own.

## Adding an invariant

1. Add the row to `catalogue.rs` as `Planned`, with `basis` and a `source` that names the file/line or SEP section and version.
2. Add the SPEC row (`token-invariants list --format md`).
3. Implement the check in the harness (model effect, event expectation, state comparison).
4. Add a planted bug that violates it and assert the named invariant fires.
5. Flip to `Implemented`. Never flip without steps 3 and 4.

## Planted-bug matrix (INV-006, 2026-11-03)

`bash scripts/mutants.sh` builds the subject once per feature and runs `tests/mutants.rs`; the test asserts the named invariant.

| Feature | Defect | Invariant that must fire |
|---|---|---|
| `bug-transfer-burns-one` | transfer destroys one unit | IV-S41-01 |
| `bug-approve-adds` | approve adds to the old allowance | IV-EVT-02 or IV-S41-07 |
| `bug-transfer-from-keeps-allowance` | allowance not consumed | IV-S41-09 |
| `bug-burn-from-keeps-allowance` | burn_from does not spend allowance | IV-S41-14 |
| `bug-burn-keeps-supply` | burn leaves supply | IV-S41-20 |
| `bug-mint-no-event` | mint emits nothing | IV-EVT-03 |
| `bug-transfer-event-wrong-amount` | event amount + 1 | IV-EVT-01 |
| `bug-allows-overdraft` | no balance check | IV-S41-04 |
| `bug-negative-amount-accepted` | negative amounts pass | IV-S41-05 |
| `bug-transfer-no-auth` | transfer without `from.require_auth()` | IV-S41-17 |
| `bug-transfer-from-auths-owner` | transfer_from asks `from` instead of spender | IV-S41-17 |
| `bug-approve-reserves` | approve moves balance | IV-S41-08 |
| `bug-metadata-mutates` | mint rewrites symbol | IV-S41-19 |
| `bug-balance-emits` | balance() emits an event | IV-S41-22 |
| `bug-clawback-emits-burn` | clawback also emits burn | IV-EVT-05 |
| `bug-allowance-ignores-expiry` | expiry not enforced (entry lives longer) | IV-S41-11 |
| `bug-muxed-drops-id` | muxed transfer event loses `to_muxed_id` | IV-S41-21 |
| `bug-self-transfer-stale-read` | self transfer reads both balances first and mints `amount` | IV-S41-02 |
| `bug-zero-spend-clears-allowance` | zero-amount transfer_from or burn_from wipes the allowance | IV-S41-06 |
| `bug-approve-past-expiry` | approve accepts an expiry in the past | IV-S41-12 |
| `bug-mint-inexact` | mint credits one unit more than the amount | IV-S41-15 |
| `bug-burn-inexact` | burn takes one unit more than the amount | IV-S41-13 |
| `bug-clawback-inexact` | clawback takes one unit more than the amount | IV-S41-16 |
| `bug-transfer-from-overdraft` | transfer_from skips the balance check | IV-S41-10 |
| `bug-transfer-from-no-event` | transfer_from emits nothing | IV-EVT-09 |
| `bug-burn-event-wrong-amount` | burn event amount + 1 | IV-EVT-04 |
| `bug-balance-negative-unknown` | balance() of an address with no entry returns -1 | IV-S41-03 |

No planted bug (2026-11-08 audit fix), so the catalogue marks these "checked, no planted bug" with the reason:

| Invariant | Why there is no planted bug |
|---|---|
| IV-EVT-06 | Not plantable in a contract: the host returns no events for a failed call (`Events::all` docs, SOURCES.md) |
| IV-EVT-08, IV-EVT-10 | Event-matcher tolerance rules; covered by unit tests in `crates/harness/src/events.rs`; the runner never reports these ids |
| IV-EVT-07 | Runner guard evaluated after the state-versus-model check, which fires first; no bug found that reaches it |
| IV-S41-18 | Same: the balance checks on the four test actors fire before the never-seen-address check |
| IV-T57-14 | Defined as the IV-S41/IV-EVT rules holding on a SEP-57 token; its bug (`bug-oz-rwa-transfer-from-keeps-allowance`) is recorded under IV-S41-09 |

So 56 bugs target 55 of 61 invariants.

## OZ planted-bug matrix (INV-016..021, 2026-11-08)

`bash scripts/mutants.sh oz` runs only these; `bash scripts/mutants.sh` runs all 56 (27 minimal-subject + 29 OZ-wrapper). `MUTANTS_JSON=fixtures/runs/mutants.json` records the run (with the harness's violation message per bug) for the demo app.

| Feature | Invariant that must fire |
|---|---|
| `bug-oz-allow-skips-to` | IV-OZA-01 |
| `bug-oz-allow-approve-ungated` | IV-OZA-02 |
| `bug-oz-allow-list-mints` | IV-OZA-03 |
| `bug-oz-allow-repeat-event` | IV-OZA-04 |
| `bug-oz-allow-default-allowed` | IV-OZA-05 |
| `bug-oz-allow-no-operator` | IV-OZA-06 |
| `bug-oz-allow-mint-gated` | IV-OZA-07 |
| `bug-oz-allow-wrong-code` | IV-OZA-08 |
| `bug-oz-block-ignores-to` | IV-OZB-01 |
| `bug-oz-block-burn-ungated` | IV-OZB-02 |
| `bug-oz-block-list-burns` | IV-OZB-03 |
| `bug-oz-block-unblock-silent` | IV-OZB-04 |
| `bug-oz-block-default-blocked` | IV-OZB-05 |
| `bug-oz-block-no-operator` | IV-OZB-06 |
| `bug-oz-block-wrong-code` | IV-OZB-07 |
| `bug-oz-rwa-supply-off` | IV-T57-01 |
| `bug-oz-rwa-mint-unverified` | IV-T57-02 |
| `bug-oz-rwa-burn-silent` | IV-T57-03 |
| `bug-oz-rwa-forced-mints` | IV-T57-04 |
| `bug-oz-rwa-forced-keeps-frozen` | IV-T57-05 |
| `bug-oz-rwa-frozen-can-receive` | IV-T57-06 |
| `bug-oz-rwa-freeze-unbounded` | IV-T57-07 |
| `bug-oz-rwa-recover-silent` | IV-T57-08 |
| `bug-oz-rwa-pause-ignored` | IV-T57-09 |
| `bug-oz-rwa-ignores-compliance` | IV-T57-10 |
| `bug-oz-rwa-skips-identity` | IV-T57-11 |
| `bug-oz-rwa-no-operator` | IV-T57-12 |
| `bug-oz-rwa-setter-silent` | IV-T57-13 |
| `bug-oz-rwa-transfer-from-keeps-allowance` | IV-S41-09 (on the SEP-57 token: IV-T57-14) |

Minimal subject additions (INV-009): `bug-self-transfer-stale-read` -> IV-S41-02, `bug-zero-spend-clears-allowance` -> IV-S41-06.

A first full run on 2026-11-08 reported 44 of 48: four RWA wrapper bugs were not planted because a scripted edit to `crates/subject-oz/src/rwa.rs` had not applied (the overrides of `transfer_from` and `total_supply` were missing and the `transfer` cfg list was incomplete). Fixed in the wrapper; the harness was unchanged; the recorded run in `fixtures/runs/mutants.json` is the rerun.

Property-test cost (INV-028, partial): with `PROPTEST_CASES=256`, the OZ tests (6 properties) took 7 m 44 s wall on the shared 4-core machine (2026-11-08, before the last wrapper edit; not repeated since).

## SAC run (INV-013)

`crates/harness/tests/sac.rs`: the unchanged runner against `register_stellar_asset_contract_v2` (contract-address holders; no muxed, clawback or supply). The fixed sequence includes a self-transfer and a zero-amount transfer (INV-009 evidence).

## Census (TIN-002/003)

| Layer | Where | What |
|---|---|---|
| Unit | `crates/census/src/*` | event decoding incl. SAC 4th topic, memo map, legacy admin topic, deviations; drift (consistent, silent mint, event without storage change, removed entry, non-`Balance` layout, SAC host layouts); interface (SEP-41/57); Wasm custom sections; data-lake object naming; strkey muxed folding; UTC formatting; envelope XDR |
| Offline fixture | `crates/census/tests/fixtures.rs` | loads `fixtures/census/` (captured by `scripts/census.sh`, provenance in `fixtures/census/census.provenance.json` and per file), re-runs the analysis and compares with the committed `census/census.json` byte for byte; checks every observation file decodes and every token has provenance |
| Network | `bash scripts/census.sh` | not run in tests (read-only mainnet capture) |

New fixtures: rerun `bash scripts/census.sh`, then `cargo test -p sik-token-invariants-census`. Fixtures are public chain data and public API responses only; no keys.
