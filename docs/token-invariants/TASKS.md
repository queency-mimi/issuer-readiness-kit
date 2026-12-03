# token-invariants: TASKS

Statuses: `TODO`, `IN-PROGRESS(date)`, `DONE(date, note)`, `BLOCKED(reason or gate)`. Pick the lowest-numbered `TODO` whose dependencies are `DONE` (docs/AGENT_GUIDE.md). Sizes `[E]`: S = half a day, M = 1 day, L = 2 days. "Check" = `bash scripts/check.sh` (fmt, clippy `-D warnings`, test). Catalogue ids (`IV-...`) are defined in `SPEC.md` section 4 and `crates/spec/src/catalogue.rs`; flipping an invariant to `Status::Implemented` in code requires a passing test and the SPEC table row updated in the same change (`spec_md_lists_exactly_the_catalogue` enforces ids, `token-invariants list --format md` regenerates rows).

**2026-11-08 audit fixes:** 8 more planted bugs (56 total, 55 of 61 invariants targeted; the 6 without a bug are explained in TESTING.md and the web catalogue, not hidden); doc claims "one bug per rule" removed; web: favicon, census page blank scroll area, Subjects table scroll; census crate moved to ruzstd 0.9.1 (RUSTSEC-2026-0344); all 56 `bug-*` builds pass clippy `-D warnings` (now in check.sh). Still open: crypto-bigint advisory (transitive, INV-R18), 256-case OZ run not repeated after the last wrapper edit.

**2026-11-08 session (MVP):** INV-003, 007, 009, 016-021 done; all 61 invariants implemented; 48 planted bugs (since 56); web demo app (INV-033) and MVP docs added. Remaining TODO: INV-002, 014, 023, 025-031, 032, TIN-004, 006-010; INV-015/022/TIN-005 blocked.

**2026-11-03 session:** INV-001, 005, 006, 008, 010, 011, 012, 013, 024 done; A3 census added as TIN-001..010. Remaining TODO: INV-002, 003, 007, 009 (partial), 014, 016-021, 023, 025-031, TIN-004, 006-010.

**First five (start immediately, no dependencies):** INV-001, INV-002, INV-003, INV-005, INV-028 (INV-004 was verified at scaffold). After them the architecture is proven end to end: catalogue -> harness -> subject -> export -> schema-validated JSON.

---

### INV-001 Check script hardening
Deps: none. Size S. Touches: `scripts/check.sh`, README.
Acceptance: `scripts/check.sh` (exists) also runs `cargo build -p sik-token-invariants-subject-min --target wasm32v1-none --release` and the planted-bug test matrix command from INV-006 once it exists; fails on first error; documents expected wall time on a cold cache (first build compiles `soroban-env-host`; measured 12.5 min for `cargo check`, longer for tests on this machine, 4 cores) so agents do not abort it.
Status: DONE(2026-11-03, check.sh now runs fmt, clippy, tests, wasm release build, census staleness diff and the mutant matrix (SKIP_MUTANTS=1 to skip); cold-cache times documented in the script). Test: `bash scripts/check.sh`.

### INV-002 Export schema conformance suite
Deps: none. Size M. Touches: `schemas/invariant-pack.schema.json`, `crates/cli/tests/`, `fixtures/schema/`.
Acceptance: Rust test validates every `token-invariants export --pack X` output against the schema using a 2020-12 validator (dev-dependency `jsonschema`, default features off); >= 8 invalid documents (numeric amount, unknown op, bad `contentHash` shape, extra member, missing `specRefs`, uppercase actor, `@published` tag) are rejected; `python3 -I scripts/validate-pack.py <file>` (stdlib + optional `jsonschema`) agrees on all files; `validate` CLI command also checks the schema (not only hash and ids).
Status: TODO. Test: `cargo test -p sik-token-invariants-cli && python3 -I scripts/validate-pack.py fixtures/schema/valid/*.json`.

