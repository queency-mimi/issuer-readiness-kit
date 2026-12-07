# token-invariants

> Part of the [Issuer Readiness Kit](../../README.md). Written for the standalone project: see [how to read paths](../README.md#reading-the-per-tool-documents).

## Commands in this repository

Run from the repository root. Further down, the commands are as written for the standalone project; read their paths as the [docs index](../README.md#reading-the-per-tool-documents) explains.

```sh
cargo run -p sik-token-invariants-cli -- list --pack sep41-core
pnpm dtc:conformance run --pack fixtures/token-invariants/packs/token-invariants.pack.json
bash scripts/token-invariants/mutants.sh   # 56 planted bugs, each must trip its named invariant
bash scripts/token-invariants/census.sh --offline   # re-derive the mainnet census from fixtures
```

Property tests against `soroban-sdk` testutils, not an audit. Running them against the deployed demo token: see [`fixtures/testnet/`](../../fixtures/testnet/README.md).

Property/invariant packs for Stellar tokens, run with `proptest` against `soroban-sdk` testutils, and exportable as JSON packs for `dtc-kit/conformance`. Target standards: **SEP-41** (token interface and events), **SEP-57** (T-REX / RWA tokens) and the **OpenZeppelin** `stellar-contracts` fungible **allowlist/blocklist** extensions. Catalogue: **61 invariants, all checked by the harness** (2026-11-08). It also runs a **SEP-41 token behaviour census** over mainnet (read-only; [Specification](#specification-normative) section 11): which tokens' events replay to their storage, what event shapes they emit, how their declared interface deviates from SEP-41/SEP-57.

**Status: MVP (2026-11-08).** Property testing, not an audit, not a certification. Test subjects are **DEMO-ONLY**. No novelty claim: prior art in [Prior art](#prior-art). Demo: `web/` (see [Demo walkthrough](#demo-walkthrough)); publishing checklist [Deploy and publish checklist](#deploy-and-publish-checklist-later-phase).

| Area | State (2026-11-08) |
|---|---|
| `sep41-core` (32) | Checked against the minimal subject, the Stellar Asset Contract (testutils) and OZ `stellar-tokens` 0.7.1 fungible, unchanged runner |
| `sep57-trex` (14) | Checked against OZ 0.7.1 RWA token + stub identity verifier and compliance (`crates/subject-oz`). Two OZ 0.7.1 deviations from the SEP-57 text reproduced and pinned by tests (forced_transfer recipient not verified; muxed id dropped); OZ 0.8.0 handles both per source reading (not run) |
| `oz-allowlist` (8), `oz-blocklist` (7) | Checked against OZ 0.7.1 wrappers; error codes 113/114 asserted; mint is not list-gated in OZ (IV-OZA-07 probe) |
| Planted bugs | 56 `bug-*` features (27 minimal subject, 29 OZ wrappers), each must trip a named invariant; they cover 55 of the 61 invariants (no planted bug for IV-EVT-06, -07, -08, -10, IV-S41-18, IV-T57-14: reasons in [Testing](#testing) and the web catalogue): `fixtures/runs/mutants.json` |
| Tests | `fixtures/runs/tests.json`: 69 passed, 0 failed, 7 test binaries |
| Census | 45 tokens, recorded 2026-11-04, ledgers 65,173,046..65,293,974; fixtures + offline re-derivation |
| Demo app | `web/`: Vite + React + TS strict + Tailwind v4, static, data from `scripts/demo-data.sh` |
| Known gaps | `cargo audit`: RUSTSEC-2026-0387 (crypto-bigint, transitive via soroban test host, accepted for test-only code, RISKS INV-R18); the 256-case OZ run predates the last wrapper edit |
| Not done | fork runs (INV-023), OZ 0.8.0 / batch functions (INV-032), golden exports (INV-025), schema suite (INV-002), counterexample export (INV-014), `cargo deny` (INV-030), full-history replay (TIN-005 BLOCKED) |

## Versions

Rust 1.97.1; Stellar CLI 25.2.0; `soroban-sdk` **25** (resolved 25.3.2) because `stellar contract init` with CLI 25.2.0 writes `soroban-sdk = "25"`; SEP-41 v0.5.2; SEP-57 v0.4.0; OZ `stellar-contracts` v0.8.0 (sdk 28) is the reference for expected behaviour, `stellar-tokens` 0.7.1 (sdk ^25.3.0) is the tested dev-dependency of `crates/subject-oz` (INV-003 done; `stellar-governance` pinned =0.7.1). Exact commits in [Specification](#specification-normative) section 1. Subject decision (own minimal token vs OZ crate) in [Specification](#specification-normative) section 2.

## Read in this order

[Specification](#specification-normative) (normative, includes the catalogue; section 11 = census) -> [Architecture](#architecture) -> [Tasks](#tasks) (INV-001..031 + TIN-001..010) -> [Testing](#testing) -> [Risks](#risks) -> [Prior art](#prior-art) -> [Sources](#sources).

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

## Export (summary; [Specification](#specification-normative) section 6 is normative)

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

## Contents of this file

The project documents that were once separate files (SPEC, TASKS and the others) are the sections below: [Demo walkthrough](#demo-walkthrough) · [Specification (normative)](#specification-normative) · [Architecture](#architecture) · [Tasks](#tasks) · [Testing](#testing) · [Risks](#risks) · [Prior art](#prior-art) · [Sources](#sources) · [Deploy and publish checklist (later phase)](#deploy-and-publish-checklist-later-phase)


## Demo walkthrough

How to run the demo from a clean checkout, and a 3-5 minute investor walkthrough. Every number on screen comes from a recorded run in this repository (`fixtures/runs/*.json`, `census/census.json`); the app labels which.

### 1. Run it

Prerequisites: Node >= 22.18 with pnpm 10, and (only to regenerate data) Rust 1.97.1 via `rust-toolchain.toml`.

**Fast path (committed data, no Rust build, no network after install):**

```sh
cd projects/token-invariants/web
pnpm install --frozen-lockfile
pnpm build                      # tsc --noEmit + vite build -> dist/
pnpm preview                    # http://localhost:4173
```

**Full path (regenerate every number first):**

```sh
cd projects/token-invariants
bash scripts/record-tests.sh                                   # cargo test --workspace -> fixtures/runs/tests.json (~5 min warm, much longer cold)
MUTANTS_JSON=fixtures/runs/mutants.json bash scripts/mutants.sh  # 56 planted bugs, one build each (about 10 min warm, much longer cold, on 4 shared cores)
bash scripts/census.sh --offline                               # optional: re-derive census/census.json from committed mainnet fixtures
bash scripts/demo-data.sh                                      # -> web/src/data/*.json
cd web && pnpm install --frozen-lockfile && pnpm build && pnpm preview
```

The first Rust build compiles the Soroban host and takes many minutes on a small machine. Nothing in either path writes to any network; the census capture itself (`bash scripts/census.sh` without `--offline`) is a read-only mainnet job and is not needed for the demo.

Optional screenshot: `node scripts/screenshot.mjs out.png 1440 light '#/overview'` (needs Chrome).

### 2. Investor walkthrough (3-5 minutes)

**0:00 Overview (`#/overview`).** "Tokens on Stellar follow written standards: SEP-41 for any token, SEP-57 for regulated real-world assets, and OpenZeppelin's allowlist and blocklist extensions. This project turns those standards into executable checks." Point at the gate badges in the header: the test tokens are demo-only, nothing is audited, the census only reads mainnet.

**0:30 The signature figure.** "We planted 56 bugs in test tokens, covering 55 of the 61 rules. The harness reported every one of them, under the exact invariant it breaks." If asked about the other six: the catalogue says why for each (the host returns no events for a failed call, two are checker unit tests, two are guards that an earlier check pre-empts, one is defined by another rule). Point at the provenance chip: a fixture file from a recorded run, with the time. Mention that a bug counts only when the right invariant fires, not just any failure.

**1:00 What is checked today.** Four tiles: 61 of 61 invariants checked, 69 of 69 tests passing, 45 mainnet tokens in the census, 6 token implementations exercised. Each tile names its source file.

**1:30 Findings.** "Running the SEP-57 pack against OpenZeppelin's RWA token (version 0.7.1, the newest that matches the Stellar CLI template) reproduced two differences from the SEP-57 text: a forced transfer accepts a recipient that fails identity verification, and transfers to a muxed address lose their id. Reading OpenZeppelin 0.8.0's source, both are handled there; we have not run 0.8.0 yet." Then the two mainnet observations from the census: 33 of 42 Wasm tokens declare a transfer destination that cannot carry a muxed id, and 5 tokens emit the old mint event layout. Point out the "No outreach has been made" notice.

**2:15 Planted bugs (`#/mutants`).** Toggle Minimal token / OpenZeppelin. Read one row: the message under it is the harness's recorded output, naming the invariant, the step, and what was expected versus observed (for `bug-oz-rwa-forced-keeps-frozen`: the `tokens_unfrozen` event expected before the transfer is missing). "This is the property you are buying: a regression in a token's code is named, with the step that exposed it."

**2:45 Invariant catalogue (`#/catalogue`).** Click the sep57-trex pack card, expand IV-T57-05. Show the statement, the basis (observed in OpenZeppelin code because SEP-57 is silent), the source with version, and the planted bug that trips it. "Every rule says where it comes from; where the standard is silent we say so."

**3:15 Tokens under test (`#/subjects`).** Six implementations, each with its recorded tests. Expand the OpenZeppelin RWA card to show the test names, including the two that pin the 0.7.1 differences.

**3:45 Mainnet census (`#/census`).** "The same rules, applied to live tokens without writing anything: do a token's events replay to its stored balances?" Charts (with a Table switch), then the token table sorted by holders. Read the limits at the bottom aloud: sampled ledgers, not full history; consistent means "no mismatch in the sample".

**4:30 Reproduce (`#/reproduce`).** Five commands regenerate everything on screen. Close on what is not built: running a pack against a deployed testnet token (INV-022) and a mainnet fork (INV-023), both shown as not yet available on the overview.

### 3. If something goes wrong

- `pnpm build` fails on missing `src/data/*.json`: run `bash scripts/demo-data.sh` (needs the Rust CLI build) or restore the committed files.
- Figures look stale: the chips show the recording time; rerun the full path.
- Do not edit `web/src/data/*.json` by hand. They are generated.

## Specification (normative)

Status: MVP (2026-11-08), export format 0.1.0, pack content version 0.2.0. All 61 catalogue invariants are checked by the harness. MUST / SHOULD per RFC 2119. Fact tags: [P] primary source read by the scaffold agent on the stated date, [S] secondary, [V] vendor, [I] inference, [E] estimate, [U] unverified (spike ticket named). Evidence is in [Sources](#sources).

### 0. What this is, and is not

`token-invariants` is a catalogue of **properties that a Stellar token must satisfy**, a **proptest harness** that checks them against a token running in `soroban-sdk` testutils, and an **export format** that carries the catalogue and curated scenarios to other tools (dtc-kit/conformance). Target standards: SEP-41 (token interface and events), SEP-57 (T-REX / RWA tokens), and the OpenZeppelin `stellar-contracts` fungible allowlist and blocklist extensions.

It is a test library, not a harness product: it deliberately does **not** reimplement fuzzing, mutation testing or fork testing (SDF docs teach cargo-fuzz and cargo-mutants; Breakwater, Soroban-Fuzzer, soro-mutants exist: PRIOR-ART). The contribution is the standards-derived invariant packs and their portable export.

Not in scope: the runner for `ScenarioPack` (owned by `dtc-kit/conformance`), formal verification, gas/budget measurement, upgradeability, access-control design review, anything on mainnet (G-VALUE), anything claiming privacy (G-ZK).

### 1. Versions pinned (checked 2026-10-31)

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

### 2. Test subject decision

The scaffold's smoke-test subject is a **minimal SEP-41 token written in this project** (`crates/subject-min`, from the SEP-41 text, no third-party code), not the OZ crate. Reasons:

1. **Version coupling.** OZ v0.8.0 (current) needs `soroban-sdk` 28; the pinned CLI scaffolds 25. OZ v0.7.0 declares `soroban-sdk` 25.3.0 (same line; that it builds with our pin is not yet verified: INV-003) but it is two minor releases behind [P]. Pinning the test project to an old OZ to avoid the mismatch would test a version nobody will deploy.
2. **OZ ships building blocks, not a deployable token.** `stellar-tokens` provides traits (`FungibleToken`, `FungibleBurnable`, `FungibleAllowList`, `RWAToken`) and storage helpers; a contract wrapper still has to be written, and the RWA token additionally needs deployed identity-verifier, compliance and claim-topics contracts. That is a test-fixture project of its own (INV-016, INV-019).
3. **Planted bugs.** Proving that invariants can fail needs a subject we can break deliberately (`bug-*` cargo features, INV-006). That needs source we own.
4. **Speed and stability.** The smoke test must compile and run quickly and not move when an external API moves.

**INV-003 result (2026-11-08) [P, run locally].** crates.io dependency data: `stellar-tokens` 0.7.0 and 0.7.1 declare `soroban-sdk ^25.3.0`; 0.7.2 and 0.7.3 declare `^26.1.0`; 0.8.0 declares `28.0.0`. A workspace crate (`crates/subject-oz`) with `stellar-tokens = "=0.7.1"`, `stellar-macros = "=0.7.1"`, `stellar-contract-utils = "=0.7.1"` resolves against our `soroban-sdk` 25.3.2 and `cargo check` passes on Rust 1.97.1 with no second `soroban-env-host` in `Cargo.lock` (only 4 new packages). One trap: `stellar-governance ^0.7.1` (a transitive dependency of `stellar-tokens` 0.7.1) resolves to 0.7.3, which pulls `soroban-sdk` 26 and a second host stack; pinning `stellar-governance = "=0.7.1"` avoids it. Decision: OZ subjects use 0.7.1 (newest OZ on our SDK line); 0.8.0 is read as source for comparison only. The list logic of 0.7.1 and 0.8.0 is identical apart from 0.8.0's `MintOverrides` pass-through (diffed 2026-11-08); the RWA module differs (below, section 4 notes).

OZ is added as a **second subject** in later tickets: allowlist/blocklist (INV-016, INV-017) and RWA (INV-019) as dev-dependencies, pinned to an OZ release whose `soroban-sdk` line equals ours, after INV-003 (spike) confirms they build together. The licence is not the blocker: OZ is MIT (permissive, G-LICENCE satisfied with attribution) [P: repo licence].

### 3. Model of a conforming token

The harness keeps a reference model (`crates/harness/src/model.rs`) of balances, allowances and supply for four fungible actors (`alice`, `bob`, `carol`, `spender`) plus an `admin`. After each action the model predicts success or failure and the new state; the runner executes the action on the token, then compares (1) the outcome, (2) events, (3) every balance and allowance, (4) event replay and (5) supply. A mismatch is reported as a `Violation { invariant, step, detail }`.

Actions today: `Mint`, `Transfer`, `TransferMuxed`, `Approve`, `TransferFrom`, `Burn`, `BurnFrom`, `Clawback`, `Advance` (SEP-41 runner), plus list-management actions (`listed.rs`) and SEP-57 control and fixture actions (`rwa.rs`) through the `Extension` trait.

**Subject adapter (`Sut`).** SEP-41 calls go through `soroban_sdk::token::TokenClient` (works for any SEP-41 contract). Two non-standard operations are supplied as closures: `mint(env, contract, to, amount) -> bool` and optional `total_supply(env, contract) -> i128` (IV-S41-20 is only checked if it is provided). A subject crate depends on the harness as a dev-dependency and runs `run_actions` inside a proptest, exactly as `crates/subject-min/tests/invariants.rs` does.

**Determinism.** proptest is deterministic per seed; failing seeds persist under `proptest-regressions/` (commit them). Every `Violation` message contains the action, step number and observed vs expected values so a failure can be turned into a curated scenario (INV-014).

### 4. Invariant catalogue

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

### 5. Standards reference (events and functions the invariants rely on)

#### 5.1 SEP-41 v0.5.2 [P]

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

#### 5.2 SEP-57 v0.4.0 (`RWAToken`, extends SEP-41) [P]

Functions beyond SEP-41: `total_supply`, `forced_transfer(from,to,amount,operator)`, `mint(to,amount,operator)`, `burn(user_address,amount,operator)`, `recover_balance(old,new,operator) -> bool`, `set_address_frozen(user,freeze,operator)`, `freeze_partial_tokens`, `unfreeze_partial_tokens`, `is_frozen`, `get_frozen_tokens`, `version`, `onchain_id`, `set_compliance`, `set_identity_verifier`, `compliance`, `identity_verifier`, `pause(caller)`, `unpause(caller)`.

Events: `transfer` (`from`,`to` topics; `amount`; plus `MuxedTransfer` with `to_muxed_id` since v0.4.0), `mint` (`to`; `amount`), `burn` (`from`; `amount`), `recovery_success` (`old_account`,`new_account` topics), `address_frozen` (`user_address`, `is_frozen` topics), `tokens_frozen` and `tokens_unfrozen` (`user_address` topic; `amount`), `compliance_set`, `identity_verifier_set` (address topic). Compliance hooks `transferred`, `created`, `destroyed` run after balance changes and reject by panicking, which reverts the operation atomically (changelog v0.3.0).

The SEP text has a copy-paste slip: the doc comments of `pause` say "Returns true if the contract is paused" [P: sep-0057.md]. Treat `pause`/`unpause` as state-changing.

#### 5.3 OpenZeppelin `stellar-contracts` v0.8.0 [P]

`FungibleToken` (`balance`, `allowance`, `transfer`, `transfer_from`, `approve`, `decimals`, `name`, `symbol`), `FungibleBurnable` (`burn`, `burn_from`), `FungibleTotalSupply` (`total_supply`), `FungibleAllowList` (`allowed`, `allow_user(user, operator)`, `disallow_user`; events `user_allowed`, `user_disallowed`), `FungibleBlockList` (`blocked`, `block_user`, `unblock_user`; events `user_blocked`, `user_unblocked`), `RWAToken` (SEP-57 plus `batch_*` variants). Errors: `InsufficientBalance=100`, `InsufficientAllowance=101`, `InvalidLiveUntilLedger=102`, `LessThanZero=103`, `MathOverflow=104`, `UserNotAllowed=113`, `UserBlocked=114`. Allowlist semantics: `transfer`/`transfer_from` require both `from` and `to` allowed (spender not required); `approve` requires the owner; `burn`/`burn_from` require `from`. Blocklist is the mirror.

### 6. Export format (`schemas/invariant-pack.schema.json`)

JSON Schema 2020-12, `$id` `urn:sik:token-invariants:schema:invariant-pack:0.1.0`. One document per pack (`sep41-core`, `sep57-trex`, `oz-allowlist`, `oz-blocklist`):

* `format` = `sik.invariant-pack`, `formatVersion` = `0.1.0`.
* `pack {id, title, version}`; `specRefs[]` = the standards and the exact commits the invariants were derived from; `actors[]` = alias names a runner binds to funded accounts; `tags[]`.
* `invariants[]` = `{id, title, statement, basis, level, status, source, kind: "property", scenarios[]}`.
* `scenarios[]` = deterministic cases `{id, invariant, title, tags, steps[], assert}`; a step is `{op, args, expect: {ok, events?}}` with `op` in `mint|transfer|approve|transfer_from|burn|burn_from`; `args` values are **strings** (actor aliases or decimal amounts: i128 does not survive JSON numbers); `expect.events[]` is `{topics: [symbol, alias...], data: "<amount>"}`; `assert` has `balances`, `allowances`, `totalSupply`.
* `mapping.scenarioPack = "packages/scenario-pack/schema/scenario-pack.schema.json"`.
* `contentHash` = `sha256:` + hex of the SHA-256 of the compact JSON of the document without `contentHash` (keys sorted; keys are ASCII and values contain no floats, so this equals RFC 8785).

Scenarios shipped at scaffold: seven for `sep41-core` (SC-S41-01..07); they are executed against the minimal subject by `harness::scenario` in the smoke test, which is what makes the export a tested artefact rather than a document.

#### 6.1 Relationship to `ScenarioPack` (the kit's shared format)

`token-invariants export-scenarios` writes all 61 invariants as one `ScenarioPack` (format owned by `packages/scenario-pack`): `packId "token-invariants"`, `idPrefix "TI"`, one scenario per invariant with ids `TI-001..TI-061` in catalogue order. The committed copy is `fixtures/token-invariants/packs/token-invariants.pack.json`; a test fails if it is stale. Scenarios carry no profile rows and no trust tag: they state SEP and OpenZeppelin behaviour, not DTC requirements. The dtc-kit runner loads the pack (`pnpm dtc:conformance run --pack <file>`) and reports each scenario as running in the Rust harness, because it cannot execute them itself.

### 7. CLI

```
token-invariants list [--pack <id>] [--format table|md]
token-invariants export --pack <id>          # JSON to stdout
token-invariants validate <file>             # parses, contentHash, known ids
token-invariants schema
token-invariants run --pack sep41-core|sep57-trex --contract <C...> --registry <C...>   # testnet only (INV-022)
```

Exit codes: 0 ok; 1 error, a failed invariant or a run that stopped early. Only `run` signs or sends transactions, on testnet only.

#### 7.1 `run`: a deployed token on testnet (INV-022)

Runs one scripted sequence over Soroban RPC against a SEP-57 token whose operator you hold (`TOKEN_INVARIANTS_OPERATOR_SECRET`) and whose identity verifier offers `set_verified(account, bool)` and `set_recovery(old, new)`. Actor keys are generated at run time and kept in memory. `scripts/token-invariants/live-demo.sh` runs it against the shared demo token and writes `fixtures/testnet/token-invariants-run.json`.

Limits:

* One fixed sequence, not property-based; each successful action is a transaction (about 40, a few minutes).
* A failing call is rejected at simulation, so IV-EVT-06 is not observable.
* Other holders cannot be enumerated: supply is checked as a change from the start.
* `sep57-trex` and `sep41-core` only. IV-T57-10 needs a compliance contract that can be made to reject.
* Cleanup unpauses, burns what the run minted, unfreezes and unverifies its accounts. They remain in the event history with zero balance. A killed run leaves that to the operator.
* An event that has the wrong shape is a failure and the run continues; a wrong outcome or state stops it, and everything not proven is reported `not-checked`.

### 8. Harness requirements for new subjects

1. Register the contract in an `Env` with `mock_all_auths()` (the harness does this in `Sut::new`).
2. Provide `mint` (and `total_supply` if exposed).
3. Run `run_actions` inside `proptest!` with `strategies::sequence()`; keep `cases` small (24 in the smoke test) because each case deploys a contract.
4. A subject that is a SEP-57 or list-managed token supplies its extra calls through `listed::ListCalls` / `rwa::RwaCalls` and runs `run_with(&sut, &ext, &steps)` with `listed::ListExt` / `rwa::RwaExt` (the `Extension` trait, INV-007); the SEP-41 checks run unchanged after every step. Identity/compliance fixtures come from the subject crate.
5. Never commit private keys; actors are generated (`Address::generate`) (G-SECRETS).

### 9. Out of scope and non-goals

A fuzzer, a mutation tool, a fork-testing tool, budget/CPU measurement, a UI, a deployed service, mainnet or testnet writes in the scaffold, formal proofs, a new token standard, DTCC requirement claims (G-DTCC), privacy claims (G-ZK).

### 10. Open items

| Item | Ticket |
|---|---|
| ~~Do OZ `stellar-tokens` 0.7.0 and soroban-sdk 25.3.2 build together?~~ Yes for 0.7.1 with `stellar-governance` pinned (section 2) | INV-003 done |
| `ScenarioPack` schema from dtc-kit | INV-015 |
| ~~Behaviour of zero-amount operations and self-transfer on OZ~~ agrees with subject and SAC | INV-009 done |
| Allowance expiry modelling (temporary-storage TTL vs `live_until_ledger`) | INV-010 |
| ~~Whether SEP-57 identity/compliance can be stubbed minimally~~ yes, `crates/subject-oz/src/stubs.rs` | INV-019 done |
| Behaviour of OZ batch functions under the invariants (needs OZ 0.8.0, i.e. soroban-sdk 28) | INV-020 (batch part open) |
| Testnet and fork runs against deployed tokens | INV-022, INV-023 |

### 11. SEP-41 token behaviour census (A3; added 2026-11-03)

Crate `crates/census` (`sik-token-invariants-census`, bin `token-census`). Read-only. It does **not** link `soroban-sdk`; it uses `stellar-xdr = "=28.0.0"` (the XDR line of soroban-env 28/29, which decodes protocol-29 mainnet meta; checked 2026-11-03 [P: `soroban-env-common-29.0.2/Cargo.toml`]). The census applies a subset of the `sep41-core` catalogue to mainnet data; it does not run the proptest packs against deployed tokens (that needs a fork, INV-023).

#### 11.1 Commands

```
bash scripts/census.sh              # capture (network, read-only) + analyze
bash scripts/census.sh --offline    # analyze committed fixtures only
token-census enumerate [capture flags]       # population.json only
token-census capture   [--min-holders 100] [--sac-baseline 3] [--no-hubble-seed] [--sample-ledgers 6]
                       [--trailing-window 30] [--max-txs 40] [--tip-holders 3] [--rpc URL] [--limit N]
token-census analyze   [--fixtures fixtures/census] [--out census]
```

`analyze` is a pure function of `fixtures/census/population.json` + `fixtures/census/obs/*.json`: no clock, rows sorted, so its output is byte-identical on re-run (`scripts/check.sh` fails if `census/census.json` is stale).

#### 11.2 Population

1. Stellar Expert public API `GET /explorer/public/asset?sort=trustlines&order=desc&limit=200`, paged; a record whose `asset` is a 56-char `C…` strkey is a contract token; included when `trustlines.total >= N`. **N = 100** by default. Paging stops when a whole page is below N/2 (the sort is not strictly monotonic, observed 2026-11-03) or after 100 pages.
2. Hubble seed `stellar/stellar-dbt-public/master/seeds/contract_token_balance_sources.csv` (raw GitHub GET): every row is added as a control (origin `hubble-seed`), whatever its holder count.
3. SAC baseline: the first `--sac-baseline` (3) classic assets on the same pages that carry a `contract` field; their SEP-11 asset string is recorded (`native` or `CODE:ISSUER`).

#### 11.3 Observation file (`fixtures/census/obs/<contract>.json`, format `sik.census-observation` 0.1.0)

`{format, formatVersion, token{contract, holdersReported, code, origin[], sacAsset}, provenance{capturedAt, tool, rpcUrl, datalakeUrl, networkPassphrase, rpcOldestLedger, rpcLatestLedger, ledgersRead[], txsTruncated, notes[]}, executable{kind: wasm|stellar-asset|missing|external-ref|error, wasmHash, wasmSize, specXdr (base64 contractspecv0), meta[[k,v]] (contractmetav0), error}, decimals|name|symbol: SimResult, rpcEvents[RawEvent], txs[TxObs], tip[TipObs]}`.

* `SimResult {ok, retvalXdr, error, latestLedger}` from `simulateTransaction` with an unsigned envelope whose source is the all-zero ed25519 key (no account, no signature, never submitted).
* `RawEvent {ledger, txHash, topicsXdr[], dataXdr, inSuccessfulCall}`.
* `TxObs {ledger, closeTime, txHash, events[RawEvent], changes[{keyXdr, preXdr|null, postXdr|null}]}`: successful transactions that emitted an event from the token or changed one of its entries; changes are the token's contract-data entries (instance entry excluded) and, for SAC rows, trustlines of the asset; collapsed per transaction to first pre / last post; no-op pairs dropped.
* `TipObs {holder, balance: SimResult, keyXdr, entryXdr|null, entryLastModified, latestLedger}`.

All chain values stay base64 XDR; the analysis decodes them.

#### 11.4 Capture method

1. `getHealth` -> RPC window `[oldest, latest]`.
2. Per token: `getLedgerEntries` for the instance (executable) and, for Wasm, the code entry; custom sections `contractspecv0` / `contractmetav0` parsed by a hand-written Wasm reader. `simulateTransaction` of `decimals`, `name`, `symbol`.
3. `getEvents` (contract filter, limit 50) twice: from `oldest+10` and from `latest-3000`. Duplicates removed.
4. Sample ledgers: up to `--sample-ledgers` (6) ledgers spread evenly over the ledgers of the SEP-41-named events in the sample (else 3 over any events).
5. Data lake (`https://aws-public-blockchain.s3.us-east-2.amazonaws.com/v1.1/stellar/ledgers/pubnet`, 1 ledger per object, 64,000 per partition, zstd XDR `LedgerCloseMetaBatch`): the union of all sample ledgers plus a trailing window of `--trailing-window` (30) ledgers ending at the newest exported ledger. Raw objects cached under `.cache/census/`.
6. Per token, at most `--max-txs` (40) transactions kept (spread across ledgers; the drop count is recorded).
7. Tip: up to `--tip-holders` (3) holders whose balance entry the sample touched: `getLedgerEntries` on that key and `simulateTransaction balance(holder)`.

Pacing: RPC 2 req/s, Stellar Expert 1 per 2 s (pages cached under `.cache/census/`; on persistent failure paging stops and the note is recorded in `population.sources`), raw GitHub 1 per 2 s, data lake 4 req/s; retries with back-off on 429/5xx.

#### 11.5 Analysis (per token)

* **Event shapes.** Each event's `name [topic shapes] -> data shape` is counted. SEP-41-named events are classified: `conforming`, `conforming-extra-topics` (allowed since v0.5.2; the SAC's 4th topic), `legacy-admin-topic` (`mint`/`clawback` with an address topic before the holder [I: pre-CAP-67 shape]), `deviation:<reason>` (defined address topics missing or data not `i128`/`{amount}`/approve `[i128,u32]`/`{amount,live_until_ledger}`). `to_muxed_id` value types, `to_muxed_id = 0`, muxed (`M…`) topics and `B…`/`L…` counterparties are counted.
* **Replay drift (IV-EVT-07, INV-024)** — `drift::reconcile`: per transaction and holder, the delta implied by the token's own events vs. the delta of the holder's balance entry. Balance entries are recognised as contract data with key `Vec[Symbol(S), .., Address, ..]` (exactly one address) and value `i128|u128|i64|u64` or a map with an `amount`/`balance` number, or (SAC rows) trustlines of the asset. Layout choice: `Balance` (case-insensitive) if present, else the candidate with the most matches. Out of scope: native-XLM `G…` holders and the SAC issuer. Verdict: `consistent` (>=1 comparison, no mismatch), `drift`, `layout-unknown`, `no-comparable-change`, `no-activity-in-sample`.
* **Interface** — `contractspecv0` vs SEP-41 v0.5.2 signatures (missing functions, type deviations, parameter-name differences, `transfer.to` type) and SEP-57 v0.4.0 (claimed when >= 3 of its distinctive functions are declared; then missing functions and arity deviations). SAC rows: host-implemented, not checked.
* **Metadata** — `decimals()` is `u32`, `name()`/`symbol()` are non-empty `String`s; `decimals > 18` is flagged as project policy (SEP-41 sets no bound).
* **Tip** — `balance(holder)` equals the amount decoded from the holder's entry at the tip.
* **Invariants observed** — `IV-EVT-01/03/04` (shape of observed transfer/mint/burn events; legacy shapes count as fail), `IV-EVT-07` (replay verdict), `IV-S41-03` (no negative stored balance): `pass | fail | not-observed`.
* **Hubble seed suggestion** — for `drift` rows with a known contract-data layout: `contract_id, balance_key_symbol, holder_key_index, amount_value_type` (the seed's parser columns). Dates, metadata and reason are left to a human.

#### 11.6 Output (`census/census.json`, format `sik.token-census` 0.1.0; `census/census.md`)

`{format, formatVersion, population{capturedAt, minHolders, sources[], tokens}, capture{capturedFrom, capturedTo, rpcUrls[], datalakeUrl, rpcLedgerRange, ledgersRead, ledgerMin, ledgerMax}, summary{tokens, byReplayVerdict, byEventShapeVerdict, drift[], mapShapedEvents[], legacyOrDeviatingShapes[], transferToIsAddress[], missingSep41Functions[], sep57Claimed[], toMuxedIdSeen[], zeroMuxedIdSeen[], metadataIssues[], tipDifferences[]}, tokens[Row], limits[]}`.

`Row = {contract, code, origin[], holdersReported, executable, wasmHash, sdkVersion, metadata{decimals, name, symbol, issues[]}, interface{functionsDeclared, sep41Missing[], sep41TypeDeviations[], sep41ParamNameDifferences[], transferToType, hasTotalSupply, hasMint, hasClawback, sep57Markers[], sep57Claimed, sep57Missing[], sep57ArityDeviations[]}|null, interfaceNote, events{rpcEventsSampled, ledgerEventsSampled, shapes{}, classes{}, dataFormats{}, toMuxedIdTypes{}, zeroMuxedId, muxedAddressTopics, nonHolderCounterparties{}, customEventNames[]}, reconciliation{candidateLayouts{}, chosenLayouts[], txsInSample, txsWithSep41Events, txsCompared, holderChecks, matches, mismatchCount, mismatches[{ledger, txHash, holder, eventDelta, storageDelta}] (first 20), silentStorageChanges, createdInSample, createdReconstructed, outOfScopeHolderDeltas, undecodableSep41Events}, tip{checked, matches, differences[]}, replayVerdict, eventShapeVerdict, invariantsObserved{}, hubbleSeedSuggestion|null, notes[]}`. Amounts in mismatches are decimal strings.

#### 11.7 Limits (also printed in every census)

See `report::LIMITS`: population depends on Stellar Expert; sampled ledgers, not full history; ledgers chosen from the token's own events; inferred storage layout; native XLM out of scope; declared interface only; tip reads can race; not an audit.

#### 11.8 Coordination with holders-at-ledger (#9)

The census needs only per-transaction pre/post entries, so it does not depend on #9. Absolute `balance()` at a past ledger L for every holder would need #9's state-at-ledger service; requested under "Cross-project requests" in [Tasks](#tasks) (TIN-C01), not imported (ADR-0002: file interfaces only).

## Architecture

Read [Specification](#specification-normative) first. Normative behaviour lives there; this file explains module boundaries and decisions.

### Workspace layout

Own Cargo workspace (ADR-0002), toolchain `rust-toolchain.toml` = 1.97.1 with `wasm32v1-none`.

```
crates/
  spec/         sik-token-invariants-spec          pure data: catalogue, pack export, scenario JSON (no Soroban dependency)
  harness/      sik-token-invariants-harness       model, runner, event decoding, scenario interpreter (soroban-sdk testutils + proptest)
  subject-min/  sik-token-invariants-subject-min   minimal SEP-41 token (contract, cdylib+lib) with bug-* features; owns the smoke tests
  cli/          sik-token-invariants-cli           bin `token-invariants`: list, export, validate, schema
  census/       sik-token-invariants-census        bin `token-census`: mainnet SEP-41 census (A3), read-only; stellar-xdr 28, no soroban-sdk
schemas/        invariant-pack.schema.json         JSON Schema 2020-12 of the export
```

Later crates (tickets): `subject-oz-fungible`, `subject-oz-allowlist`, `subject-oz-blocklist`, `subject-oz-rwa` (INV-016..019), each depending on the harness as a dev-dependency.

### Dependency graph

```
spec  <---- harness           (harness reads scenario JSON from spec; no cycle)
  ^           ^
  |           |  (dev-dependency)
  |        subject-*  (contracts + tests)
  |
 cli  (spec only; never links soroban)
```

* `spec` has no Soroban types so a non-Rust consumer, or the CLI, never compiles `soroban-env-host`. This keeps `token-invariants list/export/validate` fast to build.
* `harness` is generic: it knows SEP-41 through `soroban_sdk::token::TokenClient`; it does not link any token implementation. A subject crate links the harness, not the reverse, so the harness never grows a dependency on a particular token and mutants (cargo features) live with the subject.
* `subject-*` crates are the only place that contains contracts. Each runs the harness in `tests/`.

### Data flow

```
 catalogue.rs (ids, statements, basis, status) ──► SPEC table (checked by test)
        │                                          
        ├──► pack::export ──► invariant-pack JSON ──► dtc-kit adapter (external, INV-015)
        │         ▲
        │         └── scenarios/*.json ──► harness::scenario (executes them: proves they are real)
        ▼
 harness::run_actions(sut, actions)
     model.predict(a)  ─┐
     TokenClient call  ─┼─► compare outcome, events (decoded XDR), balances, allowances,
     decode_last(events)┘    event replay, supply ──► Ok | Violation{invariant, step, detail}
```

### Decisions

**D1. Reference model plus real execution.** Properties are checked by comparing a token's behaviour with a small model, not by re-deriving expectations from the token under test. A bug that is consistent with itself (e.g. burns one unit on every transfer and reports it everywhere) is still caught because the model is independent.

**D2. Events are decoded from XDR and compared structurally**, in both the single-value/vec and map formats (SEP-41 v0.5.0). The replay check (IV-EVT-07) folds what the token actually emitted, not what the model expected, so it can detect events that disagree with state (the "drift" idea from the programme's P015 screen).

**D3. The catalogue is data, mirrored in SPEC.** `catalogue.rs` is the source; [Specification](#specification-normative) carries the human table; a unit test fails if the id sets differ. Export is generated from the same data, so the three cannot disagree on ids.

**D4. `status` is honest.** `implemented` means a harness check exists and a test exercises it (and, from INV-006, a mutant is caught by it). Everything else is `planned`.

**D5. We do not define a runner.** The export carries scenarios and properties; execution semantics beyond the in-repo interpreter belong to dtc-kit/conformance (`docs/ARCHITECTURE.md`). The in-repo interpreter exists to test the export, and says so.

**D6. Own minimal subject first, OZ second.** Rationale in SPEC section 2 (version coupling, no deployable OZ token, mutants need owned source, speed).

**D7. Strings for amounts everywhere in JSON.** i128 does not fit a JSON number.

**D8. Hash definition kept simple.** `contentHash` = SHA-256 of compact JSON with sorted keys; valid because keys are ASCII and the format has no floats; a cross-language check is INV-026.

**D9. Auth is mocked (`mock_all_auths`) in the model-checking loop**, with explicit auth assertions as a separate invariant (IV-S41-17, INV-008) so that auth checking does not mask logic bugs and vice versa.

**D10. No network in tests, no keys, no deployment.** Everything runs in `soroban-sdk` testutils. The one exception is `crates/token-invariants-live` (`run`, INV-022): it talks to testnet RPC and is not part of any test; its recorded report is checked offline. Fork runs are INV-023.

### Interfaces other projects may rely on

* `schemas/invariant-pack.schema.json` and the export documents (format `sik.invariant-pack` 0.1.0). Consumers pin `formatVersion`.
* The CLI (`list`, `export`, `validate`, `schema`).
* Nothing else; no Rust API is promised across projects.

### Census (A3, added 2026-11-03)

```
 Stellar Expert assets ─┐
 Hubble seed CSV ───────┼─► population.json
 SAC baseline ──────────┘        │
                                 ▼
 stellar-rpc (read methods) ─► per token: executable/spec, decimals/name/symbol (simulate),
                                getEvents sample ──► sample ledgers
 Galexie data lake ──────────► LedgerCloseMeta (sample ∪ trailing window)
                                ──► per token TxObs {events, contract-data/trustline changes}
 stellar-rpc ────────────────► tip: balance() vs entry for sampled holders
                                 │
                       fixtures/census/obs/<C>.json   (raw XDR, provenance)
                                 │  analyze (offline, pure)
                                 ▼
   events::decode ─ shapes/classes/muxed      drift::reconcile ─ per-tx event Δ vs storage Δ
   interface::check ─ SEP-41/57 spec          metadata, tip
                                 ▼
                    census/census.json + census/census.md
```

**D11. Separate crate, own XDR line.** The census reads protocol-29 meta, so it pins `stellar-xdr =28.0.0` (soroban-env 28/29's line) rather than the `soroban-sdk` 25 test pin; two XDR majors coexist in `Cargo.lock`. It never links `soroban-sdk`, so the census binary builds without `soroban-env-host`.

**D12. Capture and analysis are split by a file format.** Network code writes observation files with raw XDR; analysis is offline and deterministic, so tests run on committed fixtures and the published census can be re-derived by anyone from the fixtures.

**D13. Per-transaction reconciliation instead of full replay.** Comparing each transaction's event deltas with its own pre/post entries needs no history, so a bounded sample suffices. Full replay to ledger L needs past state (holders-at-ledger, TIN-005).

**D14. The drift detector lives in the census crate**, not the harness (INV-024's suggested home), because it works on mainnet XDR, not `soroban-sdk` testutils; the harness keeps IV-EVT-07 for in-test replay.

## Tasks

Statuses: `TODO`, `IN-PROGRESS(date)`, `DONE(date, note)`, `BLOCKED(reason or gate)`. Pick the lowest-numbered `TODO` whose dependencies are `DONE` (docs/AGENT_GUIDE.md). Sizes `[E]`: S = half a day, M = 1 day, L = 2 days. "Check" = `bash scripts/check.sh` (fmt, clippy `-D warnings`, test). Catalogue ids (`IV-...`) are defined in [Specification](#specification-normative) section 4 and `crates/spec/src/catalogue.rs`; flipping an invariant to `Status::Implemented` in code requires a passing test and the SPEC table row updated in the same change (`spec_md_lists_exactly_the_catalogue` enforces ids, `token-invariants list --format md` regenerates rows).

**2026-11-08 audit fixes:** 8 more planted bugs (56 total, 55 of 61 invariants targeted; the 6 without a bug are explained in TESTING.md and the web catalogue, not hidden); doc claims "one bug per rule" removed; web: favicon, census page blank scroll area, Subjects table scroll; census crate moved to ruzstd 0.9.1 (RUSTSEC-2026-0344); all 56 `bug-*` builds pass clippy `-D warnings` (now in check.sh). Still open: crypto-bigint advisory (transitive, INV-R18), 256-case OZ run not repeated after the last wrapper edit.

**2026-11-08 session (MVP):** INV-003, 007, 009, 016-021 done; all 61 invariants implemented; 48 planted bugs (since 56); web demo app (INV-033) and MVP docs added. Remaining TODO: INV-002, 014, 023, 025-031, 032, TIN-004, 006-010; INV-015/022/TIN-005 blocked.

**2026-11-03 session:** INV-001, 005, 006, 008, 010, 011, 012, 013, 024 done; A3 census added as TIN-001..010. Remaining TODO: INV-002, 003, 007, 009 (partial), 014, 016-021, 023, 025-031, TIN-004, 006-010.

**First five (start immediately, no dependencies):** INV-001, INV-002, INV-003, INV-005, INV-028 (INV-004 was verified at scaffold). After them the architecture is proven end to end: catalogue -> harness -> subject -> export -> schema-validated JSON.

---

#### INV-001 Check script hardening
Deps: none. Size S. Touches: `scripts/check.sh`, README.
Acceptance: `scripts/check.sh` (exists) also runs `cargo build -p sik-token-invariants-subject-min --target wasm32v1-none --release` and the planted-bug test matrix command from INV-006 once it exists; fails on first error; documents expected wall time on a cold cache (first build compiles `soroban-env-host`; measured 12.5 min for `cargo check`, longer for tests on this machine, 4 cores) so agents do not abort it.
Status: DONE(2026-11-03, check.sh now runs fmt, clippy, tests, wasm release build, census staleness diff and the mutant matrix (SKIP_MUTANTS=1 to skip); cold-cache times documented in the script). Test: `bash scripts/check.sh`.

#### INV-002 Export schema conformance suite
Deps: none. Size M. Touches: `schemas/invariant-pack.schema.json`, `crates/cli/tests/`, `fixtures/schema/`.
Acceptance: Rust test validates every `token-invariants export --pack X` output against the schema using a 2020-12 validator (dev-dependency `jsonschema`, default features off); >= 8 invalid documents (numeric amount, unknown op, bad `contentHash` shape, extra member, missing `specRefs`, uppercase actor, `@published` tag) are rejected; `python3 -I scripts/validate-pack.py <file>` (stdlib + optional `jsonschema`) agrees on all files; `validate` CLI command also checks the schema (not only hash and ids).
Status: TODO. Test: `cargo test -p sik-token-invariants-cli && python3 -I scripts/validate-pack.py fixtures/schema/valid/*.json`.

#### INV-003 SPIKE: OZ `stellar-tokens` 0.7.0 with soroban-sdk 25.3.2
Deps: none. Size S. Touches: SPEC section 2, SOURCES, `docs/THIRD_PARTY.md` request.
Question: does a scratch crate with `stellar-tokens = "=0.7.0"` and `soroban-sdk = "25"` (with `testutils`) compile on Rust 1.97.1, and is OZ v0.8.0 (sdk 28) unusable with the SDK 25 pin? Method: scratch crate under `/tmp` (not in repo), `cargo check` for 0.7.0, 0.7.3 (sdk 26.1.0) and 0.8.0; record resolver errors verbatim. Decision rule: if 0.7.0 builds, INV-016..019 use it as a dev-dependency subject; if not, raise the SDK pin to the lowest line OZ 0.8.0 supports (28) in one ticket and re-run the smoke test, recording the Stellar CLI template mismatch in RISKS.
Status: DONE(2026-11-08, stellar-tokens 0.7.0/0.7.1 declare soroban-sdk ^25.3.0, 0.7.2/0.7.3 ^26.1.0, 0.8.0 28.0.0 [crates.io]; =0.7.1 builds with our 25.3.2 once stellar-governance is pinned =0.7.1 (^0.7.1 pulls 0.7.3 and sdk 26); no second host stack; results in SPEC 2). Test: result table with versions and `cargo` output excerpts appended to SPEC section 2.

#### INV-004 Contract builds for wasm and passes `stellar` CLI inspection
Deps: none. Size S. Touches: `crates/subject-min`, `scripts/wasm-build.sh`.
Acceptance: `cargo build -p sik-token-invariants-subject-min --target wasm32v1-none --release` succeeds; `stellar contract info interface --wasm <file>` (CLI 25.2.0; `contract inspect` is deprecated) lists the SEP-41 functions plus `mint`, `total_supply`, `__constructor`; wasm size recorded in README; no network access, no deployment.
Status: DONE(2026-10-31, scaffold verification: build succeeded in 3m33s on a loaded 4-core machine, 22,003 bytes, env meta protocol 25, `rssdkver 25.3.2`; interface lists allowance, approve, balance, transfer, transfer_from, burn, burn_from, decimals, name, symbol, mint, total_supply, __constructor). Test: `bash scripts/wasm-build.sh`.

#### INV-005 Complete the SEP-41 core invariants that need no new subject features
Deps: none. Size M. Touches: `crates/harness`, `crates/spec/src/catalogue.rs`, SPEC table.
Acceptance: implement and test IV-S41-05 (negative amounts rejected), IV-S41-08 (allowance not a reservation), IV-S41-19 (metadata stable) and IV-S41-22 (read-only functions pure: state and events unchanged after `balance`/`allowance`/`decimals`/`name`/`symbol`); catalogue statuses flipped; each has a negative test in the matrix of INV-006 or a hand-built failing fake.
Status: DONE(2026-11-03, IV-S41-05/08/19/22 implemented: negative amounts in the strategy, approve-balance mismatch attributed to IV-S41-08, metadata re-read and read-call event check after every step; each has a mutant in INV-006). Test: `cargo test -p sik-token-invariants-subject-min -p sik-token-invariants-harness`.

#### INV-006 Planted-bug (mutant) matrix
Deps: INV-005. Size M. Touches: `crates/subject-min` features, `crates/subject-min/tests/`, `scripts/mutants.sh`.
Acceptance: >= 8 `bug-*` features (examples: transfer burns one unit, approve adds, transfer_from does not reduce allowance, burn does not reduce supply, mint emits no event, transfer event reports wrong amount, balance underflow allowed, failed call leaves an event); `scripts/mutants.sh` runs the suite once per feature and asserts the **named** invariant fires (table in the script); a mutant that is not caught is a failed check. Document in TESTING which invariant catches which mutant.
Status: DONE(2026-11-03, 17 bug-* features each enabling `planted`; tests/mutants.rs asserts the named invariant; scripts/mutants.sh runs the matrix; table in TESTING; 2026-11-04 run: 17/17 caught; 2026-11-08: 27 minimal-subject + 29 OZ-wrapper bugs = 56, all caught, see fixtures/runs/mutants.json). Test: `bash scripts/mutants.sh`.

#### INV-007 `ActionSet` trait for subject-specific actions
Deps: INV-005. Size M. Touches: `crates/harness`.
Acceptance: harness generic over an `ActionSet` (model + executor + event expectations) so SEP-57 and list-management actions plug in without changing the SEP-41 runner; the existing runner becomes the `Sep41Actions` implementation; no behaviour change (hash of a recorded failing report unchanged).
Status: DONE(2026-11-08, `Extension` trait in runner.rs (gate, mismatch, step, attribute, check, supply_invariant); `run_actions` is `run_with(NoExt)`; all existing tests and the 19 minimal-subject mutants unchanged). Test: `cargo test -p sik-token-invariants-harness`.

#### INV-008 Authorisation invariants (IV-S41-17)
Deps: INV-005. Size M. Touches: `crates/harness`.
Acceptance: use `env.auths()` after each call to assert the required authorisers (transfer/burn/approve: `from`; transfer_from/burn_from: `spender`, not `from`); planted bug "forgets require_auth" is caught (add to INV-006 matrix).
Status: DONE(2026-11-03, env.auths() checked right after each successful call; `from` must sign transfer/approve/burn, spender (and not `from`) the _from variants; mutants bug-transfer-no-auth and bug-transfer-from-auths-owner caught). Test: `cargo test -p sik-token-invariants-subject-min auth`.

#### INV-009 SPIKE: zero-amount and self-transfer behaviour (IV-S41-02, IV-S41-06)
Deps: INV-005. Size S. Touches: SPEC, catalogue.
Question: what do the Stellar Asset Contract (testutils `register_stellar_asset_contract_v2`), OZ fungible base and our subject do for `transfer(a,a,x)` and zero-amount operations? Method: run the same sequences on each in testutils; record results. Decision rule: if SAC and OZ agree, upgrade `ProjectPolicy` to the observed behaviour and make it `must`; if they differ, keep `should` and encode "fails or no change" as already stated.
Status: DONE(2026-11-08, OZ 0.7.1 agrees with subject and SAC: self-transfer and zero amounts succeed and change nothing; IV-S41-02/06 implemented as must with the observed behaviour; mutants bug-self-transfer-stale-read, bug-zero-spend-clears-allowance). Test: table of observed results in SPEC section 4 notes; IV-S41-02/06 implemented.

#### INV-010 Allowance expiry (IV-S41-11, IV-S41-12)
Deps: INV-005. Size M. Touches: `crates/harness`, `crates/subject-min`.
Acceptance: `Advance { ledgers }` action using `env.ledger().set_sequence_number`-style testutils (verify the exact API for sdk 25.3.2); model tracks `live_until`; approve with past expiry and amount > 0 fails, amount 0 succeeds; allowance reads 0 after expiry; fix any subject defect found (temporary-storage TTL vs `live_until_ledger`) and record it.
Status: DONE(2026-11-03, Advance action via testutils::Ledger::set_sequence_number; model tracks live_until; runner starts at ledger 100 so past expiry is expressible; subject defect found: none; mutant bug-allowance-ignores-expiry caught). Test: `cargo test -p sik-token-invariants-subject-min expiry`.

#### INV-011 Muxed transfer and event format tolerance (IV-S41-21, IV-EVT-08, IV-EVT-10)
Deps: INV-005. Size M. Touches: `crates/harness/src/events.rs`, `crates/subject-min`.
Acceptance: transfer to a `MuxedAddress` (testutils `MuxedAddress::new`) credits the base address and emits the map-format event with `to_muxed_id`; the decoder accepts single-value, vec and map forms with unknown extra keys and extra trailing topics; negative tests for wrong leading topics.
Status: DONE(2026-11-03, TransferMuxed action with G-account actors from MuxedAddress::generate; decoder keeps to_muxed_id, accepts map extra keys and trailing topics; unit tests for wrong leading topics; mutant bug-muxed-drops-id caught). Test: `cargo test -p sik-token-invariants-harness events`.

#### INV-012 Clawback subject variant (IV-S41-16, IV-EVT-05)
Deps: INV-007. Size M. Touches: `crates/subject-min` (feature `clawback`), harness.
Acceptance: `clawback(from, amount)` admin function emitting only `clawback`; invariants implemented; planted bug "clawback also emits burn" caught.
Status: DONE(2026-11-03, admin `clawback` added to the subject unconditionally (not a feature: it is a non-SEP-41 admin function like mint); Sut::with_clawback; mutant bug-clawback-emits-burn caught). Test: `cargo test -p sik-token-invariants-subject-min clawback`.

#### INV-013 Run the SEP-41 pack against the Stellar Asset Contract
Deps: INV-005. Size M. Touches: `crates/harness/tests/`.
Acceptance: register a SAC with testutils (`register_stellar_asset_contract_v2`), mint via `StellarAssetClient`, run `run_actions` unchanged; record every divergence from the pack as either a harness assumption bug or a documented SAC difference (e.g. SAC `approve` expiry rules, authorisation flags); SAC passes the implemented SEP-41 invariants or the differences are listed in SPEC section 4 notes.
Status: DONE(2026-11-03, tests/sac.rs: fixed sequence + 16 proptest cases against register_stellar_asset_contract_v2 with contract-address actors; differences: SAC appends the asset string topic (accepted as IV-EVT-10), no total_supply, no muxed/clawback in this run; see SPEC 4 notes). Test: `cargo test -p sik-token-invariants-harness sac`.

#### INV-014 Counterexample to scenario exporter
Deps: INV-005. Size M. Touches: `crates/harness`, `crates/spec`.
Acceptance: a failing proptest case (shrunk action list) converts to an export-format scenario (`steps` + `assert` derived from the model) and is appended to a `regressions` pack file; round-trip test: the produced scenario, when run by `harness::scenario`, fails the same invariant on the planted-bug subject and passes on the conforming one.
Status: TODO. Test: `cargo test -p sik-token-invariants-harness counterexample`.

#### INV-015 Map the export to `ScenarioPack`
Deps: dtc-kit/conformance publishes the schema. Size M. Touches: `schemas/`, `crates/spec`, SPEC section 6.
Acceptance: a converter and a test against dtc-kit's published schema; `mapping.scenarioPack` becomes a schema reference; no change to dtc-kit's runner (we do not define it).
Status: BLOCKED(dtc-kit/conformance ScenarioPack schema not yet written; programme dependency graph in docs/ARCHITECTURE.md).

#### INV-016 OZ allowlist subject and IV-OZA-01..08
Deps: INV-003, INV-007. Size L. Touches: new crate `crates/subject-oz-allowlist` (own contract wrapper over `stellar-tokens` extension), harness.
Acceptance: contract using `FungibleToken` + `FungibleAllowList` (+ `FungibleBurnable`) with an owner as operator; IV-OZA-01..08 implemented with negative cases; idempotent allow/disallow emits nothing (IV-OZA-04) tested explicitly; error codes 113 asserted; the mint-to-non-allowed behaviour recorded (IV-OZA-07); OZ pinned exactly, attribution row proposed for `docs/THIRD_PARTY.md` and `NOTICE` (MIT, G-LICENCE).
Status: DONE(2026-11-08, crates/subject-oz OzAllowList over OZ 0.7.1 (not 0.8.0: SDK line, INV-003); harness listed.rs; IV-OZA-01..08 implemented; proptest + 3 fixed sequences; mint to a non-allowed address succeeds on OZ (IV-OZA-07 probe, subject declares mint_gated=false); 8 mutants; attribution rows: cross-project request below). Test: `cargo test -p sik-token-invariants-subject-oz`.

#### INV-017 OZ blocklist subject and IV-OZB-01..07
Deps: INV-016. Size M. Touches: `crates/subject-oz-blocklist`.
Acceptance: mirror of INV-016 for the blocklist, including default-allow and error code 114.
Status: DONE(2026-11-08, OzBlockList; IV-OZB-01..07; error 114 asserted; 7 mutants). Test: `cargo test -p sik-token-invariants-subject-oz`.

#### INV-018 OZ fungible base (+ burnable + total supply) as a second SEP-41 subject
Deps: INV-003, INV-011. Size M. Touches: `crates/subject-oz-fungible`.
Acceptance: the whole `sep41-core` pack passes on an OZ-built token, with the OZ map-format `approve`/`mint`/`burn` events accepted (documented difference from the minimal subject); any failure is triaged as OZ defect, SEP ambiguity or harness bug and recorded; no outreach (G-OUTREACH): draft issues under `drafts/`.
Status: DONE(2026-11-08, OzFungible passes the unchanged sep41-core runner (proptest + fixed sequence incl. muxed, expiry, negative mint); OZ map-format approve/mint/burn events accepted by IV-EVT-08 tolerance; no OZ defect found). Test: `cargo test -p sik-token-invariants-subject-oz`.

#### INV-019 SEP-57 subject (OZ `rwa`) with minimal identity and compliance, IV-T57-01..04
Deps: INV-003, INV-007. Size L. Touches: `crates/subject-oz-rwa`.
Acceptance: deploy OZ RWA token with a minimal identity verifier and compliance contract in testutils (stubs written here, or OZ example contracts if licence-compatible and pinned); implement IV-T57-01 (supply), 02 (mint), 03 (burn), 04 (forced_transfer incl. frozen/unverified sender); record how much fixture code the RWA token needs (SPEC section 10 open item).
Status: DONE(2026-11-08, OzRwa (RWAToken + Pausable) with stubs.rs identity verifier + compliance (about 100 lines); IV-T57-01..04 implemented; deviation found: OZ 0.7.1 forced_transfer does not verify the recipient (0.8.0 does, source read), pinned by a test). Test: `cargo test -p sik-token-invariants-subject-oz`.

#### INV-020 SEP-57 freezing, pause, recovery and batch functions, IV-T57-05..09
Deps: INV-019. Size L. Touches: `crates/subject-oz-rwa`, harness.
Acceptance: partial/full freeze, shortfall-unfreeze ordering (IV-T57-05, `oz-observed`), pause/unpause, recover_balance event order (`transfer` then `recovery_success`), frozen state carried to the new account; OZ `batch_*` functions satisfy the same invariants per element and are atomic as a whole [U until tested].
Status: DONE(2026-11-08, IV-T57-05..09 implemented and mutant-checked; batch_* functions do not exist in OZ 0.7.1 and moved to INV-032). Test: `cargo test -p sik-token-invariants-subject-oz`.

#### INV-021 SEP-57 authority and compliance invariants, IV-T57-10..14
Deps: INV-019. Size M. Touches: `crates/subject-oz-rwa`.
Acceptance: operator-auth failures change no state; compliance hook rejection reverts atomically (stub compliance that panics); setter events; the `sep41-core` pack passes on the SEP-57 token for verified, unfrozen participants (IV-T57-14).
Status: DONE(2026-11-08, IV-T57-10..14 implemented; IV-T57-14 runs the SEP-41 strategy on the RWA token for verified participants (no SEP-41 burn: SEP-57 burn has another arity); deviation found: 0.7.1 RWA drops to_muxed_id, pinned by a test). Test: `cargo test -p sik-token-invariants-subject-oz`.

#### INV-022 `run` against a deployed token on testnet
Deps: INV-018. Size L. Touches: `crates/cli`, `crates/harness`.
Acceptance: `token-invariants run --pack sep41-core --contract C... --network testnet` drives the pack over RPC with throwaway keys **generated at runtime** (never stored, G-SECRETS), testnet only; refuses mainnet passphrase (G-VALUE); idempotent cleanup notes; documented limits (each action is a transaction).
Status: DONE (2026-12-03, kit milestone M13). Public SDF testnet RPC and Friendbot, as for the kit's demo token. `crates/token-invariants-live`; demo-token run: 36 pass, 1 fail (IV-S41-21, the known OZ 0.7.1 gap), 9 not checked.

#### INV-023 SPIKE: fork run against mainnet state (read-only)
Deps: INV-018. Size M. Touches: SOURCES, RISKS.
Question: can the pack run against a mainnet token's code and state using a fork tool (SDF docs list `fork-testing`; soroban-fork named in the P029 screen), read-only? Method: read the tool's docs and licence, run it on one public SEP-41 token in a scratch dir, record what works. Decision rule: adopt if it runs unmodified `TokenClient` calls and respects TTL/archival; else document and defer.
Status: TODO. Test: findings appended to PRIOR-ART and SPEC section 10.

#### INV-024 Event-replay drift detector as a library function
Deps: INV-011 (done). Size M. Touches: `crates/harness` (or new `crates/drift`).
Acceptance: given a stream of decoded events and a balance oracle, report addresses where replayed balance != `balance()` (IV-EVT-07 outside the proptest loop); fixtures include a non-conforming synthetic token (mint without event, burn encoded in the address slot as in stellar-etl#467 [V]); output JSON documented; consumable by `holders-at-ledger` HAL-033 by file, not by import (ADR-0002).
Status: DONE(2026-11-03, implemented in crates/census/src/drift.rs (not the harness: it needs mainnet XDR, not testutils): per-transaction event delta vs storage delta; synthetic tests for silent mint, event without storage change, removed entry, non-Balance layout; output in census.json `reconciliation`). Test: `cargo test -p sik-token-invariants-census drift`.

#### INV-025 Versioning and golden export hashes
Deps: INV-002. Size S. Touches: `crates/spec`, `fixtures/golden/`.
Acceptance: `fixtures/golden/<pack>.json` committed with provenance; a test fails when the export changes without bumping `pack.version`; `CHANGELOG` section in SPEC describes the bump policy (catalogue wording change = patch, new invariant = minor, semantic change/removal = major).
Status: TODO. Test: `cargo test -p sik-token-invariants-spec golden`.

#### INV-026 TypeScript reader (cross-language check)
Deps: INV-002. Size S. Touches: `scripts/`, docs only (no package in the Rust workspace).
Acceptance: a Node 24 script `scripts/read-pack.mts` (type stripping, no dependencies beyond `node:crypto`) reads an exported pack, recomputes `contentHash` (compact JSON, sorted keys) and prints a table of invariants; agrees with Rust on all four packs.
Status: TODO. Test: `node scripts/read-pack.mts fixtures/golden/sep41-core.json`.

#### INV-027 Contributor guide: how to add an invariant
Deps: INV-005. Size S. Touches: `docs/` inside the project, TESTING.
Acceptance: template (id, basis, source quote with commit, model effect, event expectations, negative mutant, status flip) and a review checklist (no invented behaviour; every `sep-text` claim quotes the SEP line; every `oz-observed` names file and commit).
Status: TODO. Test: a second agent adds a dummy invariant following it (then removes it).

#### INV-028 SPIKE: cost of one proptest case
Deps: none. Size S. Touches: TESTING.
Question: wall time and memory per proptest case (deploy + 24 actions) with testutils, and the number of cases a 10-minute CI budget allows; also whether `Env` budget limits are hit. Decision rule: set default `cases` so a full pack runs in <= 5 minutes on 4 cores; document `PROPTEST_CASES` overrides.
Status: TODO (partial 2026-11-08: 256 cases per OZ property, 6 properties + 12 fixed tests, ran in 7 m 44 s wall on the shared 4-core machine; table in TESTING still to write). Test: table in TESTING.

#### INV-029 SPIKE: plug the pack into Breakwater / Soroban-Fuzzer
Deps: INV-014. Size M. Touches: PRIOR-ART, RISKS.
Question: can our invariants run as handlers/invariants inside Breakwater (Apache-2.0, 1 star, 2026-10-27 [P]) or Soroban-Fuzzer (Apache-2.0, 7 stars) without copying their code, giving coverage-guided search instead of plain proptest? Method: read their extension APIs, write a 50-line adapter in a scratch dir, report. Decision rule: adopt only if the adapter works against two repository versions; otherwise stay on proptest.
Status: TODO. Test: findings appended to PRIOR-ART.

#### INV-030 Licence gate and third-party records
Deps: INV-016. Size S. Touches: `deny.toml`, requests to `docs/THIRD_PARTY.md` and `NOTICE`.
Acceptance: `cargo deny check licenses` passes; OZ (MIT) dev-dependencies listed with version and commit; no copied OZ source files (grep test for OZ SPDX headers in repo).
Status: TODO. Test: `cargo deny check licenses`.

#### INV-031 Standards drift watcher
Deps: none. Size S. Touches: `scripts/check-standards.sh`.
Acceptance: script compares the last-change commit of `sep-0041.md` and `sep-0057.md` in stellar-protocol and the latest OZ release tag with the SHAs recorded in `crates/spec/src/pack.rs` / SPEC section 1 using `gh api` read-only; prints "unchanged" or the diff of the changelog sections; exit code 1 on drift so a human re-reviews the catalogue.
Status: TODO. Test: `bash scripts/check-standards.sh` (expects "unchanged" as of 2026-10-31).

#### INV-032 OZ batch functions (SEP-57 `batch_*`) and the OZ 0.8.0 line
Deps: a decision to move the workspace to `soroban-sdk` 28 (OZ 0.8.0). Size M.
Acceptance: subject-oz on `stellar-tokens` 0.8.0; `batch_transfer`, `batch_mint`, `batch_burn`, `batch_set_address_frozen`, `batch_freeze_partial_tokens`, `batch_unfreeze_partial_tokens`, `batch_forced_transfer` satisfy the per-element invariants and are atomic as a whole; the two OZ 0.7.1 deviation tests flip (expected to pass on 0.8.0 per source read); RISKS records the CLI-template mismatch.
Status: TODO.

#### INV-033 Demo web app and MVP docs
Deps: INV-016..021. Size M. Touches: `web/`, `scripts/demo-data.sh`, `scripts/record-tests.sh`, `fixtures/runs/`, MVP-PLAN, DEMO, PITCH, DEPLOY.
Acceptance: Vite + React + TS strict + Tailwind v4 static app over committed data produced from recorded runs; every figure carries provenance; gates visible; `pnpm build` offline.
Status: DONE(2026-11-08, see web/ and DEMO.md).

---

### Census tickets (A3, added 2026-11-03; prefix TIN)

#### TIN-001 Prior-art re-check for packs + census
Deps: none. Size S. Touches: PRIOR-ART.
Status: DONE(2026-11-03, PARTIAL overlap: SDF Go VerifyEvents reconciles classic entries but skips contract holders; Hubble `contract_token_balance_sources` seed is the hand-curated version of the census output; no published per-token census found. Scope narrowed to contract-data balances, seed-format output).

#### TIN-002 Census crate: capture, drift, interface, report
Deps: TIN-001. Size L. Touches: `crates/census`, SPEC 11.
Acceptance: `token-census enumerate|capture|analyze`; read-only network (no send path); observation format with raw XDR; offline analyze is deterministic; unit tests for event decoding, drift, interface, Wasm sections, data-lake naming.
Status: DONE(2026-11-03, see SPEC 11; tests in `cargo test -p sik-token-invariants-census`).

#### TIN-003 First census run with committed fixtures
Deps: TIN-002. Size M. Touches: `fixtures/census/`, `census/`.
Acceptance: `bash scripts/census.sh` regenerates `census/census.{json,md}` from mainnet; fixtures + `census.provenance.json` committed; `bash scripts/census.sh --offline` reproduces the committed census byte for byte; offline test over the committed fixtures.
Status: DONE(2026-11-04, 45 tokens, 504 read-only requests, 94 data-lake ledgers, fixtures 1.3 MB with provenance; 14 consistent, 0 drift, 30 without events in the RPC window; first run lost 36 tokens' event samples because the RPC retention window slid during a slow run: fixed by re-reading the window per token and retrying from the reported bound; fixture test reproduces census.json byte for byte).

#### TIN-004 Scheduled regeneration
Deps: TIN-003. Size S. Touches: `scripts/`, docs.
Acceptance: a documented cron/CI recipe (no hosted service, no secrets) that reruns capture weekly and diffs verdicts; nothing deployed by agents.
Status: TODO.

#### TIN-005 Full-history replay at ledger L for every holder
Deps: holders-at-ledger (#9) state-at-ledger service. Size M.
Acceptance: for each token, replay all events from creation to L and compare with every holder's balance at L read from #9's file output (TIN-C01).
Status: BLOCKED(cross-project: holders-at-ledger HAL state-at-ledger output; request TIN-C01).

#### TIN-006 Ledger selection from storage changes, not only events (CPAL reconciled in the 2026-11-04 sample because no pool join was sampled)
Deps: TIN-003. Size M.
Acceptance: also sample ledgers where the token's contract data changed without events (catches CPAL-type silent mints outside the trailing window); source: a contiguous data-lake scan per token over a bounded window, or #9 / Hubble `contract_data` if available read-only.
Status: TODO.

#### TIN-007 Second population source
Deps: TIN-003. Size S.
Acceptance: union Stellar Expert with an independent list (e.g. contracts whose spec declares the SEP-41 functions, from wasm-catalog (#8) output by file, or soroindex); report tokens only one source lists.
Status: TODO.

#### TIN-008 Drafts for upstream (G-OUTREACH)
Deps: TIN-003. Size S. Touches: `drafts/`.
Acceptance: draft comment for stellar-etl#467 / wallet-backend#610 pointing to the census and listing candidate seed rows; the user decides whether to post.
Status: TODO (agents never post).

#### TIN-009 SAC trustline reconciliation at scale
Deps: TIN-003. Size S.
Acceptance: raise `--max-txs` for SAC baseline rows and report classic trustline checks separately from contract holders; compare a sample with Go VerifyEvents output (differential), read-only.
Status: TODO.

#### TIN-010 Metadata via instance storage when simulation fails
Deps: TIN-003. Size S.
Acceptance: when `decimals/name/symbol` simulation errors (seen: contract error #105 on BLT), read the instance storage `METADATA`-style keys and report both.
Status: TODO.

---

### Cross-project requests

* `dtc-kit/conformance` owner: publish the `ScenarioPack` schema (or tell us the intended shape) so INV-015 can map; confirm that alias-based steps (`mint`, `transfer`, ... with decimal-string amounts) are acceptable as scenario input, and which `ScenarioPack` tags you want per pack.
* Programme docs: clarify in `docs/CONVENTIONS.md` that `@published`/`@inferred`/`@unknown` are DTCC requirement statuses (G-DTCC) and not applicable to SEP/OZ-derived invariants; record the `soroban-sdk` pin (25, CLI 25.2.0 template) in the toolchain table; add `invariant-pack` to "Cross-project contracts".
* **TIN-C01 -> holders-at-ledger (#9), 2026-11-03:** the census (SPEC 11) would use, by file and read-only, a per-ledger balance snapshot for given (contract, holder[]) pairs at ledger L (JSON: `{contract, ledger, holders: [{address, entryXdr|null}]}`) to replay full history (TIN-005). In return the census publishes, per token, the balance storage layout it inferred (`census.json` `tokens[].reconciliation.chosenLayouts`), which #9 could use to decode balance entries. No code dependency in either direction (ADR-0002).
* **Programme (`NOTICE`, `docs/THIRD_PARTY.md`), 2026-11-08:** add OpenZeppelin `stellar-tokens`, `stellar-contract-utils`, `stellar-macros`, `stellar-governance` 0.7.1 (MIT, https://github.com/OpenZeppelin/stellar-contracts, tag v0.7.1) as dev/test dependencies of `projects/token-invariants/crates/subject-oz` (not published, no code copied) (G-LICENCE).
* User: decide whether the two OZ 0.7.1 RWA deviations (forced_transfer recipient not verified; muxed id dropped), both fixed in 0.8.0 per source read, need any note upstream; agents only draft (G-OUTREACH).
* User: decide whether OZ-derived findings (IV-OZA-07, OZ event-format mismatch between docs and code) are worth reporting upstream; agents only draft (G-OUTREACH).

## Testing

### Principles

1. **Everything runs in `soroban-sdk` testutils.** No network, no keys, no deployment in default tests. Actors are `Address::generate` (G-SECRETS).
2. **An invariant is only `implemented` if it can fail.** Each implemented invariant is either caught by a planted-bug feature (table below) or, for checker properties (IV-EVT-08, IV-EVT-10), by negative unit tests of the decoder.
3. **The export is tested by executing it.** `harness::scenario` runs every shipped scenario against the subject; a scenario that does not pass on the conforming subject is a bug in the export.
4. **SPEC, code and export cannot drift.** `spec_md_lists_exactly_the_catalogue` compares the SPEC table with the code; `pack` tests check hash and determinism.
5. **Small proptest budgets.** Each case deploys a contract; the smoke test uses 24 cases of up to 23 actions. Override with `PROPTEST_CASES`.

### Layers and current status (2026-10-31)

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

### Commands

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

### Mutation-style checks before marking a ticket DONE

Break the code on purpose and confirm a test fails: make the model's `predict` accept a transfer above balance; drop the `Burn` event; make `decode_last` ignore map data; reorder the spec table so an id is missing; change an amount in a scenario. Record the result in the ticket note.

### Fixtures and standards captures

`scripts/capture-standards.sh` copies the SEP texts and the OZ source files the catalogue cites into `target/standards-capture/` (git-ignored) with a provenance file; it is read-only (`gh api`). We do not commit third-party text or OZ source (G-LICENCE; the stellar-protocol repo has no root licence file [U]). Scenario files under `crates/spec/scenarios/` are our own.

### Adding an invariant

1. Add the row to `catalogue.rs` as `Planned`, with `basis` and a `source` that names the file/line or SEP section and version.
2. Add the SPEC row (`token-invariants list --format md`).
3. Implement the check in the harness (model effect, event expectation, state comparison).
4. Add a planted bug that violates it and assert the named invariant fires.
5. Flip to `Implemented`. Never flip without steps 3 and 4.

### Planted-bug matrix (INV-006, 2026-11-03)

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

### OZ planted-bug matrix (INV-016..021, 2026-11-08)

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

### SAC run (INV-013)

`crates/harness/tests/sac.rs`: the unchanged runner against `register_stellar_asset_contract_v2` (contract-address holders; no muxed, clawback or supply). The fixed sequence includes a self-transfer and a zero-amount transfer (INV-009 evidence).

### Census (TIN-002/003)

| Layer | Where | What |
|---|---|---|
| Unit | `crates/census/src/*` | event decoding incl. SAC 4th topic, memo map, legacy admin topic, deviations; drift (consistent, silent mint, event without storage change, removed entry, non-`Balance` layout, SAC host layouts); interface (SEP-41/57); Wasm custom sections; data-lake object naming; strkey muxed folding; UTC formatting; envelope XDR |
| Offline fixture | `crates/census/tests/fixtures.rs` | loads `fixtures/census/` (captured by `scripts/census.sh`, provenance in `fixtures/census/census.provenance.json` and per file), re-runs the analysis and compares with the committed `census/census.json` byte for byte; checks every observation file decodes and every token has provenance |
| Network | `bash scripts/census.sh` | not run in tests (read-only mainnet capture) |

New fixtures: rerun `bash scripts/census.sh`, then `cargo test -p sik-token-invariants-census`. Fixtures are public chain data and public API responses only; no keys.

## Risks

Gates are defined in [`docs/GATES.md`](../GATES.md).

### Gates touched

| Gate | How it applies |
|---|---|
| G-NOVELTY | No novelty claim. PRIOR-ART records a dated search (2026-10-31); at least six invariant/fuzz/mutation repos exist. The contribution stated is "standards-derived invariant packs + portable export", not a harness. |
| G-LICENCE | OZ is MIT: dev-dependency use allowed, attribution rows needed in `NOTICE`/`docs/THIRD_PARTY.md` when OZ crates are added (INV-030). The stellar-protocol repo has no root licence file [U]: SEP text is quoted briefly, never redistributed. Breakwater, Soroban-Fuzzer, soro-mutants are Apache-2.0 but are not copied. |
| G-DTCC | Invariants derive from SEP text and OZ code, not DTCC requirements. The export deliberately does not use `@published`/`@inferred`/`@unknown`. Any DTCC-derived scenario added later must carry the profile row status. |
| G-ZK | Nothing here concerns privacy; no claim of hidden amounts. |
| G-VALUE / G-SECRETS | Census (2026-11-03): mainnet reads only (Stellar Expert GET, raw GitHub GET, data-lake GET, RPC `getHealth`/`getLedgerEntries`/`getEvents`/`simulateTransaction`); simulation envelopes are unsigned with the all-zero key; the RPC wrapper has no method to send. No mainnet writes, no keys; `run` on testnet only with runtime-generated throwaway keys (INV-022, BLOCKED pending user go-ahead). |
| G-OUTREACH | Upstream reports (OZ, SDF, dtc-kit, Hubble seed rows from the census) are drafted under `drafts/`, never sent. |
| G-CRYPTO / G-LEGAL | Not touched. The minimal subject is DEMO-ONLY and not audited. |

### Risks

| ID | Risk | Likelihood / impact [E] | Mitigation |
|---|---|---|---|
| INV-R01 | **Crowded space.** Several 2026 invariant/fuzz/mutation repos exist (PRIOR-ART); another could ship token packs. | Medium / medium | Stay on the unfilled slice (standard packs, portable export), avoid rebuilding a harness, plug into Breakwater/Soroban-Fuzzer if INV-029 works. |
| INV-R02 | **SDK pin drift.** CLI 25.2.0 scaffolds `soroban-sdk` 25; OZ 0.8.0 needs 28; newer SDKs (29.0.1, 30.0.0-rc.1) exist; protocol 30 votes soon [P]. Contracts compiled with an older SDK may miss newer host features. | High / medium | INV-003 decides subject versions; one-line pin move; INV-031 watches standards/OZ; record in README which OZ line each subject uses. |
| INV-R03 | **Standards are Drafts.** SEP-41 v0.5.2 and SEP-57 v0.4.0 are Draft and changed in the last two months (SEP-41 2026-09-15, SEP-57 2026-09-09) [P]. An invariant could become wrong. | High / medium | Every export embeds the exact commits (`specRefs`); INV-031 drift watcher; `basis` separates SEP text from OZ observations. |
| INV-R04 | **OZ divergences from the SEP text** (event data format in code vs docs; forced_transfer unfreezing; batch functions; mint not allowlist-gated). Invariants encoding OZ behaviour as `must` could mislabel a valid alternative implementation. | Medium / medium | `basis: oz-observed`, never presented as SEP requirement; packs for OZ are separate (`oz-allowlist`, `oz-blocklist`); a token failing an `oz-observed` rule is reported as "differs from OZ", not "non-conformant". |
| INV-R05 | **Model bugs.** A wrong model makes a conforming token fail, or hides a defect. | Medium / medium | Mutant matrix (INV-006), SAC run (INV-013: the SDF-implemented SEP-41 reference), second subject (INV-018); counterexamples reviewed by hand. |
| INV-R06 | **Test cost.** `soroban-env-host` compile time and per-case contract deployment slow CI. | High / low | Small default cases (INV-028 sizing), cached target dir, `spec`+`cli` crates free of Soroban. |
| INV-R07 | **RWA fixture weight.** SEP-57 tokens need identity verifier, compliance, claim contracts; fixture effort may dwarf invariant work. | Medium / medium | INV-019 measures it; allowed to stub compliance and identity minimally and say so in the pack (`tags`). |
| INV-R08 | **ScenarioPack never materialises.** dtc-kit/conformance may choose a different shape or not exist. | Medium / low | Export is self-contained and executable in-repo; mapping is an adapter (INV-015). |
| INV-R09 | **False confidence.** A passing pack could be read as an audit. | Medium / high | README and every export state: property testing of listed invariants only, not an audit, not a certification; no claim about compliance with any regulation. |
| INV-R10 | **Demand.** The programme notes record the pack as "reusable in the readiness kit; low SDF absorb" but no named user [P: screen_I1_devtools.md]. | Medium / medium | Keep scope to M1-M2 until a consumer (dtc-kit conformance, an issuer, OZ) asks. |

| INV-R11 | **Census misread as a verdict on a token.** A `drift` row names a live token; a reader may treat it as an accusation, or a `consistent` row as an endorsement. (2026-11-03) | Medium / high | Every census prints its limits; verdicts are per sample ("no mismatch in the sample"); mismatches carry ledger + tx hash so anyone can recheck; no outreach to token teams (G-OUTREACH), drafts only. |
| INV-R12 | **Sampling bias.** Ledgers are chosen from the token's own events plus a 30-ledger trailing window, so balance changes in ledgers where the token emits nothing are mostly missed (exactly the CPAL failure mode). (2026-11-03) | High / medium | Report `silentStorageChanges`; TIN-006 adds ledgers chosen from contract-data changes (needs a state-change index, e.g. #9 or Hubble); document in `limits`. |
| INV-R13 | **Layout inference wrong.** A token with two one-address numeric keys (e.g. `Balance` and `Locked`) or balances in instance storage can be mis-classified. (2026-11-03) | Medium / medium | `Balance` preferred, all candidates listed, `layout-unknown` when nothing fits; tip check compares the chosen layout with `balance()`. |
| INV-R14 | **Third-party data sources.** Population depends on Stellar Expert's API (free, rate limited, not under our control) and the public RPC (`mainnet.sorobanrpc.com`) and AWS data lake; any can change or throttle. (2026-11-03) | Medium / medium | Responses paced and cached; fixtures committed with provenance so `analyze` runs offline; `--rpc` flag; second population source is TIN-007. |
| INV-R15 | **Absorption.** SDF could extend Go `VerifyEvents` to contract data, or automate the Hubble seed, making the census redundant. (2026-11-03) | Medium / low | That is a good outcome; the census output is shaped as seed rows so it can be absorbed. |
| INV-R16 | **Tested OZ line lags.** The OZ subjects use `stellar-tokens` 0.7.1 because it shares `soroban-sdk` 25 with the CLI 25.2.0 template; OZ 0.8.0 (current) needs sdk 28. The two RWA deviations found on 0.7.1 are handled in 0.8.0 per source reading, so presenting them as current OZ defects would be wrong. (2026-11-08) | High / medium | Every surface says "OZ 0.7.1" and "0.8.0 handles both (source read, not run)"; INV-032 moves the workspace to sdk 28 and reruns. |
| INV-R17 | **Wrapper code is ours.** The OZ subjects are thin wrappers written here (admin as operator, stub identity/compliance). A harness result depends on the wrapper as much as on OZ; a wrapper mistake once left four planted bugs unplanted (2026-11-08, caught because the matrix failed). (2026-11-08) | Medium / medium | Wrappers delegate to OZ storage helpers line for line; the mutant matrix fails loudly when a bug is not planted; wrappers are DEMO-ONLY and never deployed. |
| INV-R18 | **Dependency advisories (cargo audit, 2026-11-08).** RUSTSEC-2026-0344 (ruzstd 0.8.3, decompression bomb, high) was a direct dependency of the census crate: fixed by moving to ruzstd 0.9.1 (census output unchanged, decoder unit test added). RUSTSEC-2026-0387 (crypto-bigint 0.5.5) is transitive through `soroban-env-host` testutils, which only the test builds use; not fixable here without moving the soroban-sdk pin (INV-R02); accepted for the DEMO-ONLY test code, nothing on the web demo path. `derivative` and `paste` are unmaintained warnings, also transitive. `cargo deny` is not set up (INV-030). (2026-11-08) **2026-12-07:** `serde_json` (RUSTSEC-2026-0649, -0650) and `url` (RUSTSEC-2026-0592) updated to patched releases. Still reported in all three Rust workspaces: RUSTSEC-2026-0387 (`crypto-bigint` 0.5.5) and RUSTSEC-2026-0620 (`curve25519-dalek` 4.1.3 and 5.0.0), both reached through the pinned Soroban libraries and, for `curve25519-dalek` 4.1.3, `ed25519-dalek` 2. | Low / low | Re-run `cargo audit` when the SDK pin moves (INV-032); INV-030 adds `cargo deny` to `scripts/check.sh`. |

### Open questions for the user

1. Keep the SDK pin at 25 (CLI template; OZ 0.7.1 works, INV-003) or move to OZ 0.8.0's line (28) to test current OZ and the batch functions (INV-032)?
2. Who is the first consumer of the export: dtc-kit conformance, OZ (upstream a conformance suite), or an issuer?
3. Is upstream reporting of OZ doc/impl mismatches desired (draft only)?
4. Is a testnet run (INV-022) wanted, and from which funding source?

### What would make us stop

* An existing maintained project ships standard-derived SEP-41/SEP-57/OZ packs with portable export (re-run PRIOR-ART before M3).
* SEP-57 is withdrawn or restructured so that OZ's RWA token no longer follows it.
* Stellar/OZ ship their own conformance suite; then contribute invariants there instead.

## Prior art

### Re-check 2026-11-03 (TIN-001, session rule 1): invariant packs + A3 census

Searched 2026-11-03 by the build agent, read-only (`gh api` repo/file reads and repository search with 7 s spacing, Stellar Expert public API, raw GitHub). GitHub search returned results this time; one `gh api` file read failed twice with a TLS handshake timeout (SEP-57 text; the commit SHAs were read instead).

**Verdict: PARTIAL overlap, not a stop.** Event-vs-state reconciliation and hand-curated exception lists exist inside SDF; nobody in the searched sources publishes a per-token census of SEP-41 contracts. Scope narrowed accordingly (below).

| Item | Link / evidence | What it covers | Overlap with A3 census | How we narrow |
|---|---|---|---|---|
| SDF Go `token_transfer` processor, `VerifyEvents` | `stellar/go-stellar-sdk` `processors/token_transfer/verify_events.go` [P, read 2026-11-03; last change `990270d32e` 2026-10-14 "Protocol 30"] | Per ledger, compares balance deltas from CAP-67 events with deltas of account, trustline, claimable-balance and liquidity-pool entries | **High for classic/SAC.** It explicitly skips contract holders: "We dont include movement to/from contract address is balance delta tracking, since there is no standard way to derive/verify from contractData" [P, source comment] | Census reconciles **contract-data** balances (custom SEP-41 tokens and `C...` holders of SACs); native XLM `G...` holders are out of scope and pointed to `VerifyEvents` |
| Hubble seed `contract_token_balance_sources` | `stellar/stellar-dbt-public` `seeds/contract_token_balance_sources.csv` + docs [P, 2026-11-03; added in #318 2026-09-08, XAUM row 2026-09-15] | 25 hand-curated rows: tokens that emitted no (or partial) SEP-41 events, with parser columns `balance_key_symbol`, `holder_key_index`, `amount_value_type`; docs say "Read each contract once, verify, and write the answer down" | **Medium.** Same problem, manual detection | Census detects candidates automatically and emits rows in the seed's parser-column format; seed rows are included as controls |
| wallet-backend PR #764 "Hidden contracts" | `stellar/wallet-backend` PR #764 [P body read 2026-11-03] | YAML deny list; hides Comet CPAL (`CAS3FL6T…`) because "it mints shares without emitting an event" | Low: a list, no detection | CPAL is in the census population (608 holders) as a positive control |
| stellar-etl#467 | [P, open, updated 2026-09-18] | Asks for an audit of event-shape assumptions; non-conforming tokens "handled by exclusion lists in monitoring" | Requirement, not a tool | Census is an input to that audit |
| Stellar Expert | `api.stellar.expert/explorer/public/asset/<C…>` and `/contract/<C…>` [P, 2026-11-03] | `features: ["sep41"]` flag, holder count, supply, wasm hash, source validation | Low. No non-standard flag seen; for CPAL it reports `supply` = -5.02e27 (negative, i.e. derived from events that miss mints) without a flag [P] | Used read-only as the population source; its CPAL supply is itself evidence of the drift problem |
| Orbital (`orbital-stellar/orbital_stellar`) | `briefs/existing/orbital.md` (2026-10-31) | TS normaliser of Horizon/RPC/CAP-67 events | None: no reconciliation, no census; 3-topic SEP-41 events not decoded | none needed |
| Assay (`use-assay/Assay`, Apache-2.0, created 2026-08-08, pushed 2026-10-28, 2 stars) | GitHub [P] | Classic issuer-flag trap scanner + on-chain `get_safety` gate | None (classic flags, not SEP-41 behaviour) | none needed |
| Other "assay" repos (`Garkuwa-Studio/assay` proof of reserves; `Lakesydee/Assay` repo malware scanner) | GitHub search [P] | unrelated | none | none |
| `Miracle656/wraith` (created 2026-03-31, 4 stars) | GitHub search "sep-41 indexer" [P, description only] | Incoming-transfer indexer for SAC/SEP-41 | Low (indexer, no conformance/drift output) [I from description] | none |
| `Soroban-CII/soroindex` (2026-10-07) | GitHub search [P, description only] | Public index of Soroban contracts | Low [I] | could be a second population source later |

Searches with zero hits (2026-11-03): "sep-41 token census", "sep41 balance reconciliation", "soroban token event replay balance", "stellar token conformance scanner" (created >= 2026-01-01). Invariant-pack prior art from 2026-10-31 (below) unchanged in this pass except that SDF's VerifyEvents is now listed.

Not searched this pass: Dune/Allium/Flipside Stellar tables (A1/U1 overlap), Stellar Expert source code (closed), Hubble BigQuery tables directly, crates.io/npm keyword search for "sep41 census", non-GitHub forges.

---

### Original scaffold search (2026-10-31)

Searched on **2026-10-31** by a scaffold agent, read-only (`gh api` repository search and repo metadata, `gh api` file reads of stellar-protocol and OpenZeppelin/stellar-contracts, crates.io API, `stellar` CLI run locally). GitHub search was flaky (some queries returned empty lists or a connection error; an empty list is weak evidence). Earlier programme verdicts of "nobody built this" were wrong repeatedly (docs/AGENT_GUIDE.md); this file makes **no novelty claim**. G-NOVELTY is satisfied only for the sources searched below; the list of what was not searched is explicit.

### Verdict (re-checked)

The discovery verdict (screen_I1_devtools.md, P029) stands as PARTIAL: the generic harness space is crowded (SDF teaches cargo-fuzz and cargo-mutants; at least six invariant/fuzz/mutation repos were created in 2026). What we did not find in the searched sources is a **maintained, standard-derived invariant pack for SEP-41, SEP-57 and OZ allowlist/blocklist with a portable export**. brson/soroban-token-fuzzer targets tokens but is stale (last push 2024-03-24). Read this as "not found in the searched sources".

### What exists

| Item | Link | Licence | Created / last push / stars | Covers | Misses for our purpose |
|---|---|---|---|---|---|
| SDF testing guides | stellar-docs `docs/build/guides/testing/` (`fuzzing.mdx`, `mutation-testing.mdx`, `fork-testing.mdx`, `differential-tests*.mdx`) [P per P029 note, listing fetched 2026-10-31] | docs | updated 2026-10-22 | How to use cargo-fuzz, cargo-mutants, fork tests | No token-standard invariant packs |
| Breakwater | `Belvast-Innovation/Breakwater` | Apache-2.0 | 2026-10-25 / 2026-10-27 / 1 | Foundry-style invariant testing with actors, handlers, invariants; attack packs for OZ smart-account policy bypass, TTL archival, budget; crates `soroban-breakwater`, `breakwater-cli` | No SEP-41/SEP-57/allowlist packs (smart-account focus); two days old, hackathon origin |
| soroban-invariant-fuzzer | `robustfengbin/soroban-invariant-fuzzer` | Apache-2.0 | 2026-06-12 / 2026-06-12 / 0 | Stateful coverage-guided invariant fuzzing with shrinking; self-described PoC with four planted-bug contracts | Generic, no standards |
| Soroban-Fuzzer | `Soroban-Static-Analysis-Fuzzing-Toolkit/Soroban-Fuzzer` | Apache-2.0 | 2026-09-14 / 2026-10-29 / 7 | Analyzer (5 detectors), call-sequence invariant fuzzer with shrinking, Wasm budget estimator, GitHub Action with SARIF | Generic |
| soro-mutants | `Ay-obami/soro-mutants` | Apache-2.0 | 2026-10-08 / 2026-10-30 / 0 | Soroban-aware mutation operators (drop `require_auth`, swap sender/recipient, drop event publish, drop `extend_ttl`) | Mutation only; no packs |
| soroban-testkit | `stellar-crucible/soroban-testkit` | Apache-2.0 | 2026-10-08 / 2026-10-30 / 6 | Fixtures, event helpers, proptest generators | No standards |
| crucible | `benelabs/crucible` | MIT | 2026-03-15 / 2026-10-26 / 17 | Rust testing helper library | No standards |
| soroban-budget-assert | `Tollcraft/soroban-budget-assert` | MIT | 2026-07-02 / 2026-10-31 / 42 | Cost assertions | Budget only |
| soroban-crashlab | `SorobanCrashLab/soroban-crashlab` | none | 2026-03-15 / 2026-10-26 / 3 | Fuzz plus dashboard | No licence stated; generic |
| soroban-token-fuzzer | `brson/soroban-token-fuzzer` | none | 2023-09-13 / 2024-03-24 / 3 | Token fuzzing | Stale; old SDK |
| Scout | `CoinFabrik/scout-soroban` | MIT | 2023-11-08 / 2024-11-07 / 46 | Static analysis (named in SDF docs) | Not invariants |
| soroban-sdk issue #1317 | `stellar/rs-soroban-sdk` | n/a | open | "invariant testing support" | Upstream has not shipped it (as of the P029 note; not re-read) |
| OZ `stellar-contracts` own tests | `packages/tokens/src/**/test.rs` | MIT | v0.8.0 2026-10-20 | Unit tests for OZ's own implementation | Implementation tests, not a portable pack; not run against third-party tokens |
| `sep-41-token` crate | crates.io (1.4.0, 2026-01-26 per P015 note) | n/a | | Contract-side trait | Not tests |

Repository searches (GitHub, `pushed:>=2026-01-01` unless noted): "sep-41 conformance" (2 irrelevant hits: estamora SDK/contracts), "soroban token invariants" (1 irrelevant), "sep-57 conformance tests" (none), "stellar token invariant proptest" (none), "soroban allowlist token test" (none; the last three may have hit the connection error). The P029 note's earlier searches are not repeated here.

### Candidate reuse (G-LICENCE: ideas only unless attributed)

* Breakwater / Soroban-Fuzzer (Apache-2.0): possible *backends* for our invariants (INV-029); reuse by dependency only.
* soro-mutants (Apache-2.0): mutation operators map to our mutant matrix (INV-006); ideas only.
* OZ `stellar-contracts` (MIT): dev-dependency subject (INV-016..019), exact version, attribution.

### Searched

GitHub repositories named above; SEP-41 and SEP-57 texts and histories (`gh api` commits); OZ `stellar-contracts` releases, tags, `Cargo.toml` at v0.5.1/0.6.0/0.7.0/0.7.3/0.8.0, `packages/tokens/src/fungible/**` and `rwa/mod.rs` at v0.8.0; crates.io for `soroban-sdk`, `stellar-tokens`, `stellar-contract-utils`, `stellar-access`, `stellar-macros`; the local `stellar` CLI template.

### Not searched (G-NOVELTY)

OpenZeppelin repos other than `stellar-contracts`; SDF repos beyond `stellar-protocol` and docs listings (e.g. `soroban-examples` token tests, `rs-soroban-sdk` tests); Certora Sunbeam and other formal-verification vendors' public suites; CoinFabrik/OtterSec/Veridise audit repositories; crates.io and npm keyword searches for "sep41"/"token conformance"; non-GitHub forges; Discord and forums; SCF project pages and hackathon galleries; repos created before 2026-01-01 other than those named.

## Sources

Tags: [P] primary read by an agent on the date, [S] secondary, [V] vendor, [I] inference, [E] estimate, [U] unverified. Agents never logged in, signed up, posted or contacted anyone. Dates 2026-10-31.

### Discovery notes (inputs; research output, not truth)

| Note | Used for |
|---|---|
| `../zero-to-one-discovery/notes/screen_I1_devtools.md` (P029) | tool landscape, the "standard-conformance invariant packs are the open slice" verdict, suggested first deliverable (~20 invariants: conservation, allowance semantics, freeze, forced-transfer) |
| `../zero-to-one-discovery/notes/dtc_participant_package_and_requirements.md` | token forms (SAC / SEP-57 / SEP-41), `forced_transfer`/`recover_balance`/freeze mapping to DTC controls (inferred), SEP status checks; DTCC row status is `unknown`/`inferred` for Stellar (G-DTCC) |
| `../zero-to-one-discovery/notes/canton_vs_stellar_gap_map.md` | context: conformance suite idea for the readiness kit |
| `../zero-to-one-discovery/notes/screen_H_P014_P015_P016.md` | event-replay / balance drift idea, SEP-41 has no total supply, non-conforming tokens (stellar-etl#467) |
| `docs/ARCHITECTURE.md`, `docs/ROADMAP.md` (programme) | `ScenarioPack` ownership by dtc-kit/conformance; Phase 0/2 placement |

### Primary sources verified by the scaffold agent

#### S-SEP41: SEP-41 [P]
`ecosystem/sep-0041.md` in `stellar/stellar-protocol`: Draft, version 0.5.2, updated 2026-08-24; latest commit touching the file `4db3e802b2929c865a27bd43f2544c979150137d` (2026-09-15, "SEP-41: permit additional event topics (#1994)"); repo master `62a67297ea14562ada30702d7e0f9d1cfbbfd2fa`. Interface and events as quoted in SPEC 5.1. Changelog: 0.4.1 clawback clarification, 0.5.0 data formats, 0.5.1 approve/transfer_from clarifications, 0.5.2 additional topics.

#### S-SEP57: SEP-57 [P]
`ecosystem/sep-0057.md`: Draft, version 0.4.0, updated 2026-09-08; latest commit `2b45c64ef4efee873a405fb261113b13bc381758` (2026-09-09, "SEP-57: Add muxed address event (#2013)"). Interface `RWAToken: TokenInterface`, events, hook semantics (changelog 0.3.0), `MuxedTransfer` (0.4.0).

#### S-OZ: OpenZeppelin/stellar-contracts [P]
Licence MIT (GitHub API and workspace `Cargo.toml`). Releases: v0.8.0 and v0.7.3 both published 2026-10-20; v0.8.0-rc.3 2026-06-16; v0.7.2 2026-06-09. Tag commits: v0.8.0 `ddc327eb92d63709436da3a8455f641c2d5476c5`, v0.7.3 `252b35fe1a39fc524499e97d43cfe4598247a4cd`, v0.7.0 `9e8df92a065bff9ffa595b3697f4bd3c243a6d02`. `soroban-sdk` per tag: v0.5.1 23.0.2; v0.6.0 23.4.0; v0.7.0 25.3.0; v0.7.3 26.1.0; v0.8.0 28.0.0. Packages: `access accounts confidential contract-utils fee-abstraction governance macros tokens zk-email`; `tokens/src`: `fungible non_fungible rwa vault`; fungible extensions: `allowlist blocklist burnable capped combinations total_supply votes`. crates.io `stellar-tokens` 0.8.0 (2026-10-20). Files read at v0.8.0: `fungible/mod.rs` (trait, errors 100-114, events: `Transfer` single-value, `MuxedTransfer`, `Approve`/`Mint` default map format), `extensions/allowlist/{mod,storage}.rs`, `extensions/blocklist/{mod,storage}.rs`, `extensions/burnable/mod.rs` (`Burn` default format), `extensions/total_supply/mod.rs` (`total_supply`), `rwa/mod.rs` (`RWAToken`, batch functions, unfreeze-before-forced-move docs, recover_balance event list).

#### S-SDK: soroban-sdk and Stellar CLI [P]
`stellar --version` -> `stellar 25.2.0 (28484880988199233a7e8e87c97cb12dac323cb3)`, `stellar-xdr 25.0.0`. `stellar contract init p` in a scratch directory (no deployment) wrote `soroban-sdk = "25"`. crates.io soroban-sdk: 25.3.2 (2026-07-21, rust-version 1.91) newest 25.x; 26.1.1, 27.0.6, 28.0.0, 29.0.1 stable and 30.0.0-rc.1 exist (list fetched 2026-10-31). Local source of 25.3.2 read for: `token::TokenInterface` (`#[contracttrait]`, `TokenClient`), `#[contractevent]` data formats (default map; `vec`; `single-value`), `testutils::Events::all` ("If the last contract invocation failed, no events are returned"), `MuxedAddress` API.

#### S-CRATES: crates.io API [P]
`stellar-tokens`, `stellar-contract-utils`, `stellar-access`, `stellar-macros` 0.8.0 published 2026-10-20 17:02 UTC. (The dependencies endpoint did not return usable data for 0.7.x/0.8.0 in this session; SDK lines per tag were read from `Cargo.toml` instead.)

### Not verified

* Whether OZ 0.7.0/0.7.3 build with `soroban-sdk` 25.3.2 on Rust 1.97.1 (INV-003).
* Licence of `stellar-protocol` text (no root LICENSE; GitHub reports none) [U].
* Behaviour of SAC and OZ for zero-amount/self-transfer (INV-009).
* Whether `soroban-sdk` 25.3.2's `Env` allows ledger sequence changes the way INV-010 assumes (API names unchecked).
* Any claim about deployed mainnet tokens; no mainnet contract was called.

### Added 2026-11-03 (census A3 and invariant tickets)

| Id | Source | Tag | Used for |
|---|---|---|---|
| S-A3 | `../zero-to-one-discovery/reports/SDF open issues build gaps.md` section 5a A3 | [S] research output | scope of the census |
| S-WB610 | github.com/stellar/wallet-backend/issues/610 and PR #764 (body read 2026-11-03) | [P] | CPAL (`CAS3FL6TLZKDGGSISDBWGGPXT3NRR4DYTZD7YOD3HMYO6LTJUVGRVEAM`) "mints shares without emitting an event"; PR hides it via YAML list |
| S-ETL467 | github.com/stellar/stellar-etl/issues/467 (open, updated 2026-09-18) | [P] | non-conforming token classes; "exclusion lists in monitoring" |
| S-HUBBLE-SEED | github.com/stellar/stellar-dbt-public `seeds/contract_token_balance_sources.csv`, `.yml`, `models/docs/seeds/contract_token_balance_sources.md` (read 2026-11-03; 25 rows; added #318 2026-09-08) | [P] | prior art; seed controls in the population; parser-column format of suggestions |
| S-VERIFY | github.com/stellar/go-stellar-sdk `processors/token_transfer/verify_events.go` (read 2026-11-03; last commit `990270d32e` 2026-10-14) | [P] | prior art; excludes contract holders |
| S-EXPERT | api.stellar.expert `/explorer/public/asset?sort=trustlines&order=desc&limit=200&cursor=…`, `/asset/<C…>`, `/contract/<C…>` (2026-11-03) | [V] vendor API | population, holder counts (`trustlines.total`); CPAL supply reported negative |
| S-DATALAKE | aws-public-blockchain.s3.us-east-2.amazonaws.com/v1.1/stellar/ledgers/pubnet/.config.json (2026-11-03): zstd, 1 ledger per batch, 64,000 batches per partition | [P] | ledger meta; object naming verified on ledger 65,290,000 (HTTP 200, 120,771 bytes) |
| S-RPC | mainnet.sorobanrpc.com, `getLatestLedger` 2026-11-03: sequence 65,290,109, protocol 29 | [P] | RPC reads |
| S-XDR28 | `soroban-env-common-29.0.2/Cargo.toml` pins `stellar-xdr = "=28.0.0"` (local registry, 2026-11-03) | [P] | XDR line for decoding protocol-29 meta |
| S-SEPCOMMITS | `gh api repos/stellar/stellar-protocol/commits?path=…` 2026-11-03: SEP-41 last commit still `4db3e802…` (2026-09-15), SEP-57 still `2b45c64e…` (2026-09-09) | [P] | catalogue still current |
| S-SDK-TESTUTILS | local source soroban-sdk 25.3.2: `Env::auths`, `testutils::Ledger::set_sequence_number`, `testutils::MuxedAddress::{generate,new}` (contract addresses cannot be muxed), `register_stellar_asset_contract_v2` | [P] | INV-008, INV-010, INV-011, INV-013 |

## Deploy and publish checklist (later phase)

Nothing in this file has been done. It is the checklist for the publishing phase, written so that phase is mechanical. Agents do not publish, deploy or push (programme rules); the user does, after review.

### 1. What gets published

| Artefact | Where | Name | Ready? |
|---|---|---|---|
| Static demo app (`web/dist/`) | Any static host (GitHub Pages, Cloudflare Pages, Netlify, S3 + CDN). Relative base (`base: './'`), no server, no env vars, no runtime network calls | e.g. `token-invariants.<domain>` | Builds offline from committed data (`pnpm build`) |
| Invariant packs (JSON) | Release assets of the GitHub repo, or a `packs/` directory in the docs site | `sep41-core.json`, `sep57-trex.json`, `oz-allowlist.json`, `oz-blocklist.json` (pack version 0.2.0, format 0.1.0, each with `contentHash`) | Exported by the CLI; golden-file versioning (INV-025) still TODO |
| `sik-token-invariants-spec` (catalogue + export) | crates.io | rename to a public name, e.g. `stellar-token-invariants-spec` | Code ready; `publish = false` in the workspace must be flipped per crate |
| `sik-token-invariants-harness` (runner, model, list and SEP-57 extensions) | crates.io (dev-dependency for token authors) | e.g. `stellar-token-invariants` | Code ready; depends on `soroban-sdk = "25"` with `testutils` |
| `token-invariants` CLI | crates.io (`cargo install`) and GitHub release binaries | `token-invariants` | `list`, `export`, `validate`, `schema` work offline; `run` drives a token on testnet (INV-022) |
| `token-census` | Not published as a crate at first; run from source | n/a | Read-only mainnet tool |
| Test subjects (`subject-min`, `subject-oz`) | **Never published.** Test fixtures with planted bugs | n/a | DEMO-ONLY |
| Optional GitHub Action | `uses: <owner>/token-invariants-action@v0` running a pack against a token crate's testutils build | not written | Future ticket (not in TASKS yet) |

### 2. Build commands

```sh
cd projects/token-invariants
bash scripts/check.sh                       # fmt, clippy -D warnings, tests, wasm build, census staleness, mutants
bash scripts/record-tests.sh                # fixtures/runs/tests.json
MUTANTS_JSON=fixtures/runs/mutants.json bash scripts/mutants.sh
bash scripts/demo-data.sh                   # web/src/data/*.json
cd web && pnpm install --frozen-lockfile && pnpm build   # -> web/dist/
```

Crates (per crate, after renaming and setting `publish = true`, `description`, `repository`, `readme`, `keywords`):

```sh
cargo publish -p <crate> --dry-run
cargo package -p <crate> --list             # check no fixtures/keys/target files are included
```

Order: spec, then harness, then cli.

### 3. Environment variables

None for the web app (static, no keys, no live calls). The census capture uses public endpoints only (`https://mainnet.sorobanrpc.com`, the AWS public data lake, Stellar Expert API); no API keys. CI for the crates needs no secrets beyond the registry token held by the user (`CARGO_REGISTRY_TOKEN`), which never enters this repository.

### 4. Before publishing

- [ ] Licence: Apache-2.0 headers present; OZ `stellar-tokens`/`stellar-contract-utils`/`stellar-macros`/`stellar-governance` 0.7.1 (MIT) are dependencies of the **test-only** `subject-oz` crate, not of anything published. Attribution rows proposed for `NOTICE` and `docs/THIRD_PARTY.md` (cross-project request in TASKS; G-LICENCE).
- [ ] `cargo deny check licenses` (INV-030, TODO).
- [ ] Golden export hashes and the pack version bump policy (INV-025, TODO) so consumers can pin packs.
- [ ] README and the web app say "not an audit, not a certification" (they do today).
- [ ] Re-run the census capture close to the publish date (`bash scripts/census.sh`, read-only, about 500 requests at <= 2 req/s) or keep the 2026-11-04 capture and its date label.
- [ ] Decide the OZ line: today the subjects pin OZ 0.7.1 because it shares `soroban-sdk` 25 with the CLI 25.2.0 template. Moving to OZ 0.8.0 means `soroban-sdk` 28 for the whole workspace (one ticket, rerun everything).

### 5. What must never go to mainnet

- No contract from this repository is deployed anywhere. `subject-min` and `subject-oz` are DEMO-ONLY test subjects with planted-bug features; they must never be deployed to mainnet or hold value (G-VALUE).
- `token-invariants run` (INV-022) refuses any network but testnet, generates its actor keys at run time and never stores them; the operator seed comes from an environment variable (G-SECRETS).
- The census is read-only: GET and JSON-RPC read methods only; it has no signing code path.
- The kit's shared demo token and its recorded run are in `fixtures/testnet/`.
