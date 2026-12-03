# holders-at-ledger: TASKS

Statuses: `TODO`, `IN-PROGRESS(date)`, `DONE(date, note)`, `BLOCKED(reason or gate)`. Pick the lowest-numbered `TODO` whose dependencies are `DONE` (docs/AGENT_GUIDE.md). Sizes are `[E]`: S = half a day, M = 1 day, L = 2 days. Every acceptance criterion is a command or a checkable artefact. "Check" below means the project check script: `scripts/check.sh` (fmt, clippy -D warnings, test), created at scaffold and hardened by HAL-001.

Tickets referenced by `todo!("HAL-NNN")` in code are the ones that replace that stub.

**First five (start immediately, no dependencies, in parallel):** HAL-001, HAL-002, HAL-003, HAL-004, HAL-005. HAL-004 + HAL-005 turn the time crate from stubs into two real, cross-checkable resolvers.

---

### HAL-001 Check script and CI-ready commands
Deps: none. Size S. Touches: `scripts/check.sh`, README.
Acceptance: extend the existing `scripts/check.sh` (created at scaffold) so it runs `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and exits non-zero on any failure; `bash scripts/check.sh` exits 0 on a clean tree. Add `cargo deny`-style licence listing as a non-failing step (full gate in HAL-035).
Status: DONE(2026-11-04, `scripts/check.sh` runs fmt, clippy -D warnings, workspace tests and the Python verifier; licence listing still HAL-035).

### HAL-002 Schema conformance suite
Deps: none. Size M. Touches: `schemas/`, `fixtures/schema/valid|invalid/`, `crates/cli/tests/`, `scripts/verify-snapshot.py`.
Acceptance: >= 12 valid and >= 25 invalid documents (one per schema rule: unsorted holders are NOT a schema rule, so they live in the consistency tests; each invalid file has a sibling `.why.txt`); both the Rust test and `python3 scripts/verify-snapshot.py` agree on every file's validity (a script `scripts/run-conformance.sh` compares them); covers exact-with-excluded-class, missing `reason`, number amounts, unknown members, wrong address prefix per `holderType`, `claimants` on an account, `delta != "0"` with `exact`.
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-cli && bash scripts/run-conformance.sh`.

### HAL-003 Canonical JSON cross-implementation vectors
Deps: none. Size S. Touches: `crates/core/src/canonical.rs`, `fixtures/canonical/`, `scripts/`.
Acceptance: >= 30 canonicalisation vectors (key order incl. non-BMP keys sorted by UTF-16, escapes, empty containers, big integers up to 2^53-1, nested arrays) in `fixtures/canonical/vectors.json` with expected canonical text and sha256; Rust test consumes it; a Python script independently produces the same expected values; a proptest property asserts `canonical(parse(canonical(v))) == canonical(v)` for random schema-shaped values. Any discrepancy is fixed in SPEC 4.1 first.
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-core canonical && python3 scripts/canonical-vectors.py --check`.

### HAL-004 Stellar Expert resolver
Deps: none. Size M. Touches: `crates/time/src/lib.rs` (+ new `stellar_expert.rs`), `fixtures/time/stellar-expert/`.
Acceptance: `StellarExpertResolver` implements `LedgerResolver` over a minimal blocking HTTP client behind a trait so tests inject recorded responses; sends a `User-Agent` naming the tool; maps HTTP 400 on a future timestamp to `E_TIME_FUTURE`, timestamps before ledger 2 to `E_TIME_BEFORE_GENESIS`, network failure/5xx/429 to `E_RESOLVER_UNAVAILABLE` with bounded retry (3 tries, honours `Retry-After`); caches by `(network, timestamp)`. Recorded fixtures reproduce the 2026-10-31 answers (`1767225596 -> 60559443`, `1767225595 -> 60559442`, `1767225597 -> 60559443`). Records, in `SOURCES.md` S-SE-1, observed latency over >= 30 calls and any rate-limit header; states the terms-of-use status as [U] if no terms page is found. Live test behind `--ignored`.
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-time` and `cargo test -p sik-holders-at-ledger-time -- --ignored live_stellar_expert`.