### INV-003 SPIKE: OZ `stellar-tokens` 0.7.0 with soroban-sdk 25.3.2
Deps: none. Size S. Touches: SPEC section 2, SOURCES, `docs/THIRD_PARTY.md` request.
Question: does a scratch crate with `stellar-tokens = "=0.7.0"` and `soroban-sdk = "25"` (with `testutils`) compile on Rust 1.97.1, and is OZ v0.8.0 (sdk 28) unusable with the SDK 25 pin? Method: scratch crate under `/tmp` (not in repo), `cargo check` for 0.7.0, 0.7.3 (sdk 26.1.0) and 0.8.0; record resolver errors verbatim. Decision rule: if 0.7.0 builds, INV-016..019 use it as a dev-dependency subject; if not, raise the SDK pin to the lowest line OZ 0.8.0 supports (28) in one ticket and re-run the smoke test, recording the Stellar CLI template mismatch in RISKS.
Status: DONE(2026-11-08, stellar-tokens 0.7.0/0.7.1 declare soroban-sdk ^25.3.0, 0.7.2/0.7.3 ^26.1.0, 0.8.0 28.0.0 [crates.io]; =0.7.1 builds with our 25.3.2 once stellar-governance is pinned =0.7.1 (^0.7.1 pulls 0.7.3 and sdk 26); no second host stack; results in SPEC 2). Test: result table with versions and `cargo` output excerpts appended to SPEC section 2.

### INV-004 Contract builds for wasm and passes `stellar` CLI inspection
Deps: none. Size S. Touches: `crates/subject-min`, `scripts/wasm-build.sh`.
Acceptance: `cargo build -p sik-token-invariants-subject-min --target wasm32v1-none --release` succeeds; `stellar contract info interface --wasm <file>` (CLI 25.2.0; `contract inspect` is deprecated) lists the SEP-41 functions plus `mint`, `total_supply`, `__constructor`; wasm size recorded in README; no network access, no deployment.
Status: DONE(2026-10-31, scaffold verification: build succeeded in 3m33s on a loaded 4-core machine, 22,003 bytes, env meta protocol 25, `rssdkver 25.3.2`; interface lists allowance, approve, balance, transfer, transfer_from, burn, burn_from, decimals, name, symbol, mint, total_supply, __constructor). Test: `bash scripts/wasm-build.sh`.

### INV-005 Complete the SEP-41 core invariants that need no new subject features
Deps: none. Size M. Touches: `crates/harness`, `crates/spec/src/catalogue.rs`, SPEC table.
Acceptance: implement and test IV-S41-05 (negative amounts rejected), IV-S41-08 (allowance not a reservation), IV-S41-19 (metadata stable) and IV-S41-22 (read-only functions pure: state and events unchanged after `balance`/`allowance`/`decimals`/`name`/`symbol`); catalogue statuses flipped; each has a negative test in the matrix of INV-006 or a hand-built failing fake.
Status: DONE(2026-11-03, IV-S41-05/08/19/22 implemented: negative amounts in the strategy, approve-balance mismatch attributed to IV-S41-08, metadata re-read and read-call event check after every step; each has a mutant in INV-006). Test: `cargo test -p sik-token-invariants-subject-min -p sik-token-invariants-harness`.

### INV-006 Planted-bug (mutant) matrix
Deps: INV-005. Size M. Touches: `crates/subject-min` features, `crates/subject-min/tests/`, `scripts/mutants.sh`.
Acceptance: >= 8 `bug-*` features (examples: transfer burns one unit, approve adds, transfer_from does not reduce allowance, burn does not reduce supply, mint emits no event, transfer event reports wrong amount, balance underflow allowed, failed call leaves an event); `scripts/mutants.sh` runs the suite once per feature and asserts the **named** invariant fires (table in the script); a mutant that is not caught is a failed check. Document in TESTING which invariant catches which mutant.
Status: DONE(2026-11-03, 17 bug-* features each enabling `planted`; tests/mutants.rs asserts the named invariant; scripts/mutants.sh runs the matrix; table in TESTING; 2026-11-04 run: 17/17 caught; 2026-11-08: 27 minimal-subject + 29 OZ-wrapper bugs = 56, all caught, see fixtures/runs/mutants.json). Test: `bash scripts/mutants.sh`.

