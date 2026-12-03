# token-invariants

> Part of the [Issuer Readiness Kit](../../README.md). Written for the standalone project: see [how to read paths](../README.md#reading-the-per-tool-documents).

Property/invariant packs for Stellar tokens, run with `proptest` against `soroban-sdk` testutils, and exportable as JSON packs for `dtc-kit/conformance`. Target standards: **SEP-41** (token interface and events), **SEP-57** (T-REX / RWA tokens) and the **OpenZeppelin** `stellar-contracts` fungible **allowlist/blocklist** extensions. Catalogue: **61 invariants, all checked by the harness** (2026-11-08). It also runs a **SEP-41 token behaviour census** over mainnet (read-only; `SPEC.md` section 11): which tokens' events replay to their storage, what event shapes they emit, how their declared interface deviates from SEP-41/SEP-57.

**Status: MVP (2026-11-08).** Property testing, not an audit, not a certification. Test subjects are **DEMO-ONLY**. No novelty claim: prior art in `PRIOR-ART.md`. Demo: `web/` (see `DEMO.md`); investor brief `PITCH.md`; publishing checklist `DEPLOY.md`; plan `MVP-PLAN.md`.

| Area | State (2026-11-08) |
|---|---|
| `sep41-core` (32) | Checked against the minimal subject, the Stellar Asset Contract (testutils) and OZ `stellar-tokens` 0.7.1 fungible, unchanged runner |
| `sep57-trex` (14) | Checked against OZ 0.7.1 RWA token + stub identity verifier and compliance (`crates/subject-oz`). Two OZ 0.7.1 deviations from the SEP-57 text reproduced and pinned by tests (forced_transfer recipient not verified; muxed id dropped); OZ 0.8.0 handles both per source reading (not run) |
| `oz-allowlist` (8), `oz-blocklist` (7) | Checked against OZ 0.7.1 wrappers; error codes 113/114 asserted; mint is not list-gated in OZ (IV-OZA-07 probe) |
| Planted bugs | 56 `bug-*` features (27 minimal subject, 29 OZ wrappers), each must trip a named invariant; they cover 55 of the 61 invariants (no planted bug for IV-EVT-06, -07, -08, -10, IV-S41-18, IV-T57-14: reasons in `TESTING.md` and the web catalogue): `fixtures/runs/mutants.json` |
| Tests | `fixtures/runs/tests.json`: 69 passed, 0 failed, 7 test binaries |
| Census | 45 tokens, recorded 2026-11-04, ledgers 65,173,046..65,293,974; fixtures + offline re-derivation |
| Demo app | `web/`: Vite + React + TS strict + Tailwind v4, static, data from `scripts/demo-data.sh` |
| Known gaps | `cargo audit`: RUSTSEC-2026-0387 (crypto-bigint, transitive via soroban test host, accepted for test-only code, RISKS INV-R18); the 256-case OZ run predates the last wrapper edit |
| Not done | `run` on testnet (INV-022 BLOCKED), fork runs (INV-023), OZ 0.8.0 / batch functions (INV-032), golden exports (INV-025), schema suite (INV-002), counterexample export (INV-014), `cargo deny` (INV-030), full-history replay (TIN-005 BLOCKED) |

## Versions

Rust 1.97.1; Stellar CLI 25.2.0; `soroban-sdk` **25** (resolved 25.3.2) because `stellar contract init` with CLI 25.2.0 writes `soroban-sdk = "25"`; SEP-41 v0.5.2; SEP-57 v0.4.0; OZ `stellar-contracts` v0.8.0 (sdk 28) is the reference for expected behaviour, `stellar-tokens` 0.7.1 (sdk ^25.3.0) is the tested dev-dependency of `crates/subject-oz` (INV-003 done; `stellar-governance` pinned =0.7.1). Exact commits in `SPEC.md` section 1. Subject decision (own minimal token vs OZ crate) in `SPEC.md` section 2.

## Read in this order

`SPEC.md` (normative, includes the catalogue; section 11 = census) -> `ARCHITECTURE.md` -> `TASKS.md` (INV-001..031 + TIN-001..010) -> `BUILD-PLAN.md` -> `TESTING.md` -> `RISKS.md` -> `PRIOR-ART.md` -> `SOURCES.md` -> `AGENTS.md`.

## Commands

```
cd projects/token-invariants           # rust-toolchain.toml pins 1.97.1 + wasm32v1-none
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                 # proptest + scenarios + spec/pack tests + OZ subjects
bash scripts/mutants.sh                # 56 planted bugs, each must trip its named invariant (`oz` / `min` to run one half)
bash scripts/record-tests.sh           # test run -> fixtures/runs/tests.json
bash scripts/demo-data.sh              # web/src/data from the recorded runs; then: cd web && pnpm build
bash scripts/check.sh                  # fmt + clippy + test + wasm build + census staleness + mutants

bash scripts/census.sh                 # census: capture mainnet (read-only) + analyze -> census/census.{json,md}
bash scripts/census.sh --offline       # re-derive the census from the committed fixtures only

cargo run -q -p sik-token-invariants-cli -- list --pack sep41-core
cargo run -q -p sik-token-invariants-cli -- export --pack sep41-core > /tmp/sep41-core.json
cargo run -q -p sik-token-invariants-cli -- validate /tmp/sep41-core.json
```

The first build compiles `soroban-env-host` and is slow (many minutes on 4 cores). Run it in the background and wait.

## Layout

```
crates/spec/         catalogue (61 invariants), pack export, scenarios/*.json   (no Soroban dependency)
crates/harness/      reference model, runner + Extension trait, list (listed.rs) and SEP-57 (rwa.rs) extensions, XDR event decoding, scenario interpreter
crates/subject-min/  minimal SEP-41 token + bug-* features + the smoke tests (tests/invariants.rs)
crates/subject-oz/   OZ stellar-tokens 0.7.1 wrappers (fungible, allowlist, blocklist, RWA) + stubs + bug-oz-* features
crates/cli/          bin `token-invariants`: list, export, validate, schema
crates/census/       bin `token-census`: enumerate, capture, analyze (stellar-xdr 28; no soroban-sdk)
census/              generated census.json + census.md (do not edit)
fixtures/census/     population.json, obs/<contract>.json, census.provenance.json (captured by script)
schemas/             invariant-pack.schema.json (JSON Schema 2020-12)
scripts/             check.sh, mutants.sh, census.sh, wasm-build.sh, capture-standards.sh, record-tests.sh, demo-data.sh
fixtures/runs/       recorded test and planted-bug runs (generated)
web/                 demo app (Vite + React + Tailwind v4, static)
examples/            reserved (INV-025)
```

## Export (summary; `SPEC.md` section 6 is normative)

`{ format: "sik.invariant-pack", formatVersion: "0.1.0", pack, specRefs[commits], actors[], tags[], invariants[], scenarios[], mapping: {scenarioPack: "unmapped"}, contentHash }`. Amounts are decimal strings. `mapping.scenarioPack` stays `unmapped` until dtc-kit publishes the schema (INV-015).

## Census run (2026-11-04, `census/census.md`)

Population 45: 17 contract tokens with >= 100 holders on Stellar Expert (74 pages of 200 read), 25 Hubble seed controls, 3 SAC rows (XLM, USDC, AQUA). 504 read-only HTTP requests; 94 data-lake ledgers (65,173,046..65,293,974); fixtures 1.3 MB with provenance.

| Finding (sample, not full history) | Count |
|---|---|
| Replay `consistent` (event deltas = storage deltas, per tx) | 14 (USDC 25 checks, SolvBTC/xSolvBTC 16 each, …) |
| Replay `drift` | 0 |
| `no-comparable-change` (XLM: no contract-holder balance change sampled; `G...` holders out of scope) | 1 |
| No SEP-41 event in the 7-day RPC window (`no-activity-in-sample`) | 30 (24 seed rows: the private-credit deals; 6 listed tokens: BLT, BNSUSDC, BNSEURC, three POOL) |
| Legacy `mint [admin, to]` shape (pre-CAP-67) | 5 (MERU, SVT, three `POOL` tokens; issuer not identified) |
| Wasm tokens declaring `transfer(to: Address)` instead of `MuxedAddress` | 33 of 42 |
| `to_muxed_id` seen (string memos on SAC transfers) | 3 (XLM, USDC, AQUA) |
| `decimals/name/symbol` fail on simulation | 1 (BLT: contract error #105) |
| `balance()` = storage entry at tip | 39 of 39 holders checked |

CPAL (`CAS3FL6T…`, wallet-backend#610) reconciled in this sample because only plain transfers were sampled; the silent-mint path (pool joins) was not hit. That is the sampling limit TIN-006 addresses, not evidence that CPAL is fixed.

## Verified on

2026-11-08 (MVP session), same machine, Rust 1.97.1, `soroban-sdk` 25.3.2, OZ `stellar-tokens` 0.7.1:

* `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean.
* `bash scripts/record-tests.sh`: 69 passed, 0 failed (186 s wall, warm cache).
* `MUTANTS_JSON=fixtures/runs/mutants.json bash scripts/mutants.sh`: see `fixtures/runs/mutants.json` (first full run of the earlier 48-bug matrix 44 of 48 because four RWA wrapper bugs were not planted by a failed scripted edit; fixed in the wrapper, rerun recorded; TESTING.md).
* OZ properties at `PROPTEST_CASES=256`: 18 tests passed in 7 m 44 s (run earlier the same day, before the wrapper `transfer_from`/`total_supply` overrides were added; the recorded run uses the default 24 cases).
* `cd web && pnpm build`: typecheck + static build pass offline.

Earlier (2026-11-03/04):

2026-11-03/04, Fedora (kernel 7.1.4), 4 cores shared with other build agents (load average 20-45), Rust 1.97.1, `soroban-sdk` 25.3.2, `stellar-xdr` 28.0.0 (census):

* `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings` clean (11 m 52 s).
* `bash scripts/check.sh` (2026-11-04, after a machine reboot, `CARGO_BUILD_JOBS=4 nice -n 10`) -> `check: ok`: fmt clean, clippy `-D warnings` clean, tests **46 passed, 0 failed** (spec 7, harness unit 6, harness `tests/sac.rs` 2, subject-min `tests/invariants.rs` 9 incl. 24 proptest cases, census unit 20, census fixtures 2; CLI has none), wasm release build ok, `census/census.json` reproduced from fixtures, mutant matrix **17/17 caught** (table in TESTING).
* Census: `token-census capture` + `analyze` as above; `analyze` reproduces `census/census.json` byte for byte (fixture test).
* Wasm (subject with clawback + TTL bumps): 23,255 bytes; `stellar contract info interface` not re-run.
* Not run: anything on testnet; OZ crates (INV-003); `cargo deny`; the census `capture` inside `check.sh` (network; last capture 2026-11-04 01:48 UTC).
* Earlier (2026-10-31): wasm release build 22,003 bytes; cold `cargo check` 12.5 min.