### HAL-005 Lake bisection resolver (HEAD-only)
Deps: none. Size M. Touches: `crates/time/src/lib.rs` (+ `lake.rs`), `crates/core/src/lake.rs`.
Acceptance: `LakeBisectResolver` finds the newest ledger by listing (delimiter listing, first partition prefix, first key), then uses `bisect_at_or_before` with `closed_at(s)` = HEAD of `hal_core::lake::object_url(s)` reading `x-amz-meta-start-ledger-close-time`; no body downloads; HTTP via the same injectable client; unit tests with a synthetic bucket; live test (ignored) resolves `2026-01-01T00:00:00Z` to 60559443 in <= 30 HEAD requests (assert the count) and `2025-12-31T23:59:56Z` to 60559443, `2025-12-31T23:59:55Z` to 60559442.
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-time && cargo test -p sik-holders-at-ledger-time -- --ignored live_lake`.

### HAL-006 Fallback resolver and `resolve-time`
Deps: HAL-004, HAL-005. Size S. Touches: `crates/time`, `crates/cli`.
Acceptance: `FallbackResolver` implemented; with `--verify-time` it calls both and returns `E_RESOLVER_DISAGREE` listing both answers on difference; `holders-at-ledger resolve-time --at <spec>` prints `{"sequence","closedAt","closedAtUnix","resolver"}`; CLI test with fake resolvers covers success, fallback on `E_RESOLVER_UNAVAILABLE`, disagreement (exit 1, code printed).
Status: TODO. Test: `cargo test --workspace resolve_time`.

### HAL-007 CSV baseline reader
Deps: none. Size M. Touches: `crates/sources/src/lib.rs` (+ `csv_baseline.rs`), `fixtures/baseline/`.
Acceptance: `CsvBaseline::open` validates header, rows (SPEC 7.1) and sidecar `baseline.meta.json`; rejects float/exponent/negative balances (`E_BASELINE_SCHEMA`); `rows(asset)` filters by asset; fixtures include a 20-row mixed baseline and 6 malformed files; no float parsing anywhere (grep test).
Status: DONE(2026-11-03, `CsvBaseline::open` + 20-row synthetic mixed baseline + 6 malformed fixtures from `scripts/gen-baseline-fixtures.py`; no float parsing, guarded by a test).

### HAL-008 Lake head discovery and object fetch with cache
Deps: HAL-005 (shares the HTTP trait). Size M. Touches: `crates/sources` (HttpLake), `fixtures/lake/`.
Acceptance: `HttpLake::head()` via delimiter listing; `fetch(seq)` GETs one object, verifies zstd frame and size, caches to `--cache-dir` keyed by sequence; HEAD-before-GET to refuse objects > 1 MiB compressed unless `--allow-large`; measures and records in SOURCES S-LAKE-1 the lag between lake head and Horizon head over >= 20 samples; no more than 10 objects downloaded by tests (guard in code and in the test).
Status: DONE(2026-11-03, `HttpLake` fetch/head/cache, `file://` mirror, 8 MiB guard, `E_LAKE_GAP`; lake-lag sampling over 20 heads not done, moved to HAL-045).

### HAL-009 Native LedgerCloseMeta decoding (classic entries)
Deps: HAL-008. Size L. Touches: `crates/sources` (new `decode.rs`), `fixtures/lake/slice-*/`.
Acceptance: decode `LedgerCloseMetaBatch` (V0/V1/V2 as present) with the `stellar-xdr` crate version matching protocol 25-29 (record version in SOURCES), emit ordered `EntryChange` for `Account`, `Trustline`, `ClaimableBalance`, `LiquidityPool` entries incl. fee, upgrade and operation changes; 50 consecutive ledgers captured by script (`scripts/capture-lake-slice.sh`, ~6 MB, ledger range stated in provenance) decode identically to `stellar xdr decode` (CLI 25.2.0) on a sampled 5 ledgers (script `scripts/diff-xdr.sh`); `E_XDR_DECODE` on corrupt input; unknown future entry types are skipped, not fatal, but counted.
Status: DONE(2026-11-04, stellar-xdr =28.0.0; ordered changes incl. fee, Soroban sequence bumps, refunds, upgrades, evictions; `fixtures/lake/slice-001` = 20 real ledgers. Instead of diffing with `stellar xdr decode` (CLI 25.2.0 bundles XDR 25), every STATE pre-image is checked against the reconstructed state; see SPEC 14.1).

### HAL-010 Hubble export recipe and optional BigQuery reader
Deps: HAL-007. Size M. Touches: `docs/hubble-export.md` (new, inside the project), `crates/sources` feature `bigquery`.
Acceptance: `docs/hubble-export.md` gives the exact SQL per baseline class producing the SPEC 7.1 CSV (integer stroops via `CAST(ROUND(balance * 1e7) AS INT64)` only after HAL-011 confirms units), the way to obtain `asOfLedger`, and cost guidance; the feature-gated reader compiles with `--features bigquery` but is never built in default or test runs; nothing in the repo requires a login. Mark the SQL `[U]` until HAL-011 or a user run confirms it.
Status: TODO. Test: `cargo check --workspace && cargo check -p sik-holders-at-ledger-sources --features bigquery`.