### INV-007 `ActionSet` trait for subject-specific actions
Deps: INV-005. Size M. Touches: `crates/harness`.
Acceptance: harness generic over an `ActionSet` (model + executor + event expectations) so SEP-57 and list-management actions plug in without changing the SEP-41 runner; the existing runner becomes the `Sep41Actions` implementation; no behaviour change (hash of a recorded failing report unchanged).
Status: DONE(2026-11-08, `Extension` trait in runner.rs (gate, mismatch, step, attribute, check, supply_invariant); `run_actions` is `run_with(NoExt)`; all existing tests and the 19 minimal-subject mutants unchanged). Test: `cargo test -p sik-token-invariants-harness`.

### INV-008 Authorisation invariants (IV-S41-17)
Deps: INV-005. Size M. Touches: `crates/harness`.
Acceptance: use `env.auths()` after each call to assert the required authorisers (transfer/burn/approve: `from`; transfer_from/burn_from: `spender`, not `from`); planted bug "forgets require_auth" is caught (add to INV-006 matrix).
Status: DONE(2026-11-03, env.auths() checked right after each successful call; `from` must sign transfer/approve/burn, spender (and not `from`) the _from variants; mutants bug-transfer-no-auth and bug-transfer-from-auths-owner caught). Test: `cargo test -p sik-token-invariants-subject-min auth`.

### INV-009 SPIKE: zero-amount and self-transfer behaviour (IV-S41-02, IV-S41-06)
Deps: INV-005. Size S. Touches: SPEC, catalogue.
Question: what do the Stellar Asset Contract (testutils `register_stellar_asset_contract_v2`), OZ fungible base and our subject do for `transfer(a,a,x)` and zero-amount operations? Method: run the same sequences on each in testutils; record results. Decision rule: if SAC and OZ agree, upgrade `ProjectPolicy` to the observed behaviour and make it `must`; if they differ, keep `should` and encode "fails or no change" as already stated.
Status: DONE(2026-11-08, OZ 0.7.1 agrees with subject and SAC: self-transfer and zero amounts succeed and change nothing; IV-S41-02/06 implemented as must with the observed behaviour; mutants bug-self-transfer-stale-read, bug-zero-spend-clears-allowance). Test: table of observed results in SPEC section 4 notes; IV-S41-02/06 implemented.

### INV-010 Allowance expiry (IV-S41-11, IV-S41-12)
Deps: INV-005. Size M. Touches: `crates/harness`, `crates/subject-min`.
Acceptance: `Advance { ledgers }` action using `env.ledger().set_sequence_number`-style testutils (verify the exact API for sdk 25.3.2); model tracks `live_until`; approve with past expiry and amount > 0 fails, amount 0 succeeds; allowance reads 0 after expiry; fix any subject defect found (temporary-storage TTL vs `live_until_ledger`) and record it.
Status: DONE(2026-11-03, Advance action via testutils::Ledger::set_sequence_number; model tracks live_until; runner starts at ledger 100 so past expiry is expressible; subject defect found: none; mutant bug-allowance-ignores-expiry caught). Test: `cargo test -p sik-token-invariants-subject-min expiry`.

### INV-011 Muxed transfer and event format tolerance (IV-S41-21, IV-EVT-08, IV-EVT-10)
Deps: INV-005. Size M. Touches: `crates/harness/src/events.rs`, `crates/subject-min`.
Acceptance: transfer to a `MuxedAddress` (testutils `MuxedAddress::new`) credits the base address and emits the map-format event with `to_muxed_id`; the decoder accepts single-value, vec and map forms with unknown extra keys and extra trailing topics; negative tests for wrong leading topics.
Status: DONE(2026-11-03, TransferMuxed action with G-account actors from MuxedAddress::generate; decoder keeps to_muxed_id, accepts map extra keys and trailing topics; unit tests for wrong leading topics; mutant bug-muxed-drops-id caught). Test: `cargo test -p sik-token-invariants-harness events`.

