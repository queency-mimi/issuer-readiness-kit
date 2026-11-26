# holders-at-ledger: TESTING

## Principles

1. **No network in default tests.** `cargo test --workspace` is offline once crates are cached. Live checks are `#[ignore]` tests (`-- --ignored`) and scripts that say "network" in their header.
2. **No login anywhere.** BigQuery is never touched; baselines in tests are CSV fixtures.
3. **Two implementations for anything that defines a hash.** The Rust canonicaliser and hasher are checked against `scripts/verify-snapshot.py`, which shares no code. Disagreement is a bug in SPEC or code, never "close enough".
4. **Tamper tests.** Every hashed member has a test that flips it and expects `E_HASH_MISMATCH` or `E_SCHEMA_VIOLATION`.
5. **Small real data over big synthetic data.** Real captures are tiny (<= 50 ledgers) with provenance; synthetic data is labelled synthetic in the file.
6. **Do not download large data.** Lake tests are capped (HAL-008 guard: <= 10 objects; HAL-009 slice: <= 50 ledgers). A ledger object is 100-170 KB compressed.

## Layers

| Layer | Where | What | Status at scaffold |
|---|---|---|---|
| Unit | each crate `#[cfg(test)]` | amounts, strkey vectors, asset parsing, canonical JSON, hashing, civil-time conversion, lake keys, bisection, look-through, reconciliation status rules | 39 tests passing (see README) |
| Schema | `crates/cli/tests/smoke.rs`, `fixtures/schema/` | example validates; schema rejects `exact` with an excluded class, numeric amounts, unknown members | 3 tests; fixture suite = HAL-002 |
| CLI | `crates/cli/tests/` | `verify` good/tampered, exit codes, `lake-url` | 4 tests |
| Cross-implementation | `scripts/verify-snapshot.py`, `scripts/gen-strkey-vectors.py` | independent hash + schema + StrKey vectors | example verified 2026-10-31 |
| Property | proptest (to add, HAL-003/013/015) | canonical idempotence; resolver fold equals reference model; look-through always sums to reserve | TODO |
| Replay (recorded) | `fixtures/lake/slice-*` | decode equals `stellar xdr decode` | HAL-009 |
| End-to-end offline | `fixtures/e2e/` | `snapshot` over a local lake mirror yields the expected hash | HAL-019 |
| State index (recorded) | `crates/state/tests/slice.rs` over `fixtures/lake/slice-001` (in-memory redb) | pre-image check = 0 mismatches, worker-count independence, history/lookup/baseline, untouched keys never "absent", hash chain + gap refusal, JSON-RPC shape, fork JSON shape | 7 tests (2026-11-04) |
| Batch snapshots (recorded) | `crates/state/tests/batch.rs` over `fixtures/lake/slice-001` | per-ledger event deltas equal direct scans; restricted scan; batch documents equal single-run documents (incl. provenance) for 3 assets x 3 ledgers x asserted/not; every document writable in canonical form (regression: `eventDelta: null`); per-item errors | 4 tests (2026-11-08, HAL-048) |
| CLI plan validation | `crates/cli/tests/smoke.rs` | `snapshot-batch` rejects a bad asset, an empty ledger list and invalid JSON before opening the index | 1 test (2026-11-08) |
| Third verifier (browser) | `web/test/verify.test.ts` (`pnpm test`, Node type stripping) | SPEC 4.3 vectors, canonical escaping/ordering, golden hash, all 49 `fixtures/explorer/` snapshots, one-stroop tamper, provenance not hashed | 7 tests (2026-11-08, HAL-050) |
| Explorer fixtures | `scripts/capture-explorer.sh` | every captured snapshot passes `holders-at-ledger verify` and `scripts/verify-snapshot.py` | 49 files (2026-11-08) |
| Fork load | `fork-test/` (separate workspace, soroban-sdk 29.0.1) | real pubnet fork loads; SAC balances of G and C holders equal HAL's | 1 test (2026-11-04) |
| Live comparison | `holders-at-ledger compare-tip` | index at its head vs mainnet RPC | `fixtures/state/tip-compare.json` (0 mismatches, re-run 2026-11-08) |
| Live (ignored) | `-- --ignored` | Stellar Expert, lake HEAD bisection, lake head | HAL-004/005/008 |
| Real golden | `fixtures/golden/` | recently issued asset, no-baseline mode, compared with Stellar Expert holders | HAL-026 |
| Determinism | `crates/cli/tests/determinism.rs` | two runs, different threads and cache state, identical bytes | HAL-029 |

## How to capture a fixture

1. Write or extend a script under `scripts/` that takes explicit ledger numbers and prints the URLs it hits.
2. The script writes `X.json` and `X.provenance.json` (format in `fixtures/README.md`): source URLs, capture time, ledger range, byte counts, what was not captured.
3. Read-only mainnet only; no keys; a new script that downloads more than ~10 MB needs a line in the ticket explaining why.
4. Commit nothing yourself (the user commits).

Existing capture: `bash scripts/capture-resolver-vectors.sh` (4 Stellar Expert GETs, 4 lake HEADs).

## Mutation-style checks to run when touching core logic

Before marking a ticket DONE, deliberately break the code in these ways and confirm a test fails (record the result in the ticket note): drop the `provenance` exclusion from the hash; sort holders by balance instead of address; treat an excluded class as included; use `<` instead of `<=` in the bisection; let the look-through leftover go to the last holder instead of the largest remainder.

## Running

```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 -I scripts/verify-snapshot.py examples/holders-snapshot.example.json
bash scripts/check.sh            # all of the above
cargo test --workspace -- --ignored   # live checks (network, read-only)
```