### HAL-011 SPIKE: Hubble baseline semantics (needs user)
Deps: HAL-010. Size M. Touches: SPEC 7.2, `docs/hubble-export.md`.
Question: what are `balance` units and exactness in `trustlines_snapshot` / `accounts_snapshot` / `liquidity_pools_snapshot`, which ledger does the last row before a day boundary correspond to, and is `contract_data_snapshot` complete for SAC balances? Method: the user (or an agent given an exported file) runs three bounded queries on one small asset; compare with the same entries read from the lake via HAL-009. Decision rule: if units are whole-unit floats or boundaries are not ledger-aligned, SPEC 7.1 gains a mandatory repair step (HAL-036) and `asOfLedger` is derived from `max(ledger_sequence)` of the rows; if a day boundary cannot be tied to a ledger, Hubble is demoted to "advisory cross-check" and HAL-012's lake-only baseline becomes the primary path.
Status: BLOCKED(needs user: Google Cloud login or an exported file; agents must not log in).

### HAL-012 SPIKE: baseline without BigQuery
Deps: HAL-008. Size M. Touches: SPEC 7.4, RISKS.
Question: how can an asset's state before day D-1 be obtained with no login and without downloading the whole lake (65 million ledgers, about 130 KB each, roughly 8 TB [E: 65e6 x 130 KB])? Candidates: (a) Hubble export by the user; (b) history-archive bucket files at a checkpoint (size per checkpoint unknown [U]); (c) parquet partitions of the lake by date (each ledger ~275-310 KB; full history is larger than XDR); (d) per-asset index built incrementally and shipped as a static file. Measure the size of one checkpoint's bucket set from the archive index (listing and HEAD only, no download). Decision rule: pick (b) if one checkpoint is < 100 GB, else document (a) as the only supported baseline for assets older than the no-baseline window, and write the cost into README.
Status: TODO. Test: spike note added to SOURCES/RISKS with numbers and dates.

### HAL-013 Native and trustline resolvers
Deps: HAL-007, HAL-009. Size M. Touches: `crates/assets`.
Acceptance: `TrustlineResolver` and `NativeAccountResolver` fold baseline rows and `EntryChange`s (create/update/remove, ordering within a ledger) into holders with `trustlineFlags`; zero balances dropped; liabilities do not alter balance; property test: random change sequences equal a reference model (BTreeMap) fold; fixtures: auth revoked trustline stays listed, removed trustline disappears, issuer never listed.
Status: DONE(2026-11-03, trustline + native resolvers; fold vs BTreeMap reference model over 200 pseudo-random sequences; removals and other assets ignored).

### HAL-014 Claimable balance resolver and baseline policy
Deps: HAL-009, HAL-012. Size L. Touches: `crates/assets`, SPEC 5.4.
Acceptance: resolver folds `ClaimableBalanceEntry` creates/removes (claim, clawback, expiry by claim) for the asset, keeping claimants+predicates; implements the policy HAL-012 chose for balances created before the baseline, or records `claimableBalance.included=false` with a reason string when none exists; test that an excluded class forces `unreconciled` end to end; SPEC 5.4 updated to the final text.
Status: IN-PROGRESS(2026-11-03, resolver done (create/update/remove, claimants kept); baseline policy: with a Hubble baseline the class stays excluded (SPEC 5.4) unless completeness is proven or asserted; HAL-012 still open).

### HAL-015 Liquidity-pool reserve resolver and look-through output
Deps: HAL-009, HAL-013. Size M. Touches: `crates/assets`, `crates/reconcile`, schema `lookThrough`.
Acceptance: reserve of the target asset per pool as `liquidity_pool` holders with `poolTotalShares`; `--look-through` builds the `lookThrough` object using `hal_assets::look_through` from `pool_share` trustlines; every pool's apportioned sum equals its reserve (assert in code, `E_SUPPLY_MISMATCH` otherwise); schema + Python verifier accept the output; includes a pool-share holder whose trustline is deleted mid-replay.
Status: IN-PROGRESS(2026-11-03, reserve resolver done; `--look-through` output not wired, exits 70).

### HAL-016 SAC contract-balance resolver
Deps: HAL-009. Size L. Touches: `crates/assets`, `crates/sources` (contract data decode), `crates/core` (SAC id derivation).
Acceptance: compute the SAC contract id for a classic asset and for native from the passphrase (`HashIdPreimage::ContractId(FromAsset)`; vector checked against `stellar contract id asset --asset <a> --network ...` of CLI 25.2.0 for three assets); decode SAC `Balance(Address)` entries (value map `{amount, authorized, clawback}`) into `contract` holders; ignore non-balance keys; amounts > i64::MAX are legal in SAC? Check and record the answer in SPEC 5.2.
Status: DONE(2026-11-03, SAC id derivation matches `stellar contract id asset` for native/USDC/EURC (`scripts/check-sac-id.sh`); SAC `Balance` decode; amounts are i128 and must be >= 0 (`E_NEGATIVE_BALANCE`)).