### INV-012 Clawback subject variant (IV-S41-16, IV-EVT-05)
Deps: INV-007. Size M. Touches: `crates/subject-min` (feature `clawback`), harness.
Acceptance: `clawback(from, amount)` admin function emitting only `clawback`; invariants implemented; planted bug "clawback also emits burn" caught.
Status: DONE(2026-11-03, admin `clawback` added to the subject unconditionally (not a feature: it is a non-SEP-41 admin function like mint); Sut::with_clawback; mutant bug-clawback-emits-burn caught). Test: `cargo test -p sik-token-invariants-subject-min clawback`.

### INV-013 Run the SEP-41 pack against the Stellar Asset Contract
Deps: INV-005. Size M. Touches: `crates/harness/tests/`.
Acceptance: register a SAC with testutils (`register_stellar_asset_contract_v2`), mint via `StellarAssetClient`, run `run_actions` unchanged; record every divergence from the pack as either a harness assumption bug or a documented SAC difference (e.g. SAC `approve` expiry rules, authorisation flags); SAC passes the implemented SEP-41 invariants or the differences are listed in SPEC section 4 notes.
Status: DONE(2026-11-03, tests/sac.rs: fixed sequence + 16 proptest cases against register_stellar_asset_contract_v2 with contract-address actors; differences: SAC appends the asset string topic (accepted as IV-EVT-10), no total_supply, no muxed/clawback in this run; see SPEC 4 notes). Test: `cargo test -p sik-token-invariants-harness sac`.

### INV-014 Counterexample to scenario exporter
Deps: INV-005. Size M. Touches: `crates/harness`, `crates/spec`.
Acceptance: a failing proptest case (shrunk action list) converts to an export-format scenario (`steps` + `assert` derived from the model) and is appended to a `regressions` pack file; round-trip test: the produced scenario, when run by `harness::scenario`, fails the same invariant on the planted-bug subject and passes on the conforming one.
Status: TODO. Test: `cargo test -p sik-token-invariants-harness counterexample`.

### INV-015 Map the export to `ScenarioPack`
Deps: dtc-kit/conformance publishes the schema. Size M. Touches: `schemas/`, `crates/spec`, SPEC section 6.
Acceptance: a converter and a test against dtc-kit's published schema; `mapping.scenarioPack` becomes a schema reference; no change to dtc-kit's runner (we do not define it).
Status: BLOCKED(dtc-kit/conformance ScenarioPack schema not yet written; programme dependency graph in docs/ARCHITECTURE.md).

### INV-016 OZ allowlist subject and IV-OZA-01..08
Deps: INV-003, INV-007. Size L. Touches: new crate `crates/subject-oz-allowlist` (own contract wrapper over `stellar-tokens` extension), harness.
Acceptance: contract using `FungibleToken` + `FungibleAllowList` (+ `FungibleBurnable`) with an owner as operator; IV-OZA-01..08 implemented with negative cases; idempotent allow/disallow emits nothing (IV-OZA-04) tested explicitly; error codes 113 asserted; the mint-to-non-allowed behaviour recorded (IV-OZA-07); OZ pinned exactly, attribution row proposed for `docs/THIRD_PARTY.md` and `NOTICE` (MIT, G-LICENCE).
Status: DONE(2026-11-08, crates/subject-oz OzAllowList over OZ 0.7.1 (not 0.8.0: SDK line, INV-003); harness listed.rs; IV-OZA-01..08 implemented; proptest + 3 fixed sequences; mint to a non-allowed address succeeds on OZ (IV-OZA-07 probe, subject declares mint_gated=false); 8 mutants; attribution rows: cross-project request below). Test: `cargo test -p sik-token-invariants-subject-oz`.

### INV-017 OZ blocklist subject and IV-OZB-01..07
Deps: INV-016. Size M. Touches: `crates/subject-oz-blocklist`.
Acceptance: mirror of INV-016 for the blocklist, including default-allow and error code 114.
Status: DONE(2026-11-08, OzBlockList; IV-OZB-01..07; error 114 asserted; 7 mutants). Test: `cargo test -p sik-token-invariants-subject-oz`.