### HAL-017 SEP-41/SEP-57 token profiles (storage and events)
Deps: HAL-009, HAL-016. Size L. Touches: `crates/assets`, `fixtures/tokens/`, SPEC 5.6.
Acceptance: profile registry (TOML or JSON, in repo) describing key/value shapes; shipped profiles for OZ `stellar-tokens` v0.7/v0.8 `Balance(Address)` and the soroban-sdk token example; event derivation handling single-value and map data formats and `to_muxed_id`; if both storage and events are available both are computed and any disagreement fails RC-03; token without a profile and without conforming events -> `E_UNSUPPORTED_ASSET_CLASS`. Fixture contracts come from `projects/token-invariants` outputs by value copy only if licence-compatible (own code), recorded in provenance.
Status: IN-PROGRESS(2026-12-03, OZ `stellar-tokens` v0.7 `Balance(Address)` storage profile, hard-coded, tested in `crates/holders-at-ledger-state/tests/token.rs`. Not done: profile registry file, v0.8 and soroban-sdk example profiles, per-holder event derivation). Test: `cargo test -p sik-holders-at-ledger-assets sep41`.

### HAL-018 Asset classification (SAC vs custom, canonicalisation)
Deps: HAL-009. Size M. Touches: `crates/assets`, `crates/core`.
Acceptance: for a `C...` input, read the contract instance entry at N: executable `StellarAsset` -> recover the underlying asset (from instance storage `METADATA`/asset info) and canonicalise to `CODE:ISSUER`/`native`; Wasm executable -> custom token (profile lookup, read `decimals()` from storage or via profile); unknown -> `E_UNSUPPORTED_ASSET_CLASS`. Tests with recorded entries for one SAC, one native SAC, one custom token.
Status: IN-PROGRESS(2026-12-03, instance executable inspected at N: SAC refused with a pointer to `CODE:ISSUER`, Wasm read as a token with `decimals` from storage. Not done: canonicalising a SAC id to its asset). Test: `cargo test -p sik-holders-at-ledger-assets classify`.

### HAL-019 End-to-end `snapshot` (offline fixture)
Deps: HAL-006, HAL-007, HAL-009, HAL-013. Size L. Touches: `crates/cli`, `crates/reconcile`.
Acceptance: `snapshot` wires resolve -> baseline -> replay -> resolvers -> assemble -> write; works fully offline against a local mirror (`--lake-url file://...`) built from a recorded slice; the unsupported classes are recorded as excluded with reasons; writes canonical JSON; on non-`exact` exits 3 unless `--allow-unreconciled`; golden test: output hash equals `fixtures/e2e/expected.snapshotHash`.
Status: IN-PROGRESS(2026-11-08, `snapshot --index` and `snapshot-batch` work end to end on real data: 49 pubnet snapshots of 8 assets in `fixtures/explorer/` (45 `exact`, 4 `unreconciled`), Rust and Python verifiers agree; an unreconciled snapshot could not be written (`eventDelta: null`), fixed with a regression test. Still open: the lake-replay-from-baseline-day path without an index (exits 70), outside the MVP).

### HAL-020 Reconciliation checks RC-01, RC-02, RC-06
Deps: HAL-019. Size M. Touches: `crates/reconcile`.
Acceptance: implements RC-01 (structure incl. address-kind validity per `holderType`), RC-02 (sums), RC-06 (deterministic spot checks with seed from `asset.canonical` + ledger, point-read via lake or RPC); `checks` sorted by id; failing a check yields `mismatch` even if `delta == 0`; table-driven tests for every status transition (SPEC 3.6).
Status: IN-PROGRESS(2026-11-04, RC-01/RC-02 enforced by assembly; RC-06 spot checks not built).