### INV-018 OZ fungible base (+ burnable + total supply) as a second SEP-41 subject
Deps: INV-003, INV-011. Size M. Touches: `crates/subject-oz-fungible`.
Acceptance: the whole `sep41-core` pack passes on an OZ-built token, with the OZ map-format `approve`/`mint`/`burn` events accepted (documented difference from the minimal subject); any failure is triaged as OZ defect, SEP ambiguity or harness bug and recorded; no outreach (G-OUTREACH): draft issues under `drafts/`.
Status: DONE(2026-11-08, OzFungible passes the unchanged sep41-core runner (proptest + fixed sequence incl. muxed, expiry, negative mint); OZ map-format approve/mint/burn events accepted by IV-EVT-08 tolerance; no OZ defect found). Test: `cargo test -p sik-token-invariants-subject-oz`.

### INV-019 SEP-57 subject (OZ `rwa`) with minimal identity and compliance, IV-T57-01..04
Deps: INV-003, INV-007. Size L. Touches: `crates/subject-oz-rwa`.
Acceptance: deploy OZ RWA token with a minimal identity verifier and compliance contract in testutils (stubs written here, or OZ example contracts if licence-compatible and pinned); implement IV-T57-01 (supply), 02 (mint), 03 (burn), 04 (forced_transfer incl. frozen/unverified sender); record how much fixture code the RWA token needs (SPEC section 10 open item).
Status: DONE(2026-11-08, OzRwa (RWAToken + Pausable) with stubs.rs identity verifier + compliance (about 100 lines); IV-T57-01..04 implemented; deviation found: OZ 0.7.1 forced_transfer does not verify the recipient (0.8.0 does, source read), pinned by a test). Test: `cargo test -p sik-token-invariants-subject-oz`.

### INV-020 SEP-57 freezing, pause, recovery and batch functions, IV-T57-05..09
Deps: INV-019. Size L. Touches: `crates/subject-oz-rwa`, harness.
Acceptance: partial/full freeze, shortfall-unfreeze ordering (IV-T57-05, `oz-observed`), pause/unpause, recover_balance event order (`transfer` then `recovery_success`), frozen state carried to the new account; OZ `batch_*` functions satisfy the same invariants per element and are atomic as a whole [U until tested].
Status: DONE(2026-11-08, IV-T57-05..09 implemented and mutant-checked; batch_* functions do not exist in OZ 0.7.1 and moved to INV-032). Test: `cargo test -p sik-token-invariants-subject-oz`.

### INV-021 SEP-57 authority and compliance invariants, IV-T57-10..14
Deps: INV-019. Size M. Touches: `crates/subject-oz-rwa`.
Acceptance: operator-auth failures change no state; compliance hook rejection reverts atomically (stub compliance that panics); setter events; the `sep41-core` pack passes on the SEP-57 token for verified, unfrozen participants (IV-T57-14).
Status: DONE(2026-11-08, IV-T57-10..14 implemented; IV-T57-14 runs the SEP-41 strategy on the RWA token for verified participants (no SEP-41 burn: SEP-57 burn has another arity); deviation found: 0.7.1 RWA drops to_muxed_id, pinned by a test). Test: `cargo test -p sik-token-invariants-subject-oz`.

### INV-022 `run` against a deployed token on testnet
Deps: INV-018. Size L. Touches: `crates/cli`, `crates/harness`.
Acceptance: `token-invariants run --pack sep41-core --contract C... --network testnet` drives the pack over RPC with throwaway keys **generated at runtime** (never stored, G-SECRETS), testnet only; refuses mainnet passphrase (G-VALUE); idempotent cleanup notes; documented limits (each action is a transaction).
Status: DONE (2026-12-03, kit milestone M13). Public SDF testnet RPC and Friendbot, as for the kit's demo token. `crates/token-invariants-live`; demo-token run: 36 pass, 1 fail (IV-S41-21, the known OZ 0.7.1 gap), 9 not checked.