### HAL-021 Event-delta reference supply (RC-03)
Deps: HAL-009, HAL-019. Size L. Touches: `crates/sources` (event extraction), `crates/reconcile`.
Acceptance: extract CAP-67 `mint`, `burn`, `clawback` (and issuer-side `transfer` per classic rules) for the asset over (B, N]; `referenceSupply = baselineSum + net`; test with synthetic ledgers where a claim, a pool deposit and a clawback occur; documents in SPEC 10 the classic-asset caveat that events may be rewritten retroactively [V: discussion #1843].
Status: DONE(2026-11-04, RC-03 from CAP-67 `mint`/`burn`/`clawback` events of the asset SAC over the window; i128 and map data forms).

### HAL-022 Contract total supply reference (RC-04)
Deps: HAL-017. Size M. Touches: `crates/assets`, `crates/reconcile`.
Acceptance: read the token's supply from profile-defined storage at N (OZ `TotalSupply` extension key; SEP-57 `total_supply`); `referenceMethod = contract_total_supply`; skipped (not failed) when the token has none; test with a token whose supply drifts from the sum of balances -> `mismatch` with the correct signed delta.
Status: IN-PROGRESS(2026-12-03, OZ `TotalSupply` read at N, `contract_total_supply`, drift gives `mismatch` with the signed delta. Not done: SEP-57 `total_supply` of other layouts). Test: `cargo test -p sik-holders-at-ledger-reconcile contract_supply`.

### HAL-023 External current-supply cross-check (RC-05)
Deps: HAL-004 (HTTP trait). Size S. Touches: `crates/reconcile` or `crates/time` client module.
Acceptance: `GET https://api.stellar.expert/explorer/public/asset/{canonical}` `supply` compared with `holdersSum` only when `N >= head - head_tolerance`; unit conversion between Stellar Expert's `supply` and base units documented and tested on a recorded response [U: the unit is not yet verified; this ticket verifies it]; skipped otherwise.
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-reconcile external`.

### HAL-024 SPIKE: native XDR decode cost per ledger
Deps: HAL-009. Size S. Touches: SOURCES, BUILD-PLAN estimate, README.
Question: how long does Rust decode + entry-change extraction take per ledger (single thread and 4 threads), compared with JS 4.3-8.2 s (activity-ledger F-6)? Method: time decoding 50 captured ledgers (zstd + decode + filter) on this machine; report p50/p95 and CPU model. Decision rule: if p50 > 1 s/ledger single-threaded, restructure to decode only needed arms lazily (skip transaction bodies without relevant entry changes) before HAL-030; otherwise record the replay-time table (ledgers/day = 17,280 [I: 86,400 s / 5 s]).
Status: DONE(2026-11-04, absorbed by HAL-043; README "Measured").

### HAL-025 SPIKE: resolver agreement and Stellar Expert limits
Deps: HAL-006. Size S. Touches: SOURCES S-SE-1, RISKS.
Question: do Stellar Expert and the lake agree on all of 200 pseudo-random timestamps across 2015-2026, and what are the observed limits (429 behaviour at 5 req/s for 60 s, from one IP)? Decision rule: any disagreement -> make `--verify-time` mandatory and file the discrepancy list for the user (G-OUTREACH: draft only); 429s -> set default rate limit and document.
Status: TODO. Test: committed spike result with raw samples in `fixtures/time/agreement.json`.

### HAL-026 Real golden snapshot (no-baseline mode)
Deps: HAL-019, HAL-021. Size L. Touches: `fixtures/golden/`, docs.
Acceptance: choose a classic asset first seen within the last ~7 days (verify first-seen via a lake scan of the asset's issuer or Stellar Expert), replay from its first ledger to a recent ledger (<= 2,000 ledgers, <= 300 MB total; record size), `snapshot` returns `exact` or a documented, explained `mismatch`; compare `holders` against Stellar Expert `/asset/{id}/holders` taken at the same head (they must match when N = head within tolerance); fixture + `*.provenance.json` committed; `scripts/verify-snapshot.py` agrees.
Status: IN-PROGRESS(2026-11-08, real golden snapshot of robovac:GAFB...36GD at 65290900 is exact via `--assert-new`; reproduced byte-for-byte in hash (`sha256:619a9a01...a24bec`) by the batch path over the rebuilt index; five assets of issuer GDZ4...TC6Y are `exact` with proven completeness at 8 ledgers each. Stellar Expert holder comparison at the same head not done (the head has moved on; needs a fresh window)).

### HAL-027 Concord cross-check
Deps: HAL-026. Size M. Touches: SOURCES, RISKS, `fixtures/golden/`.
Question: do Concord's record-date holder lists (useconcord/concord, `docs/corporate-actions.md`, issue #822 export) and ours differ, and why (claimable balances, pools, contracts)? Method: read Concord's code/docs and, if it can run locally read-only against a public RPC, run it on the same asset and ledger; do not post issues (G-OUTREACH). Output: a table of differences per holder class.
Status: BLOCKED(needs HAL-026; Concord export format [U]).

### HAL-028 Consumer contract for dtc-kit/reconciliation and Concord
Deps: HAL-002. Size S. Touches: `docs/`, cross-project requests.
Acceptance: `schemas/holders-snapshot.schema.json` + sealed example + a 10-line consumer guide (validate, recompute hash, interpret `reconciliation.status`, handle `coverage.*.included=false`) in `docs/consumer-guide.md`; the list of questions for the dtc-kit owner written under "Cross-project requests" below; an ADR draft `docs/decisions/` request recorded (programme docs are not edited here).
Status: TODO. Test: `python3 scripts/verify-snapshot.py examples/holders-snapshot.example.json`.

### HAL-029 Determinism and CLI polish
Deps: HAL-019. Size M. Touches: `crates/cli`.
Acceptance: running `snapshot` twice (different thread counts, with and without cache) produces byte-identical output files; `--out` writes atomically; `--format canonical|pretty`; progress on stderr only; exit codes per SPEC 8.4 each covered by a test.
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-cli determinism`.

### HAL-030 Parallel replay and throughput
Deps: HAL-024, HAL-019. Size L. Touches: `crates/sources`, `crates/cli`.
Acceptance: bounded worker pool fetching and decoding in parallel while preserving apply order; measured ledgers/second table (1, 2, 4 workers) committed; memory bounded (no more than N ledgers in flight, flag `--max-in-flight`); output unchanged versus single-threaded (hash equality test).
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-sources parallel`.

### HAL-031 Testnet support
Deps: HAL-008. Size M. Touches: `crates/core`, `crates/sources`, `crates/time`.
Acceptance: document the testnet lake layout (date-prefixed `ledgers/testnet/<date>/` observed 2026-10-31; no root `.config.json`) from listings, implement `--network testnet` for resolve-time (Stellar Expert `testnet` path works) and lake access, and note that testnet resets change sequence numbers (2026-01-01 -> 246457 on 2026-10-31).
Status: IN-PROGRESS(2026-12-03, `--network testnet` for `index`, `lake-head` and snapshots; the network is stored in the index. Not done: `resolve-time`). Test: `cargo test --workspace testnet`.

### HAL-032 SEP-57 frozen-token exposure (schema minor)
Deps: HAL-017. Size M. Touches: schema, SPEC 5.6.
Acceptance: decision recorded (add optional `frozenBalance` to contract holders in schema 1.1.0, or keep out); if added, schema + Rust types + conformance fixtures + Python verifier updated, hash vectors regenerated, version bumped to 1.1.0 with `$id` changed; consumers notified through the cross-project request list.
Status: TODO. Test: `bash scripts/run-conformance.sh`.

### HAL-033 Exception corpus for non-conforming tokens
Deps: HAL-017, HAL-021. Size L. Touches: `fixtures/exceptions/`, docs.
Acceptance: for >= 10 contract tokens (including the CHFD and GYEN classes named in stellar-etl#467 [V]), compute storage-derived and event-derived balances at one ledger, list tokens that disagree and the reason; machine-readable `fixtures/exceptions/corpus.json`; used as test input for RC-03.
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-assets exception_corpus`.

### HAL-034 Operator runbook
Deps: HAL-019, HAL-010. Size S. Touches: `docs/runbook.md`.
Acceptance: step-by-step for an auditor to reproduce a snapshot from scratch, including the independent verification (`verify`, Python script), where to get the Hubble export, expected run time from HAL-024/030 measurements, and what each `reconciliation.status` means; reviewed by the user.
Status: TODO. Test: a second agent follows it on the HAL-026 asset and reproduces the hash.

### HAL-035 Native asset support and licence gate
Deps: HAL-013, HAL-016. Size M. Touches: `crates/assets`, `deny.toml`, `docs/THIRD_PARTY.md` request.
Acceptance: `native` snapshots stream to disk without holding all accounts in memory (documented memory bound); `cargo deny check licenses` (config in repo) passes with Apache-2.0/MIT/BSD/ISC/Unicode-3.0 allowed; dependency licence list added to the cross-project request for `docs/THIRD_PARTY.md`.
Status: TODO. Test: `cargo deny check licenses && cargo test -p sik-holders-at-ledger-assets native`.

### HAL-036 Float repair for large baseline balances
Deps: HAL-007, HAL-009, HAL-011. Size M. Touches: `crates/sources`, `crates/assets`.
Acceptance: baseline rows whose stroop value exceeds 2^53 - 1 (or all rows, if HAL-011 finds the column inexact) are re-read exactly from the ledger named by `last_modified_ledger` (post-state of that key); the number of repaired rows is recorded in `provenance.baseline.repaired`; test with a synthetic row at 2^53 + 1 whose float form differs from the entry.
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-sources float_repair`.

---

## A1 extension: state at any past ledger (added 2026-11-03)

Source: `../zero-to-one-discovery/reports/SDF open issues build gaps.md` section 5a A1 (stellar-rpc#375). SPEC section 14 is normative.

### HAL-037 Prior-art re-check (record-date + state-at-ledger)
Deps: none. Size S.
Acceptance: dated re-check in `PRIOR-ART.md` covering stellar-rpc#375 latest comments, RPC v2 #723 scope, lobotomoe/soroban-fork, kanatoko, iClef/Prism, stellar-cli snapshot, Hubble/Allium, Stellar Expert, SDF repos, GitHub/crates/npm searches since 2026-01-01; a STOP/narrow decision.
Status: DONE(2026-11-03, partial overlap, not a STOP: SDF draft rs-soroban-sdk PR #1657 covers per-key past-ledger state for fork tests; fork export kept thin, HAL-047 added).

### HAL-040 Ledger-entry version index
Deps: HAL-008, HAL-009. Size L. Touches: `crates/state` (`index.rs`, `ingest.rs`).
Acceptance: redb index `(LedgerKey, ledger) -> state` with baseline records at `first-1` from STATE pre-images; contiguous, hash-chained appends (`E_LAKE_GAP`, `E_HASH_MISMATCH`); pre-image check counts mismatches (must be 0 on real data); parallel fetch/decode with identical results for any worker count; offline tests over `fixtures/lake/slice-001`.
Status: DONE(2026-11-04, 1,285 real ledgers indexed; pre-image checks found and fixed two ordering facts (Soroban sequence bumps first; parallel TTL extensions keep the max); 7 offline tests over the slice).

### HAL-041 getLedgerEntries at ledger N: library, CLI, JSON-RPC
Deps: HAL-040. Size M. Touches: `crates/state` (`query.rs`, `server.rs`, `rpc_client.rs`), `crates/cli`.
Acceptance: SPEC 14.3/14.4 resolution rules (absent vs unresolved never conflated; upstream accepted only when `lastModifiedLedgerSeq < first`); `get-entries`, `history`, `serve` commands; JSON-RPC `getLedgerEntries{keys, ledger}`, `getLatestLedger`, `getHealth` with RPC-shaped members; tests via `server::handle`.
Status: DONE(2026-11-04, library + `get-entries`/`history`/`serve`; JSON-RPC tested via `server::handle`; RPC refuses TTL keys, so untouched TTLs come from the data entry response and are flagged `liveUntilFromTip` when the upstream is ahead).

### HAL-042 Tip validation against live mainnet RPC
Deps: HAL-041. Size S. Touches: `crates/state/src/compare.rs`, `fixtures/state/`.
Acceptance: `compare-tip` samples keys per entry type deterministically, compares `xdr`, `lastModifiedLedgerSeq`, `liveUntilLedgerSeq`, `extXdr` with mainnet RPC for keys not modified after the index head; result + provenance committed under `fixtures/state/`; zero mismatches or each one explained.
Status: DONE(2026-11-04; re-run 2026-11-08 with the final decoder on a fresh 250-ledger index, `fixtures/state/tip-compare.json`: 99 entries + 59 absences match mainnet RPC, 0 mismatches, 71 skipped (changed after head), 9 not comparable (live locally, absent from an RPC 175 ledgers ahead), 2 unresolved; the 2026-11-04 capture is in `fixtures/state/archive/`).

### HAL-043 Decode speed and storage measurements
Deps: HAL-040. Size S. Touches: README, SOURCES S-DECODE-1.
Acceptance: measured per-ledger decode p50/p95 (from cache, so network is excluded), index bytes per ledger and per version, ingest wall time for the measured window, CPU model; a scaling table marked [E] where extrapolated. (Absorbs HAL-024.)
Status: DONE(2026-11-04, README "Measured"; numbers taken on a machine at load ~40).

### HAL-044 Fork export in soroban-ledger-snapshot format
Deps: HAL-041. Size M. Touches: `crates/state/src/fork.rs`, `fork-test/`, `fixtures/fork/`, `scripts/capture-fork-fixture.sh`.
Acceptance: `fork` writes the soroban-ledger-snapshot 29.0.1 JSON + provenance; `fork-test` (separate workspace, soroban-sdk 29.0.1 testutils) loads a captured real-pubnet fork with `Env::from_ledger_snapshot_file` and reads SAC balances of a C holder (contract data) and a G holder (classic trustline) equal to HAL's values at N.
Status: DONE(2026-11-04, `fixtures/fork/usdc-sac-65293391.json` (118 entries) loads in soroban-sdk 29.0.1; SAC `balance` of 3 G holders (trustlines) and 2 C holders equal HAL values; `cd fork-test && cargo test`: 1 passed).

### HAL-045 Index scale-out (follow mode, pruning, larger windows)
Deps: HAL-043. Size L.
Acceptance: `index --follow` tails the lake head; optional pruning of versions older than a retention; documented size/time for a 7-day window (120,960 ledgers) measured, not extrapolated.
Status: TODO.

### HAL-046 Enumerating never-changed contract keys for fork export
Deps: HAL-044. Size M.
Question: how to include contract-data keys untouched in the window (needs a full-state baseline: history-archive buckets at a checkpoint, cf. HAL-012, or the stellar-ledger-data-indexer Postgres). Decision rule: pick the source with no login and < 100 GB.
Status: TODO.

### HAL-047 Align with rs-soroban-sdk PR #1657 (SDF draft)
Deps: HAL-044. Size S.
Acceptance: read #1657's code (Apache-2.0) and decide whether HAL's index can implement its snapshot-source trait; draft in `drafts/` (G-OUTREACH; user sends).
Status: TODO.

## MVP extension (added 2026-11-08, see `MVP-PLAN.md`)

### HAL-048 Batch snapshots (one key scan, one event scan)
Deps: HAL-019, HAL-021. Size M.
Acceptance: `hal_state::holders::snapshot_batch` and `EventDeltas` (per-ledger net supply events, parallel scan); a batch gives the same documents as one-by-one `snapshot`; CLI `snapshot-batch --plan` validates the plan before opening the index; SPEC 8 and 14.6 updated.
Status: DONE(2026-11-08, tests `crates/state/tests/batch.rs` (4, real 20-ledger slice) and CLI smoke `snapshot_batch_validates_the_plan_before_opening_the_index`; 49 explorer snapshots in 98 s wall with a warm cache at load ~5; for scale, the single robovac run of 2026-11-04 took 433 s wall at load ~20, not a controlled comparison).

### HAL-049 Store the base ledger header
Deps: HAL-040. Size S.
Acceptance: the index stores the header of `first - 1` (from the first object's previous-ledger fields or one extra fetch) so a snapshot at the window base gets `closedAt`; today it fails with `E_LAKE_GAP`.
Status: TODO.

### HAL-050 Snapshot Explorer web app (`web/`)
Deps: HAL-048. Size L.
Acceptance: Vite + React + TS strict + Tailwind v4, kit tokens, HAL accent; data only from `pnpm demo:data` (committed fixtures, provenance shown); in-browser re-verification (third verifier, tests against all fixtures); optional labelled Horizon live read; gates visible; `pnpm build` offline; light, dark and 390 px checked.
Status: DONE(2026-11-08, `pnpm test` 7 passed (all 49 snapshots verify; one-stroop tamper detected), `pnpm build` clean, screenshots checked in both themes and at 390 px (no horizontal scroll)).

### HAL-051 Developer docs site (`site/`)
Deps: none. Size M.
Acceptance: Astro 7.4.2 + Starlight 0.42.7 with the kit Starlight theme; quickstart, guides, CLI / format / JSON-RPC / library reference, measurements with provenance chips, status and limits; `pnpm build` offline.
Status: DONE(2026-11-08, 12 pages built).

### HAL-052 Rebuild the demo index with the final decoder
Deps: HAL-040. Size S.
Acceptance: the 1,285-ledger index rebuilt from cached lake objects (no network) with 0 unexplained pre-image mismatches; report and provenance in `fixtures/state/`.
Status: DONE(2026-11-08, 2,198,642 checks, 0 mismatches, 3 parallel-TTL stale pre-images as documented; 15 min 07 s wall; `fixtures/state/ingest-rebuild-1285.*`).

### HAL-053 Audit fix pass (2026-11-08)
Status: DONE(2026-11-08): zstd =0.13.4 (RUSTSEC-2026-0391), tip check re-run on a fresh 250-ledger index with the final decoder and the UI/docs relabelled, USDC holder table paged at 100 rows, partial chart title, favicons, DEMO.md Verify-all timing. Open: fork export predates the index rebuild (labelled, not re-exported); `fork-test/` crypto-bigint 0.5.5 advisory (upstream soroban-sdk pin, RISKS.md HAL-R20); npm audit not possible offline.

---

## Cross-project requests

* `dtc-kit` owner: confirm `reconciliation.status` semantics (`exact`/`mismatch`/`unreconciled`) and the view you need for entitlement (exact custody vs look-through) before HAL-015 freezes `lookThrough`.
* Programme docs: add `HoldersSnapshot` schema path and version to `docs/ARCHITECTURE.md` "Cross-project contracts"; add `deny`/licence listing to `docs/THIRD_PARTY.md` when HAL-035 lands.
* `sim-accuracy` (#6): past state is available as `hal_state::query::resolve` / `get_ledger_entries` (library) or `holders-at-ledger serve` JSON-RPC `getLedgerEntries {keys, ledger}`; see README "For other projects".
* `datalake-verifier` (#7): HAL verifies the header hash chain inside its window only; a signed lake manifest would anchor it (RISKS HAL-R19).
* Programme docs: `docs/THIRD_PARTY.md` needs stellar-xdr 28.0.0, zstd 0.13.3, ureq 2, redb 2.6, base64 0.22, soroban-sdk 29.0.1 (fork-test only).
* User: Google Cloud login or a Hubble export for HAL-010/011/036; sign-off on the claimable-balance policy (HAL-014).