### INV-023 SPIKE: fork run against mainnet state (read-only)
Deps: INV-018. Size M. Touches: SOURCES, RISKS.
Question: can the pack run against a mainnet token's code and state using a fork tool (SDF docs list `fork-testing`; soroban-fork named in the P029 screen), read-only? Method: read the tool's docs and licence, run it on one public SEP-41 token in a scratch dir, record what works. Decision rule: adopt if it runs unmodified `TokenClient` calls and respects TTL/archival; else document and defer.
Status: TODO. Test: findings appended to PRIOR-ART and SPEC section 10.

### INV-024 Event-replay drift detector as a library function
Deps: INV-011 (done). Size M. Touches: `crates/harness` (or new `crates/drift`).
Acceptance: given a stream of decoded events and a balance oracle, report addresses where replayed balance != `balance()` (IV-EVT-07 outside the proptest loop); fixtures include a non-conforming synthetic token (mint without event, burn encoded in the address slot as in stellar-etl#467 [V]); output JSON documented; consumable by `holders-at-ledger` HAL-033 by file, not by import (ADR-0002).
Status: DONE(2026-11-03, implemented in crates/census/src/drift.rs (not the harness: it needs mainnet XDR, not testutils): per-transaction event delta vs storage delta; synthetic tests for silent mint, event without storage change, removed entry, non-Balance layout; output in census.json `reconciliation`). Test: `cargo test -p sik-token-invariants-census drift`.

### INV-025 Versioning and golden export hashes
Deps: INV-002. Size S. Touches: `crates/spec`, `fixtures/golden/`.
Acceptance: `fixtures/golden/<pack>.json` committed with provenance; a test fails when the export changes without bumping `pack.version`; `CHANGELOG` section in SPEC describes the bump policy (catalogue wording change = patch, new invariant = minor, semantic change/removal = major).
Status: TODO. Test: `cargo test -p sik-token-invariants-spec golden`.

### INV-026 TypeScript reader (cross-language check)
Deps: INV-002. Size S. Touches: `scripts/`, docs only (no package in the Rust workspace).
Acceptance: a Node 24 script `scripts/read-pack.mts` (type stripping, no dependencies beyond `node:crypto`) reads an exported pack, recomputes `contentHash` (compact JSON, sorted keys) and prints a table of invariants; agrees with Rust on all four packs.
Status: TODO. Test: `node scripts/read-pack.mts fixtures/golden/sep41-core.json`.

### INV-027 Contributor guide: how to add an invariant
Deps: INV-005. Size S. Touches: `docs/` inside the project, TESTING.
Acceptance: template (id, basis, source quote with commit, model effect, event expectations, negative mutant, status flip) and a review checklist (no invented behaviour; every `sep-text` claim quotes the SEP line; every `oz-observed` names file and commit).
Status: TODO. Test: a second agent adds a dummy invariant following it (then removes it).

### INV-028 SPIKE: cost of one proptest case
Deps: none. Size S. Touches: TESTING.
Question: wall time and memory per proptest case (deploy + 24 actions) with testutils, and the number of cases a 10-minute CI budget allows; also whether `Env` budget limits are hit. Decision rule: set default `cases` so a full pack runs in <= 5 minutes on 4 cores; document `PROPTEST_CASES` overrides.
Status: TODO (partial 2026-11-08: 256 cases per OZ property, 6 properties + 12 fixed tests, ran in 7 m 44 s wall on the shared 4-core machine; table in TESTING still to write). Test: table in TESTING.

### INV-029 SPIKE: plug the pack into Breakwater / Soroban-Fuzzer
Deps: INV-014. Size M. Touches: PRIOR-ART, RISKS.
Question: can our invariants run as handlers/invariants inside Breakwater (Apache-2.0, 1 star, 2026-10-27 [P]) or Soroban-Fuzzer (Apache-2.0, 7 stars) without copying their code, giving coverage-guided search instead of plain proptest? Method: read their extension APIs, write a 50-line adapter in a scratch dir, report. Decision rule: adopt only if the adapter works against two repository versions; otherwise stay on proptest.
Status: TODO. Test: findings appended to PRIOR-ART.

### INV-030 Licence gate and third-party records
Deps: INV-016. Size S. Touches: `deny.toml`, requests to `docs/THIRD_PARTY.md` and `NOTICE`.
Acceptance: `cargo deny check licenses` passes; OZ (MIT) dev-dependencies listed with version and commit; no copied OZ source files (grep test for OZ SPDX headers in repo).
Status: TODO. Test: `cargo deny check licenses`.

### INV-031 Standards drift watcher
Deps: none. Size S. Touches: `scripts/check-standards.sh`.
Acceptance: script compares the last-change commit of `sep-0041.md` and `sep-0057.md` in stellar-protocol and the latest OZ release tag with the SHAs recorded in `crates/spec/src/pack.rs` / SPEC section 1 using `gh api` read-only; prints "unchanged" or the diff of the changelog sections; exit code 1 on drift so a human re-reviews the catalogue.
Status: TODO. Test: `bash scripts/check-standards.sh` (expects "unchanged" as of 2026-10-31).

### INV-032 OZ batch functions (SEP-57 `batch_*`) and the OZ 0.8.0 line
Deps: a decision to move the workspace to `soroban-sdk` 28 (OZ 0.8.0). Size M.
Acceptance: subject-oz on `stellar-tokens` 0.8.0; `batch_transfer`, `batch_mint`, `batch_burn`, `batch_set_address_frozen`, `batch_freeze_partial_tokens`, `batch_unfreeze_partial_tokens`, `batch_forced_transfer` satisfy the per-element invariants and are atomic as a whole; the two OZ 0.7.1 deviation tests flip (expected to pass on 0.8.0 per source read); RISKS records the CLI-template mismatch.
Status: TODO.

### INV-033 Demo web app and MVP docs
Deps: INV-016..021. Size M. Touches: `web/`, `scripts/demo-data.sh`, `scripts/record-tests.sh`, `fixtures/runs/`, MVP-PLAN, DEMO, PITCH, DEPLOY.
Acceptance: Vite + React + TS strict + Tailwind v4 static app over committed data produced from recorded runs; every figure carries provenance; gates visible; `pnpm build` offline.
Status: DONE(2026-11-08, see web/ and DEMO.md).

---

## Census tickets (A3, added 2026-11-03; prefix TIN)

### TIN-001 Prior-art re-check for packs + census
Deps: none. Size S. Touches: PRIOR-ART.
Status: DONE(2026-11-03, PARTIAL overlap: SDF Go VerifyEvents reconciles classic entries but skips contract holders; Hubble `contract_token_balance_sources` seed is the hand-curated version of the census output; no published per-token census found. Scope narrowed to contract-data balances, seed-format output).

### TIN-002 Census crate: capture, drift, interface, report
Deps: TIN-001. Size L. Touches: `crates/census`, SPEC 11.
Acceptance: `token-census enumerate|capture|analyze`; read-only network (no send path); observation format with raw XDR; offline analyze is deterministic; unit tests for event decoding, drift, interface, Wasm sections, data-lake naming.
Status: DONE(2026-11-03, see SPEC 11; tests in `cargo test -p sik-token-invariants-census`).

### TIN-003 First census run with committed fixtures
Deps: TIN-002. Size M. Touches: `fixtures/census/`, `census/`.
Acceptance: `bash scripts/census.sh` regenerates `census/census.{json,md}` from mainnet; fixtures + `census.provenance.json` committed; `bash scripts/census.sh --offline` reproduces the committed census byte for byte; offline test over the committed fixtures.
Status: DONE(2026-11-04, 45 tokens, 504 read-only requests, 94 data-lake ledgers, fixtures 1.3 MB with provenance; 14 consistent, 0 drift, 30 without events in the RPC window; first run lost 36 tokens' event samples because the RPC retention window slid during a slow run: fixed by re-reading the window per token and retrying from the reported bound; fixture test reproduces census.json byte for byte).

### TIN-004 Scheduled regeneration
Deps: TIN-003. Size S. Touches: `scripts/`, docs.
Acceptance: a documented cron/CI recipe (no hosted service, no secrets) that reruns capture weekly and diffs verdicts; nothing deployed by agents.
Status: TODO.

### TIN-005 Full-history replay at ledger L for every holder
Deps: holders-at-ledger (#9) state-at-ledger service. Size M.
Acceptance: for each token, replay all events from creation to L and compare with every holder's balance at L read from #9's file output (TIN-C01).
Status: BLOCKED(cross-project: holders-at-ledger HAL state-at-ledger output; request TIN-C01).

### TIN-006 Ledger selection from storage changes, not only events (CPAL reconciled in the 2026-11-04 sample because no pool join was sampled)
Deps: TIN-003. Size M.
Acceptance: also sample ledgers where the token's contract data changed without events (catches CPAL-type silent mints outside the trailing window); source: a contiguous data-lake scan per token over a bounded window, or #9 / Hubble `contract_data` if available read-only.
Status: TODO.

### TIN-007 Second population source
Deps: TIN-003. Size S.
Acceptance: union Stellar Expert with an independent list (e.g. contracts whose spec declares the SEP-41 functions, from wasm-catalog (#8) output by file, or soroindex); report tokens only one source lists.
Status: TODO.

### TIN-008 Drafts for upstream (G-OUTREACH)
Deps: TIN-003. Size S. Touches: `drafts/`.
Acceptance: draft comment for stellar-etl#467 / wallet-backend#610 pointing to the census and listing candidate seed rows; the user decides whether to post.
Status: TODO (agents never post).

### TIN-009 SAC trustline reconciliation at scale
Deps: TIN-003. Size S.
Acceptance: raise `--max-txs` for SAC baseline rows and report classic trustline checks separately from contract holders; compare a sample with Go VerifyEvents output (differential), read-only.
Status: TODO.

### TIN-010 Metadata via instance storage when simulation fails
Deps: TIN-003. Size S.
Acceptance: when `decimals/name/symbol` simulation errors (seen: contract error #105 on BLT), read the instance storage `METADATA`-style keys and report both.
Status: TODO.

---

## Cross-project requests

* `dtc-kit/conformance` owner: publish the `ScenarioPack` schema (or tell us the intended shape) so INV-015 can map; confirm that alias-based steps (`mint`, `transfer`, ... with decimal-string amounts) are acceptable as scenario input, and which `ScenarioPack` tags you want per pack.
* Programme docs: clarify in `docs/CONVENTIONS.md` that `@published`/`@inferred`/`@unknown` are DTCC requirement statuses (G-DTCC) and not applicable to SEP/OZ-derived invariants; record the `soroban-sdk` pin (25, CLI 25.2.0 template) in the toolchain table; add `invariant-pack` to "Cross-project contracts".
* **TIN-C01 -> holders-at-ledger (#9), 2026-11-03:** the census (SPEC 11) would use, by file and read-only, a per-ledger balance snapshot for given (contract, holder[]) pairs at ledger L (JSON: `{contract, ledger, holders: [{address, entryXdr|null}]}`) to replay full history (TIN-005). In return the census publishes, per token, the balance storage layout it inferred (`census.json` `tokens[].reconciliation.chosenLayouts`), which #9 could use to decode balance entries. No code dependency in either direction (ADR-0002).
* **Programme (`NOTICE`, `docs/THIRD_PARTY.md`), 2026-11-08:** add OpenZeppelin `stellar-tokens`, `stellar-contract-utils`, `stellar-macros`, `stellar-governance` 0.7.1 (MIT, https://github.com/OpenZeppelin/stellar-contracts, tag v0.7.1) as dev/test dependencies of `projects/token-invariants/crates/subject-oz` (not published, no code copied) (G-LICENCE).
* User: decide whether the two OZ 0.7.1 RWA deviations (forced_transfer recipient not verified; muxed id dropped), both fixed in 0.8.0 per source read, need any note upstream; agents only draft (G-OUTREACH).
* User: decide whether OZ-derived findings (IV-OZA-07, OZ event-format mismatch between docs and code) are worth reporting upstream; agents only draft (G-OUTREACH).
