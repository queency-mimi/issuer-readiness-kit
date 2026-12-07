# holders-at-ledger

> Part of the [Issuer Readiness Kit](../../README.md). Written for the standalone project: see [how to read paths](../README.md#reading-the-per-tool-documents).

## Commands in this repository

Run from the repository root. Further down, the commands are as written for the standalone project; read their paths as the [docs index](../README.md#reading-the-per-tool-documents) explains.

```sh
cargo run -p sik-holders-at-ledger-cli -- verify fixtures/holders-at-ledger/golden/robovac-65290900.json
python3 -I scripts/holders-at-ledger/verify-snapshot.py fixtures/holders-at-ledger/golden/robovac-65290900.json
bash scripts/holders-at-ledger/check.sh   # this tool's crates and the Python verifier only
```

The CLI and the Python script share no code, so the snapshot hash is checked by two implementations. Read-only mainnet: the lake and state index it builds live in `.cache/`, which is never committed.

An open, ledger-exact, holder-complete, hash-verifiable record-date snapshot of a Stellar asset: classic trustlines, claimable balances, liquidity-pool reserves, and SAC / SEP-41 / SEP-57 contract-token balances, at ledger N or time T, reconciled to total supply, with a deterministic SHA-256 so a third party can re-run it and compare. Library plus CLI (Rust). Consumers: `dtc-kit/reconciliation` and Concord (`docs/ARCHITECTURE.md`). A time T is resolved only within the ledgers already indexed (`snapshot --index`); the standalone `resolve-time` command, which would look a time up from public sources, is not built.

**Status: investor MVP (2026-11-08), first working version 2026-11-04.** Demo: [Demo walkthrough](#demo-walkthrough); launch checklist: [Deploy and publish checklist](#deploy-and-publish-checklist-later-phase). Two parts. (1) **State at any past ledger** (idea A1, stellar-rpc#375): a ledger-entry version index built from the public Galexie lake answers `getLedgerEntries(keys, ledger=N)` through a library, the CLI and a local JSON-RPC server, and exports state at N as a soroban-ledger-snapshot file. (2) The **record-date holder snapshot** now runs on top of that index. Prior-art re-check 2026-11-04: partial overlap, not a stop. SDF's draft rs-soroban-sdk PR #1657 reads past-ledger state per key for fork testing, so the fork export is kept thin (see [Prior art](#prior-art)). No novelty claim is made. Nothing here signs or sends a transaction, holds a key, or needs a login.

## Read in this order

[Demo walkthrough](#demo-walkthrough) -> [Specification](#specification-normative) (normative; section 14 = state at ledger) -> [Architecture](#architecture) -> [Tasks](#tasks) (HAL-001..047) -> [Testing](#testing) -> [Risks](#risks) -> [Prior art](#prior-art) -> [Sources](#sources).

## Commands

```
cd projects/holders-at-ledger          # rust-toolchain.toml pins 1.97.1
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                 # offline; smoke tests included
bash scripts/check.sh                  # all of the above + the independent Python verifier

cargo run -q -p sik-holders-at-ledger-cli -- verify examples/holders-snapshot.example.json
cargo run -q -p sik-holders-at-ledger-cli -- lake-url 60559443
cargo run -q -p sik-holders-at-ledger-cli -- schema > /tmp/holders-snapshot.schema.json
python3 -I scripts/verify-snapshot.py examples/holders-snapshot.example.json   # independent hash + schema check
bash scripts/capture-resolver-vectors.sh   # network, read-only: 4 Stellar Expert GETs + 4 lake HEADs

# state at a past ledger (network, read-only; ~155 KB per ledger downloaded)
H=$(target/release/holders-at-ledger lake-head)
bash scripts/prefetch-lake.sh $((H-999)) $H .cache/lake 6        # optional parallel prefetch
target/release/holders-at-ledger index --db .cache/index.redb --from $((H-999)) --to $H --cache-dir .cache/lake
target/release/holders-at-ledger get-entries --db .cache/index.redb --ledger $((H-500)) account:G... trustline:G...:USDC:GA5Z...
target/release/holders-at-ledger serve --db .cache/index.redb --upstream https://mainnet.sorobanrpc.com   # JSON-RPC on 127.0.0.1:8001
target/release/holders-at-ledger compare-tip --db .cache/index.redb --out fixtures/state/tip-compare.json
target/release/holders-at-ledger fork --db .cache/index.redb --ledger N --contract C... --trustline G...:CODE:ISSUER --upstream https://mainnet.sorobanrpc.com --out snap.json
target/release/holders-at-ledger snapshot --asset CODE:ISSUER --at ledger:N --index .cache/index.redb --cache-dir .cache/lake [--assert-new|--baseline-csv F]
target/release/holders-at-ledger snapshot-batch --plan fixtures/explorer/plan.json --index .cache/index.redb --cache-dir .cache/lake --out-dir OUT
bash scripts/capture-explorer.sh    # the 49 explorer snapshots, each verified by Rust + Python (offline with .cache/)

# demo surfaces (Node >= 22.18, pnpm 10.22.0; offline from committed fixtures)
(cd web && pnpm install && pnpm test && pnpm build && pnpm preview)     # Snapshot Explorer, http://localhost:4173/
(cd site && pnpm install && pnpm build && pnpm preview)                 # docs, http://localhost:4321/
(cd fork-test && cargo test)        # loads fixtures/fork/*.json in soroban-sdk 29.0.1
```

## Status (2026-11-08)

| Piece | State |
|---|---|
| Lake fetch + cache (`hal_sources::http`, HAL-008) | works: anonymous GETs or a `file://` mirror, cache, size guard, newest-ledger listing |
| Decoding (`hal_sources::decode`, HAL-009) | works on pubnet protocol-29 and testnet protocol-30 ledgers: `stellar-xdr` =30.0.0, LedgerCloseMeta V0-V2, apply order in SPEC 14.1, **checked**: every STATE pre-image is compared with the rebuilt state. Rebuild of the 1,285-ledger index on 2026-11-08: 2,198,642 checks, 0 mismatches (HAL-052) |
| Version index (`hal_state::index`, HAL-040) | works: redb file, baseline records from pre-images, contiguous hash-chained appends, parallel fetch/decode. The window base `first - 1` has no stored header (HAL-049) |
| `getLedgerEntries` at N (HAL-041) | works: library, `get-entries`, `history`, `serve` (JSON-RPC). Keys the window never changed come from an upstream RPC only when provably unchanged, else `unresolved` |
| Tip check vs mainnet RPC (HAL-042) | **99 entries + 59 absences match, 0 mismatches**, 71 skipped (changed after head), 9 not comparable (RPC 175 ledgers ahead), 2 unresolved. Re-run 2026-11-08 on a fresh 250-ledger index (65,375,448-65,375,697) built with the final decoder, 448,406 pre-image checks, 0 mismatches. It is a separate index from the 1,285-ledger one behind the explorer snapshots. The 2026-11-04 capture (189 of 189, earlier decoder order) is archived in `fixtures/state/archive/` (`fixtures/state/tip-compare.json`) |
| Fork export (HAL-044) | works: soroban-ledger-snapshot 29.0.1 JSON; `fork-test/` loads a real 118-entry pubnet fork, 5 SAC balances equal HAL's. Never-changed contract keys need `--key` (HAL-046) |
| Record-date snapshot (HAL-019 over the index) | works for classic assets + SAC balances, claimable balances, pool reserves, RC-01..03. **49 real snapshots of 8 assets** in `fixtures/explorer/`: 45 `exact` (robovac asserted new; 5 assets of a new issuer, proven), 4 `unreconciled` (USDC, AQUA predate the window). Rust and Python verifiers agree on all 49 |
| Custom tokens and testnet (HAL-017/018/022/031, first slice) | works for OpenZeppelin `stellar-tokens` v0.7 storage only, with `--network testnet`. The kit's demo token at the 2026-12-02 record-date capture instant: `exact`, RC-01..04 pass ([`fixtures/testnet/record-date/`](../../fixtures/testnet/record-date/)) |
| Batch snapshots (HAL-048) | works: `snapshot-batch`, one key scan + one event scan; same documents as single runs (tested). 49 snapshots in 98 s wall with a warm cache |
| Snapshot Explorer `web/` (HAL-050) | works: Vite + React + TS strict + Tailwind v4, kit design; real fixtures only, every figure with provenance; in-browser re-verification (third verifier, 7 tests); tamper demo; optional labelled live Horizon read |
| Docs site `site/` (HAL-051) | works: Astro 7.4.2 + Starlight 0.42.7, kit theme, 12 pages |
| Stubs (exit 70 or a stated error, never a guess) | `resolve-time` (HAL-004..006), other custom-token layouts and per-holder event derivation (HAL-017), look-through output (HAL-015), RC-05..06 (HAL-020/023), BigQuery/Hubble baseline (HAL-010/011, needs a login), baseline-free completeness (HAL-012), native XLM (HAL-035), `snapshot` without `--index` |
| Not checked | protocol < 23 meta ordering on real data; evicted/archived entries against RPC; contract-code and config-setting keys in the tip check; holder lists vs Stellar Expert at the same head (HAL-026) |
| Dependencies | `cargo audit` 2026-11-08 on the workspace: no vulnerabilities after bumping `zstd` 0.13.3 to 0.13.4 (RUSTSEC-2026-0391, stream-reuse data leak). `fork-test/` (test harness only, not shipped) still reports RUSTSEC-2026-0387 on `crypto-bigint` 0.5.5, pulled in by soroban-sdk 29.0.1; not fixable here (see [Risks](#risks) HAL-R20). npm dependencies were not audited (registry unreachable from the build machine); all are exact-pinned with lockfiles. Re-run 2026-12-07: `serde_json` and `url` updated to patched releases; `crypto-bigint` 0.5.5 and `curve25519-dalek` still reported (see [Risks](#risks) HAL-R20) |
| Not done (later phase) | hosting, crates.io publishing (`publish = false`), release binaries, external review ([Deploy and publish checklist](#deploy-and-publish-checklist-later-phase)) |

## Measured [P] (2026-11-03/04, Intel i5-6300U, 4 cores, shared with other build agents, load average ~40)

| What | Result |
|---|---|
| Window indexed | pubnet ledgers 65,289,616-65,290,900 (1,285 ledgers, protocol 29), built from the public lake in two runs (1,000 + 285) |
| Per ledger (1,000-ledger run) | 155 KB compressed object, 276 transactions, 3,911 entry changes, 1,532 stored versions |
| CPU | 189 s user + 54 s system for 1,000 ledgers (4 workers): **~0.24 s CPU per ledger** for zstd + XDR decode + indexing. 20-ledger slice: 2.9 s user, ~0.15 s per ledger |
| Wall time | 57 min for 1,000 ledgers from a warm cache. The redb writes took 52 min of that (I/O on a shared disk at load ~40). Per-ledger decode wall time was p50 0.94 s and p95 3.7 s, inflated by contention; the CPU line above is the honest cost |
| Index size | 1.08 GB for 1,000 ledgers: **~1.08 MB per ledger, ~700 B per version** (values are uncompressed XDR). Max RSS 884 MB (4 workers, batch 50) |
| Download | 1,000 objects (155 MB) in 65 min with 6 parallel GETs on a shared link (~40 KB/s); 60 objects in 42 s later (~220 KB/s) |
| Pre-image check | 1,000-ledger run: 1,682,236 checks, 0 mismatches, 0 unknown baselines. The protocol-23 ordering rules (SPEC 14.1/14.2) were found on other windows. With the final decoder, three windows (65,290,000-019, 65,290,600-640 and 65,293,142-201) give 0 mismatches in 189,853 checks, plus 3 parallel-TTL pre-images. The 1,285-ledger index in `.cache/` was rebuilt on 2026-11-08 with the final order (HAL-052: 2,198,642 checks, 0 mismatches), so this caveat no longer applies to it |
| Tip check | see Status: 0 mismatches against mainnet RPC (2026-11-08, fresh 250-ledger index; 13 min 46 s wall to build on the loaded machine) |
| Record-date snapshot | robovac at 65,290,900: `exact`, 1 holder, RC-03 net mint 1,000,080,000,000 over the window; 5,542 candidate keys; most of the run time is the RC-03 event re-scan of 1,285 cached ledgers |
| Fork | `fixtures/fork/usdc-sac-65293391.json`: 118 entries (116 from the index, 2 from upstream), 158 KB; loads in soroban-sdk 29.0.1; 5 SAC balances (3 G via trustlines, 2 C) equal HAL's |

**Scaling [E]** (linear extrapolation of the 1,000-ledger numbers; not measured): one day is ~15,400 ledgers at the observed ~5.6 s close time. That is ~2.4 GB of lake objects, ~17 GB of index and ~1 CPU-hour. A 7-day window (~108,000 ledgers) is ~17 GB of objects, ~115 GB of index and ~7 CPU-hours. The index grows with activity (changes), not with total state. Value compression and pruning are HAL-045. For comparison, stellar-rpc#375 quotes 77 GB of memory and 112 GB of buckets for 7 days of snapshots [S: issue comment, not re-measured].

## For other projects (e.g. #6 sim-accuracy)

Past state, read-only, for any key changed inside the indexed window:

* **Library** (Rust, same workspace or path dependency `sik-holders-at-ledger-state`):
  ```rust
  let idx = hal_state::StateIndex::open(Path::new(".cache/index.redb"))?;
  let up = hal_state::rpc_client::RpcClient::new("https://mainnet.sorobanrpc.com"); // optional
  // RPC-shaped answer at ledger N (base64 LedgerKey XDR in, LedgerEntryData XDR out):
  let r = hal_state::get_ledger_entries(&idx, &keys_b64, Some(n), Some(&up))?;   // r.entries / r.absent / r.unresolved
  // or typed: Vec<hal_state::query::At> for Vec<stellar_xdr::LedgerKey> (stellar-xdr =28.0.0)
  let at = hal_state::query::resolve(&idx, &keys, n, Some(&up))?;
  ```
* **JSON-RPC**: `holders-at-ledger serve --db .cache/index.redb --upstream https://mainnet.sorobanrpc.com` and then POST `{"jsonrpc":"2.0","id":1,"method":"getLedgerEntries","params":{"keys":[...],"ledger":N}}` to `http://127.0.0.1:8001`. The response is Stellar RPC's shape plus `ledger`, `absent` and `unresolved`.
* **CLI**: `holders-at-ledger get-entries --db .cache/index.redb --ledger N --upstream URL KEY...`.

"State at N" means after ledger N closed. To simulate a transaction that landed in ledger L, ask for `ledger = L - 1`. That still ignores earlier transactions in the same ledger; intra-ledger state is not exposed yet. The queryable range is `[first-1, last]` (`getHealth`). Keys never changed in the window come from the upstream only when provably unchanged; otherwise they are listed in `unresolved`, never guessed. One process opens an index file at a time (redb lock), so share an index through `serve`.


## Layout

```
crates/{core,time,sources,assets,reconcile,state,cli}   see ARCHITECTURE.md
fork-test/      separate soroban-sdk 29.0.1 workspace that loads fork exports
drafts/         unsent text for the user (G-OUTREACH)
schemas/        HoldersSnapshot JSON Schema
examples/       synthetic sealed and unsealed snapshots (labelled synthetic)
fixtures/       captured data with *.provenance.json (time/resolver-vectors.json captured 2026-10-31)
scripts/        check.sh, verify-snapshot.py, capture-*.sh (incl. capture-explorer.sh), gen-strkey-vectors.py
fixtures/explorer/  plan.json + 49 real pubnet snapshots + manifest + provenance (snapshot-batch, 2026-11-08)
web/            Snapshot Explorer (Vite + React + TS + Tailwind v4); data from fixtures via `pnpm demo:data`
site/           developer docs (Astro + Starlight, kit theme)
```

## Output contract (summary; SPEC section 3 is normative)

`{ schemaVersion, kind, network, asset, at{ledgerSequence, closedAt, closedAtUnix}, holders[], lookThrough?, coverage{account, contract, claimableBalance, liquidityPool}, reconciliation{status, holdersSum, referenceSupply?, delta?, checks[]}, provenance?, holdersHash, snapshotHash }`. Amounts are decimal strings. `reconciliation.status` is `exact` only when every holder class is included and an independent supply reference matches to the unit.

## Verified on

2026-11-08 (fix pass after the independent audit), same machine: `zstd` bumped to =0.13.4 (RUSTSEC-2026-0391), `cargo audit` on the workspace clean, `cargo fmt --check` clean, `cargo clippy -D warnings` clean, `cargo test --workspace` 63 passed 0 failed; `snapshot-batch` over the cached lake re-run with the new binary into a scratch dir: all 49 snapshot files and the manifest byte-identical to the committed ones; tip check re-run on a fresh 250-ledger index (0 mismatches, see Status); `web`: `pnpm test` 7 passed, `pnpm build` clean; `site`: `pnpm build` 12 pages. Browser run (system Chrome via Playwright, light and dark, 1440 px and 375 px): USDC table pages at 100 rows (explorer DOM 1,244 nodes), chart titled partial, Verify all 49 gives 49 of 49 in 1.7 s on a quiet machine, no console errors, no failed requests, no external requests, no horizontal scroll. Network this session, read-only: lake GETs for the 250-ledger index, mainnet RPC `getLedgerEntries` for the tip check. Screenshots: `docs/screenshots/fix-*.png`.

2026-11-08 (MVP session), same machine, load average 5-27 from another build job: `cargo fmt --check` clean, `cargo clippy --workspace --all-targets -D warnings` clean, `cargo test --workspace` green (see TESTING.md for counts), `web`: `pnpm test` 7 passed and `pnpm build` clean, `site`: `pnpm build` 12 pages. Network this session, read-only: none for the snapshots (index rebuilt and snapshots taken from the cached lake objects); 2 Horizon GETs to check the explorer's live-read parsing.

2026-11-04, Fedora Linux (kernel 7.1.4), Rust 1.97.1, shared machine (load average 10-40 from other build agents):

* `nice -n 10 bash scripts/check.sh` -> exit 0 in 61 s (warm). fmt clean, clippy `-D warnings` clean, **58 tests passed, 0 failed** (core 16, assets 11, sources 8, state 7 over the real 20-ledger slice, cli 7, reconcile 5, time 4), Python verifier ok.
* `cd fork-test && cargo test` -> 1 passed (soroban-sdk 29.0.1 loads `fixtures/fork/usdc-sac-65293391.json`).
* `holders-at-ledger verify fixtures/golden/robovac-65290900.json` and `python3 -I scripts/verify-snapshot.py` on the same file -> ok, `sha256:619a9a01...a24bec`, identical across two runs on different builds.
* Network, read-only: public lake GETs (about 1,600 objects), mainnet RPC `getLedgerEntries` (tip check, fork upstream), 1 Stellar Expert listing (picking the golden asset). Nothing was signed or sent.
* Not run: BigQuery (login), `cargo deny` (HAL-035), live `#[ignore]` resolver tests (resolvers are still stubs).

### Earlier scaffold verification (2026-10-31)


2026-10-31, Fedora Linux (kernel 7.1.4), Rust 1.97.1 (`cargo 1.97.1 (c980f4866 2026-06-30)`), Stellar CLI 25.2.0 present but not needed:

* `bash scripts/check.sh` -> exit 0. It ran `cargo fmt --all -- --check` (clean), `cargo clippy --workspace --all-targets -- -D warnings` (clean), `cargo test --workspace` (**39 passed, 0 failed**: core 16, assets 5, reconcile 5, time 4, sources 2, cli integration 7) and `python3 -I scripts/verify-snapshot.py examples/holders-snapshot.example.json` (`schema: ok`, `holdersHash: ok`, `snapshotHash: ok`).
* `cargo check --workspace --all-targets` -> ok.
* Example hash `sha256:6259f52a8930543279a7f6339c7d7285643a3e1584493581fdc79b6ae37612bd` reproduced by Rust (`verify`) and by the Python verifier.
* Network, read-only: `bash scripts/capture-resolver-vectors.sh` -> wrote `fixtures/time/resolver-vectors.json`; the layout, Stellar Expert and Hubble-docs facts in [Sources](#sources) were checked the same day.
* Not run: anything needing a Google Cloud login (BigQuery), live resolver/lake integration tests (not written yet), lake body downloads (none were made), `cargo deny` (HAL-035).
* A cold `cargo test --workspace` took about 3 minutes here because `jsonschema` (dev-dependency of the CLI tests) compiles regex engines; the CLI integration tests then take about 20 s.

## Contents of this file

The project documents that were once separate files (SPEC, TASKS and the others) are the sections below: [Demo walkthrough](#demo-walkthrough) · [Specification (normative)](#specification-normative) · [Architecture](#architecture) · [Tasks](#tasks) · [Testing](#testing) · [Risks](#risks) · [Prior art](#prior-art) · [Sources](#sources) · [Deploy and publish checklist (later phase)](#deploy-and-publish-checklist-later-phase)


## Demo walkthrough

Two surfaces: the **Snapshot Explorer** (`web/`, the investor demo) and the **developer docs** (`site/`). Both build offline from files committed in this directory. Nothing in the demo signs or sends a transaction; the only network call is an optional, button-triggered read of public Horizon.

### 1. Run it from a clean checkout

Needs Node >= 22.18 and pnpm 10.22.0. No Rust is needed to show the demo: the snapshots are committed in `fixtures/explorer/`.

```sh
cd projects/holders-at-ledger/web
pnpm install                 # pinned lockfile; `--offline` works when the pnpm store has the packages
pnpm test                    # 7 tests: browser verifier vs all 49 committed snapshots
pnpm build                   # runs `pnpm demo:data` (fixtures -> src/data/catalog.json + public/data/), tsc, vite build
pnpm preview                 # http://localhost:4173/
```

Docs site:

```sh
cd projects/holders-at-ledger/site
pnpm install && pnpm build && pnpm preview   # http://localhost:4321/
```

The page must be served over http(s) (not opened as a file): it fetches the snapshot files, and WebCrypto needs a secure context (`localhost` counts).

#### Optional: regenerate the data with the Rust CLI

Only needed to show the pipeline itself. Needs Rust 1.97.1 and either the local `.cache/` (index + lake objects, 1.3 GB, not committed) or a fresh download.

```sh
cd projects/holders-at-ledger
cargo build --release -p sik-holders-at-ledger-cli                     # ~3-6 min on a 4-core laptop
# index the demo window (network, read-only: 1,285 anonymous GETs, ~200 MB; skip if .cache/ exists)
target/release/holders-at-ledger index --db .cache/index.redb --from 65289616 --to 65290900 --cache-dir .cache/lake
bash scripts/capture-explorer.sh      # 49 snapshots in one pass, each verified by Rust and Python
(cd web && pnpm build)
```

The lake keeps every ledger, so the same window can be rebuilt later; the hashes in `fixtures/explorer/snapshots/manifest.json` must come out identical.

### 2. Investor demo script (4 minutes)

Open `http://localhost:4173/`. Light or dark theme both work (toggle top right).

**0:00 Problem, in one line (hero).** "Every dividend, vote or airdrop on a tokenised asset needs the list of who held it at a record date. On Stellar today you get current holders, or day-level tables behind a cloud login. This tool gives you the list at an exact ledger, proves it adds up, and seals it so anyone can check it."
Point at the gate badges: mainnet read-only, unaudited, G-VALUE closed. "It never signs anything."

**0:30 Signature figure (hero panel, right).** "We rebuild past ledger state from the public archive. On 2026-11-08 we built a fresh 250-ledger index with the current decoder, sampled 158 answers at its head and compared them with Stellar's own RPC: zero mismatches." Point at the chip: recorded capture, ledger 65,375,697, 2026-11-08. Say plainly that this is a separate small index from the one behind the snapshots (the footnote says so); the snapshot index itself is checked by 2,198,642 pre-image comparisons, shown in the Evidence section.

**0:50 Explorer: an exact snapshot.** Click **Open explorer**. `robovac` is selected (an asset created during our window).
* Click ledger chips **65,290,884 -> 65,290,886 -> 65,290,887**: 0 holders, then a trustline with 0, then 1 holder with 100,008 after the mint. The chart steps up.
* Green banner: **Reconciliation: Exact**. "The holders sum equals an independent figure, the contract's mint and burn events, to the last unit (0.0000001). Delta 0."
* Coverage: all four holder classes included. Checks RC-01..03 pass; RC-04..06 are honestly marked "not built yet" with ticket ids.

**1:40 Re-verify in the browser.** Scroll to **Re-verify this file**. "This page just downloaded the file and recomputed both SHA-256 hashes itself, with code that shares nothing with our Rust tool." All five rows Pass.
Tick **Add 1 stroop to the first holder**: both hashes, the sum and coverage turn to Fail. "Change one ten-millionth of a token and the seal breaks." Untick it.

**2:20 Proven completeness.** Click **ADA** (issuer GDZ4...TC6Y; note the line under the list: these codes reuse famous names but come from an unrelated issuer). "Here the issuer account itself was created inside our window, so completeness is proven, not asserted." Banner: Exact. Chart: holders appear at 65,290,700.

**2:45 The honest refusal.** Click **USDC** (Circle). Amber banner: **Unreconciled**. "USDC existed long before our two-hour window. We can prove 4,216 balances at this ledger, but not the holders who did not move, so the tool refuses to call it complete, and seals that refusal in the file." Reference supply and delta show **Unknown** with the reason.
Optional: scroll to **Compare with the network now**, click **Read now**. Live read from Horizon shows about 2.5 million authorized USDC trustlines (figure varies). "That gap is exactly why we say unreconciled. Closing it needs a baseline snapshot at the window start: our top roadmap item."

**3:30 Evidence.** Click **Evidence** in the nav. Five rows, each with its own recorded source: RPC tip check, 2,198,642 pre-image checks with 0 mismatches, the same hash from two independent runs, three verifiers agreeing on all 49 files, and past state loading in Soroban's test environment. Click **Verify all 49 here** (1.7 s on a quiet machine, 2026-11-08; 37 s when the CPU is busy with other jobs, because the 570 KB USDC file dominates and the hashing is in the page. A live counter shows progress). Then the four "Not yet available" cards: what is not built, with ticket ids.

**4:00 Close.** "Open source, Apache-2.0, a Rust library, CLI and JSON-RPC server. Developer docs are in the second site." Optionally open `http://localhost:4321/` and show the Quickstart.

#### Questions you may get

* *Why only two hours of data?* Disk on the build machine: 1,285 ledgers is 1.08 GB of index. One day is about 17 GB by linear extrapolation [E]; compression and pruning are planned (HAL-045).
* *Why are the exact examples tiny assets?* Because only assets born inside the window can be proven complete without a baseline. That is the rule working, not a gap in the demo.
* *Is anything here live?* Only the Horizon read in "Compare with the network now", labelled Live read with its ledger. Everything else is a recorded capture with ledger and date.

## Specification (normative)

Status: scaffold, schema version 1.0.0 (2026-10-31). Words MUST / SHOULD follow RFC 2119. Fact tags: [P] primary source read by the scaffold agent on the stated date, [S] secondary, [V] vendor, [I] inference, [E] estimate, [U] unverified (a spike ticket is named). Primary-source evidence is in [Sources](#sources).

### 0. What this is, and is not

`holders-at-ledger` (HAL) produces a **HoldersSnapshot**: the complete list of holders of one Stellar asset, with exact balances, as of the ledger state after ledger N (or the ledger current at time T), reconciled against total supply, with a deterministic hash so a third party can re-run it and get byte-identical output.

It is a library plus CLI. It is **not** a service, not a payout engine, holds no keys, writes nothing to any chain. Consumers: `dtc-kit/reconciliation` (participant-side reconciliation) and Concord (external) per `docs/ARCHITECTURE.md` "Cross-project contracts".

Out of scope for v1 (section 12): look-through of contracts that hold for others (vaults, AMM pairs, lending pools), entitlement/payout math, tax/withholding, identity of holders, SEP-8 approvals, testnet lake layout, history before ledger 2.

### 1. Inputs

| Input | Form | Notes |
|---|---|---|
| asset | `native` \| `CODE:G...` \| `C...` | Parsed by `AssetId::parse`; canonical string is round-trip stable. A `C...` may be a SAC or a custom token (classified, HAL-018). |
| point in time | `ledger:N` \| `@<unix>` \| `YYYY-MM-DDTHH:MM:SSZ` | Date-only input is **rejected** (`E_INVALID_ARGUMENT`): it hides a close-of-business choice. |
| baseline | Hubble-derived CSV + sidecar (7.1), or `none` with `--from-ledger` | `none` is valid only when the asset has no state before `--from-ledger` (7.4). |
| lake | public Galexie lake (5.1) or a local mirror | Read-only, anonymous. |

**Point-in-time semantics.** For a ledger N, the snapshot is the ledger state after N closed (equivalently, as of the `ledgerHeader` closing N). For an instant T, N is the **greatest ledger whose close time is <= T** (section 6). A ledger closing exactly at T is included. [P: matches Stellar Expert behaviour measured 2026-10-31, SOURCES S-SE-1]

### 2. Pipeline (informative; modules in ARCHITECTURE.md)

1. Resolve time -> ledger N (`hal-time`).
2. Choose baseline day D-1 (the last full day before N) -> baseline state as of ledger B (`hal-sources`).
3. Replay ledgers B+1..N from the lake, decoding ledger-entry changes (`hal-sources`).
4. Per holder class, fold baseline + changes into holders (`hal-assets`).
5. Reconcile to supply, assemble, canonicalise, hash (`hal-reconcile`, `hal-core`).

### 3. `HoldersSnapshot` document

The JSON Schema (draft 2020-12) is `schemas/holders-snapshot.schema.json`, `$id` `urn:sik:holders-at-ledger:schema:holders-snapshot:1.0.0`. It is authoritative for shape; this section is authoritative for meaning. Members are camelCase. `additionalProperties: false` everywhere except `provenance`.

#### 3.1 Versioning

`schemaVersion` is semver. Patch: wording only. Minor: new optional members (a minor bump changes the schema `$id`; consumers pin the major and MUST reject documents with members their pinned schema does not define, because `additionalProperties` is false). Major: breaking. `schemaVersion` is part of the hash preimage, so a document can never be re-labelled.

#### 3.2 `network`

`{ "name": "public"|"testnet", "passphrase": "<exact passphrase>" }`. v1 implements `public` only; `testnet` is reserved (HAL-031).

#### 3.3 `asset`

| Member | Meaning |
|---|---|
| `type` | `native`, `classic`, `contract` |
| `canonical` | `native`, `CODE:ISSUER`, or `C...` |
| `code`, `issuer` | classic only |
| `contractId` | contract only |
| `decimals` | 7 for native and classic (fixed by the protocol); for contract tokens read from the contract (`decimals()`), recorded, never inferred |

A classic asset and its SAC are the **same asset** here: one snapshot covers trustline holders (`G`) and SAC balance holders (`C`). Asking for the SAC's `C...` address of a classic asset is accepted and canonicalised to the classic form (HAL-018). [I: SAC balances for `G` holders live on trustlines; `C` holders on SAC contract data. SOURCES S-NOTE-P015 item "Classic-asset-as-SAC rules".]

#### 3.4 `at`

`{ ledgerSequence, closedAt, closedAtUnix }`. `closedAt` is RFC 3339 UTC with `Z`, whole seconds, and MUST equal `closedAtUnix` rendered. Both come from the ledger header of N, not from the user's request (the request goes in `provenance.requested`).

#### 3.5 `holders`

Array of:

```
{ address, holderType, balance, trustlineFlags?, claimants?, poolTotalShares? }
```

* `address`: `G` (account), `C` (contract), `B` (claimable balance id, SEP-23 strkey), `L` (liquidity pool id, SEP-23 strkey). Muxed `M...` never appears: balances belong to the base `G`.
* `holderType`: `account` | `contract` | `claimable_balance` | `liquidity_pool`.
* `balance`: decimal string, base units, **> 0** (zero balances omitted; a trustline with 0 balance is not a holder).
* `trustlineFlags` (account holders of a classic asset only): raw flags, 1 authorized, 2 authorized-to-maintain-liabilities, 4 clawback-enabled. Absent for native. Unauthorised trustlines (flags 0) **are** listed: they hold balance; consumers decide eligibility.
* `claimants` (claimable balance only): destination `G` and base64 XDR of the `ClaimPredicate` for each claimant, in ledger order. HAL does not evaluate predicates.
* `poolTotalShares` (liquidity pool only): total shares outstanding at N.

**Ordering and uniqueness.** `holders` MUST be sorted ascending by `address` compared as byte strings (ASCII), and addresses MUST be unique. (`E_DUPLICATE_HOLDER`.) Since the leading character is part of the address, the effective order is `B`, `C`, `G`, `L`.

**What "holder" means per class** (the holder-completeness rule, 5):

| holderType | What it is | Why it is a holder |
|---|---|---|
| account | `G` account with a trustline (or, for native, an account) | balance in the trustline entry, including amounts reserved by open DEX offers (liabilities do not reduce `balance`) |
| contract | `C` address with a SAC or token balance | SAC contract-data `Balance` entry, or custom-token storage/events |
| claimable_balance | an entry holding the asset | the asset is out of circulation in a trustline but in supply; the entitled party is undetermined (claimants hold a conditional right) |
| liquidity_pool | pool `L` holding the asset as reserve | the asset in a pool's reserve is in supply; pool-share holders are *not* holders of the asset (they hold `pool_share` trustlines of a different asset) |

#### 3.6 `coverage` and `reconciliation`

`coverage` has one entry per holder class (`account`, `contract`, `claimableBalance`, `liquidityPool`): `{ included, count, sum, reason? }`. `count` and `sum` are derived from `holders` and MUST match them (`E_SCHEMA_VIOLATION` otherwise). `included: false` requires a `reason` and means the class was **not resolved** in this run.

`reconciliation`: `{ status, holdersSum, referenceSupply?, referenceMethod?, delta?, checks[] }`.

* `holdersSum` = sum of all `holders[].balance`.
* `referenceSupply` = the independent total supply chosen by priority: `contract_total_supply` (10.3, RC-04) > `event_delta` (10.2, RC-03) > `external_current` (10.5, RC-05). `referenceMethod` names which.
* `delta` = `holdersSum - referenceSupply`, signed decimal string.
* `status`:
  * `exact`: a reference supply exists, `delta == "0"`, **every class is included**, and no check has status `fail`;
  * `mismatch`: a reference exists and either `delta != 0` or a check failed;
  * `unreconciled`: no reference supply, or any class excluded.
* **Invariant (schema-enforced):** an excluded class can never produce `exact`; `exact` requires `referenceSupply`, `referenceMethod` and `delta == "0"`.
* `checks`: `{ id, status }` with `id` in `RC-01..RC-06` (section 10), sorted by id; `status` in `pass|fail|skipped`. No free text here: diagnostics go to `provenance` so the hashed content stays method-independent.

#### 3.7 `lookThrough` (optional derived view)

When requested (`--look-through`), the reserves held by liquidity pools are apportioned to pool-share holders using rule `pro-rata-floor-largest-remainder/1` (implemented and tested in `hal-assets`): each shareholder gets `floor(reserve * shares / totalShares)`; the leftover units go one each to the holders with the largest remainder `(reserve*shares) mod totalShares`, ties to the byte-wise smaller address; the result sums to `reserve` exactly. Shape: `{ method, pools: [{ poolId, reserve, totalShares, shareholders: [{ address, shares, amount }] }] }`, pools sorted by `poolId`, shareholders by `address`. It is part of the hash when present. `holders` stays the exact-custody view and reconciles without it. [I: record-date entitlement usually wants look-through; custody accounting wants the pool as holder; v1 gives both without conflating them.]

#### 3.8 Hash members

`holdersHash` and `snapshotHash`: section 4. Both are required in the schema; the CLI `seal` fills them.

#### 3.9 `provenance` (not hashed)

Free-form object. Recommended members: `generator {name, version}`, `generatedAt`, `requested {kind, value}`, `resolver {method, endpoint, answer}`, `baseline {source, asOfLedger, asOfDate, query}`, `replay {fromLedger, toLedger, ledgersRead, lakeCoreVersions}`, `diagnostics []`. It MUST NOT influence any hashed member. Two honest runs by different methods differ here and nowhere else.

### 4. Canonical form and hashes

#### 4.1 Canonical JSON v1

A subset of RFC 8785 (JCS) sufficient for this schema:

1. UTF-8, no byte-order mark, no insignificant whitespace.
2. Object members sorted by the UTF-16 code units of their names, ascending, no duplicate names.
3. Arrays keep their order (the schema fixes the order of `holders`, `checks`, `pools`, `shareholders`, `claimants`).
4. Numbers are integers only, written in minimal decimal form; no fraction, exponent or `-0`. Amounts are **strings**, never numbers.
5. `null` is not allowed: omit absent members.
6. Strings: escape `"` `\` and C0 controls (`\b \t \n \f \r`, others as `\u00xx` lower-case); everything else literal (no `\u` escaping of non-ASCII or DEL). No Unicode normalisation.

Canonicalisation errors: `E_NON_CANONICAL_VALUE`.

#### 4.2 Hash definition

```
digest(x)       = "sha256:" + lowercase_hex( SHA-256( canonical_json(x) ) )
holdersHash     = digest( document.holders )
snapshotHash    = digest( document without the top-level members
                          "provenance", "holdersHash", "snapshotHash" )
```

Everything else, including `schemaVersion`, `network`, `asset`, `at`, `coverage`, `reconciliation` and `lookThrough`, is inside `snapshotHash`. Output files SHOULD be written in canonical form plus a trailing newline for archival, but verification MUST re-canonicalise and never hash raw file bytes.

#### 4.3 Test vectors

* `digest({}) = sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a` (SHA-256 of the two bytes `{}`; checked with `sha256sum`).
* `examples/holders-snapshot.example.json`: `snapshotHash = sha256:6259f52a8930543279a7f6339c7d7285643a3e1584493581fdc79b6ae37612bd`, reproduced by the Rust CLI (`holders-at-ledger verify`) **and** by the independent Python verifier `scripts/verify-snapshot.py` (2026-10-31). The example is synthetic; see its `provenance.note`.

### 5. Holder resolution rules

#### 5.1 The ledger lake (layout facts) [P, 2026-10-31]

* Bucket `aws-public-blockchain` (AWS Open Data), anonymous HTTPS `https://aws-public-blockchain.s3.amazonaws.com/`. Prefix `v1.1/stellar/ledgers/pubnet/`, `.config.json` = `{"networkPassphrase":"Public Global Stellar Network ; September 2015","version":"1.0","compression":"zstd","ledgersPerBatch":1,"batchesPerPartition":64000}`.
* Object key: `v1.1/stellar/ledgers/pubnet/<PART>--<start>-<end>/<FILE>--<seq>.xdr.zst` where `start = floor(seq/64000)*64000`, `end = start+63999`, `PART = %08X of (0xFFFFFFFF - start)`, `FILE = %08X of (0xFFFFFFFF - seq)`. The reversed numbering makes S3 listings return the newest partition and ledger first. Implemented and tested in `hal-core::lake`.
* First object is ledger **2**; ledgers 0 and 1 return HTTP 404.
* Body: one zstd-compressed `LedgerCloseMetaBatch` per ledger (~100-170 KB compressed). HEAD of an object returns S3 user metadata including `x-amz-meta-start-ledger`, `x-amz-meta-end-ledger`, `x-amz-meta-start-ledger-close-time` and `x-amz-meta-end-ledger-close-time` (unix seconds), `x-amz-meta-protocol-version`, `x-amz-meta-core-version`. **The close time can therefore be read without downloading the body**; this is the basis of the lake bisection resolver (6.3).
* Newest ledger = the first key under the first (newest) partition prefix of a delimiter listing. Observed lag to Horizon: 3 ledgers on one sample (HAL-008 measures it properly) [U: distribution].
* Testnet uses a different, date-prefixed layout (`ledgers/testnet/2025-06-18/...`) and has no root `.config.json`: out of scope (HAL-031) [U].

#### 5.2 Classic assets and their SAC

Holders of `CODE:ISSUER` at N:

1. every trustline entry for the asset with balance > 0 (`account`);
2. every SAC contract-data `Balance` entry with amount > 0 whose contract id is the SAC id of the asset (`contract`); the SAC id is derived from the network id and the asset (`HashIdPreimage::ContractId(FromAsset)`; HAL-016);
3. every claimable balance entry whose asset is the asset (`claimable_balance`);
4. every liquidity pool whose reserve A or B is the asset, with that reserve as balance (`liquidity_pool`).

The **issuer is not a holder** (it has no trustline to itself; issuing is not a balance). Total supply of a classic asset is by definition the sum over 1-4. For `native`, replace 1 by account entries (balance includes reserves; HAL reports the entry balance, not spendable). [I]

#### 5.3 Trustlines and flags

Include unauthorised and "maintain liabilities" trustlines with their raw `flags`. Amounts reserved by open offers are part of `balance` (the balance is unchanged until a trade executes) so no separate bucket exists; HAL does not report liabilities. [I: matches the Hubble column semantics; to be confirmed against an offer-heavy account in HAL-013.]

#### 5.4 Claimable balances

Hubble has **no claimable-balance snapshot table**, only `claimable_balances_current` [P: stellar-docs silver listing, SOURCES S-HUBBLE-1]. Therefore a claimable balance created before the baseline date and still open at N cannot come from the baseline. Resolution: HAL-012/HAL-014 decide between (a) deriving claimable balances from the lake across the asset's life, (b) a one-time per-asset claimable index export, (c) accepting `unreconciled` with the class excluded. Until decided, the class is **excluded with a reason** and the snapshot cannot be `exact`.

#### 5.5 Liquidity pools

Reserves come from the `LiquidityPoolEntry` (`reserveA`, `reserveB`, `totalPoolShares`). Pool share holders are trustlines with a `liquidityPoolId` asset; they are only used for `lookThrough` (3.7).

#### 5.6 Contract tokens (SEP-41 / SEP-57)

* A custom token has no standard storage layout. SEP-41 specifies **events**, not storage; it has no `total_supply` [P: SEP-41 v0.5.2 text, SOURCES S-SEP41]. HAL therefore supports two derivations per token, selected by a **token profile** (HAL-017):
  * `storage`: read the contract's balance entries from `ContractData` using a profile of key shape and value shape (profiles for the OZ `Balance(Address)` layout and the `soroban-sdk` token example first);
  * `events`: sum signed deltas from `transfer`, `mint`, `burn`, `clawback` events, honouring both the single-value and map data formats and muxed `to_muxed_id`.
* When both are available HAL computes both and fails a check (RC-03) on disagreement; the disagreeing token goes into the exception corpus (HAL-033). Tokens that emit no events or emit non-conforming events (the CHFD/GYEN class, stellar-etl#467 [V]) are `E_UNSUPPORTED_ASSET_CLASS` unless a storage profile exists.
* SEP-57 frozen tokens remain in the holder's balance; whether to expose the frozen part is open (HAL-032, schema minor bump).
* Classic CAP-67 events for classic assets may have been changed retroactively [V: discussion #1843], so events are a cross-check for classic assets, never the primary source (entries are).

#### 5.7 Native XLM

Supported for completeness (account entries). A native snapshot lists every funded account (~millions) and is expected to be very large; implemented last (HAL-035).

#### 5.8 Atomicity

Within one ledger, changes are applied in meta order (transaction apply order, then operation order, then the ledger's upgrade/fee changes). The final state after the last change of N is the snapshot. Entries removed during replay are removed from the fold.

### 6. Time resolution

#### 6.1 Contract

`ledger_at_or_before(T)` returns the greatest ledger with `close_time <= T`. `T` before the first available ledger -> `E_TIME_BEFORE_GENESIS`; `T` after the newest ledger the source knows -> `E_TIME_FUTURE` (message states that the source may lag).

#### 6.2 Primary: Stellar Expert [P, 2026-10-31]

`GET https://api.stellar.expert/explorer/public/ledger/sequence-from-timestamp?timestamp=<unix|RFC3339>` -> `{"sequence":60559443,"timestamp":1767225596,"date":"2025-12-31T23:59:56.000Z"}`. `timestamp=1767225596` -> 60559443; `1767225595` -> 60559442; `1767225597` -> 60559443 (so "at or before", inclusive). Inverse: `.../ledger/timestamp-from-sequence?sequence=N`. The `testnet` network path also answers. Future timestamps return HTTP 400. No documented quota, no SLA, closed source, third-party company [U: limits, terms for commercial use; HAL-004 records]. First call took 10.7 s, later calls 0.7-1.2 s (single sample).

The resolver MUST send a descriptive `User-Agent`, honour `429`/`Retry-After`, cache by `(network, timestamp)`, and cross-check the returned `(sequence, timestamp)` pair against the lake object metadata of that ledger when `--verify-time` is on (default on).

#### 6.3 Fallback: lake bisection

`hal_time::bisect_at_or_before(lo, hi, T, closed_at)` is implemented and tested. The lake implementation sets `lo = 2`, `hi = newest ledger` (5.1), and `closed_at(s)` = HEAD of `object_url(s)` reading `x-amz-meta-start-ledger-close-time`. Cost: <= 2 + ceil(log2(hi-lo+1)) HEAD requests (~28 for the current chain), no body download. Alternatives recorded: stellar-etl `get_ledger_range_from_times` logic (Go, SDF) [P per P019 screen], Horizon binary search (history before 2025-09 returns 410) [P].

#### 6.4 Disagreement

If both resolvers answer and differ, fail `E_RESOLVER_DISAGREE` with both answers. A mismatch is never silently resolved.

### 7. Sources

#### 7.1 Baseline CSV (input to HAL)

File `baseline.csv` (UTF-8, LF, header required) with sidecar `baseline.meta.json`.

Columns: `class,address,asset,balance,flags,last_modified_ledger`

| column | rule |
|---|---|
| `class` | `trustline`, `native_account`, `pool_share`, `pool_reserve`, `contract_balance`, `claimable_balance` |
| `address` | holder address; for `pool_reserve` the pool id (`L...`) |
| `asset` | canonical asset string the row is about |
| `balance` | non-negative integer in base units, no float, no exponent |
| `flags` | integer or empty |
| `last_modified_ledger` | integer |

Sidecar: `{ "asOfLedger": B, "asOfClosedAtUnix": <int>, "source": "hubble-csv"|"hubble-parquet"|"hubble-bigquery", "exportedAt": "...", "query": "<sql or recipe id>" }`. `asOfLedger` is the last ledger whose changes are in the baseline; replay starts at `B+1`. Rows violating the rules -> `E_BASELINE_SCHEMA`.

#### 7.2 Hubble facts that shape the baseline [P: stellar-docs, 2026-10-31]

* Dataset `crypto-stellar.snapshots`: `trustlines_snapshot` (columns include `account_id, asset_code, asset_issuer, asset_type, liquidity_pool_id, balance, flags, last_modified_ledger, ledger_sequence, closed_at, valid_from, valid_to, deleted`), `accounts_snapshot`, `liquidity_pools_snapshot` (`asset_a_amount`, `asset_b_amount`), `contract_data_snapshot` (`balance_holder`, `balance` STRING, `key_decoded`, `val_decoded`). All SCD2, **refreshed daily**: "capture inter-day changes, but not multiple changes that occur within the same day". `claimable_balances` exists only as `_current`.
* `balance` is `FLOAT` in `trustlines_snapshot`, `accounts_snapshot` and the pool amounts. A float64 holds integers exactly only up to 2^53 (~9.007e15); balances of 900 million whole units or more (stroops, 7 decimals) can lose the last stroops. The baseline loader MUST detect rows with `balance_stroops > 2^53 - 1` and repair them exactly from the ledger `last_modified_ledger` (HAL-036). Whether `balance` is in stroops or in whole units is [U] (HAL-011).
* Exactly which ledger a `valid_from/valid_to` day boundary corresponds to is [U] (HAL-011): the baseline's `asOfLedger` must be determined, not assumed, from `ledger_sequence`/`closed_at` of the rows and `history_ledgers`.

#### 7.3 BigQuery (optional)

Needs a Google Cloud login: **never required**, never used in tests. HAL documents a query recipe producing 7.1 (`docs/hubble-export.md`, HAL-010) and may add a feature-gated `BigQueryBaseline`. Tests use CSV fixtures only.

#### 7.4 No-baseline mode

`--baseline none --from-ledger L0` replays from L0 with an empty state. It is correct only if the asset (and its SAC, claimable balances, pool reserves) had no state before L0. HAL records `provenance.baseline.source = "none"` and `provenance.baseline.assertedEmptyBefore = L0`; the user asserts it, and RC-05 (external) helps confirm it when N is near head. This mode makes end-to-end real-data tests possible without BigQuery for recently issued assets (HAL-026).

#### 7.5 Replay

For each ledger B+1..N: GET object, zstd-decompress, XDR-decode `LedgerCloseMetaBatch`, extract `LedgerEntryChanges` (V0/V1/V2 meta, fee changes, upgrade changes, Soroban `ContractData`), filter to relevant keys, hand to resolvers. A gap (missing object) -> `E_LAKE_GAP`. Decoding cost is the bottleneck (JS: 4.3-8.2 s per ledger measured in activity-ledger F-6 [P]); HAL decodes in Rust and HAL-024 measures the native cost before any promise is made [U].

### 8. CLI

```
holders-at-ledger resolve-time --at <ledger:N|@unix|RFC3339Z> [--resolver stellar-expert|lake|auto] [--verify-time]
holders-at-ledger snapshot --asset <asset> --at <spec>
                           (--baseline-csv <file> | --baseline none --from-ledger <N>)
                           [--lake-url <url>] [--out <file>] [--look-through]
                           [--head-tolerance <ledgers>] [--allow-unreconciled]
holders-at-ledger verify <snapshot.json>
holders-at-ledger seal <unsealed.json>
holders-at-ledger schema
holders-at-ledger lake-url <sequence>
```

Implemented in the scaffold: `verify`, `seal`, `schema`, `lake-url`, and argument validation for the others, which exit 70 naming their ticket.

Added 2026-11-08 (HAL-048):

```
holders-at-ledger snapshot-batch --plan <file> --index <file> --out-dir <dir>
                                 [--cache-dir <dir>] [--lake-url <url>] [--workers <n>]
```

Plan: `{"items":[{"asset":"CODE:ISSUER"|"native","ledgers":[N,...],"assertNew":false}]}`; the plan is validated before the index is opened (exit 2 on a bad asset, an empty `ledgers` array, or invalid JSON). Output: one canonical document per (asset, ledger) at `<out-dir>/<CODE>-<ISSUER>/<N>.json` (canonical form plus a trailing newline) and `<out-dir>/manifest.json` (`kind: "HoldersSnapshotBatch"`, index window and pre-image counts, one row per item with `status`, `holders`, `snapshotHash` or `error {code, message}`). Unreconciled items are written (as with `--allow-unreconciled`); the command exits 2 if any item failed. Every document is identical to what `snapshot` writes for that item alone.

#### 8.4 Exit codes

0 success; 1 runtime error (network, decode, lake gap); 2 invalid argument/address/amount/asset; 3 `E_SUPPLY_MISMATCH` (reconciliation not `exact` and `--allow-unreconciled` not given); 4 `E_HASH_MISMATCH` or `E_SCHEMA_VIOLATION`; 70 `E_NOT_IMPLEMENTED`. Errors print `E_CODE: message` to stderr. Output is written only on exit 0 (or 3 with `--allow-unreconciled`).

### 9. Error codes

`E_INVALID_ARGUMENT`, `E_INVALID_ADDRESS`, `E_INVALID_AMOUNT`, `E_INVALID_ASSET`, `E_NON_CANONICAL_VALUE`, `E_TIME_FUTURE`, `E_TIME_BEFORE_GENESIS`, `E_RESOLVER_UNAVAILABLE`, `E_RESOLVER_DISAGREE`, `E_BASELINE_UNAVAILABLE`, `E_BASELINE_SCHEMA`, `E_LAKE_UNAVAILABLE`, `E_LAKE_GAP`, `E_XDR_DECODE`, `E_UNSUPPORTED_ASSET_CLASS`, `E_NEGATIVE_BALANCE`, `E_DUPLICATE_HOLDER`, `E_SUPPLY_MISMATCH`, `E_HASH_MISMATCH`, `E_SCHEMA_VIOLATION`, `E_NOT_IMPLEMENTED`. Codes are stable; messages are not. Defined in `hal-core::error`.

### 10. Reconciliation checks

Each run records which checks ran in `reconciliation.checks`.

| id | Check | Reference method | Skip when |
|---|---|---|---|
| RC-01 | Structure: holders sorted, unique, balances > 0, all addresses valid for their `holderType` | none | never |
| RC-02 | `holdersSum` equals the sum of `coverage.*.sum` and of `holders` | none | never |
| RC-03 | **Event delta**: (sum of holders at N) - (baseline sum) equals net CAP-67 `mint - burn - clawback` over (B, N] for the asset. Catches replay misses (missed entry changes, claimed balances, pool deposits). Does **not** detect an error inside the baseline | `event_delta` | events unavailable for the range (no-baseline mode uses a baseline sum of 0 and still runs) |
| RC-04 | **Contract total supply**: the token's own supply (OZ `TotalSupply` instance key, SEP-57 `total_supply()` read from contract data at N) equals `holdersSum` | `contract_total_supply` | token has no supply entry |
| RC-05 | **External current supply**: Stellar Expert `/asset/{id}` `supply` equals `holdersSum`, only when `N >= head - head_tolerance` (default 12 ledgers) | `external_current` | N not near head |
| RC-06 | **Spot checks**: K holders (default 20, chosen by a deterministic PRNG seeded from `asset.canonical` and `ledgerSequence`) re-read directly (RPC `getLedgerEntries` when N is inside RPC retention, else lake point reads) | none | N outside retention and no point-read implementation |

[U: whether RC-03 alone is a sufficient independent reference for a classic asset whose baseline came from float columns; HAL-036 and the HAL-011 spike decide whether a second baseline cross-check (Hubble aggregate supply for day D-1) is needed.]

### 11. Determinism requirements

For identical (asset, N, baseline content, lake content): identical `holders`, `coverage`, `reconciliation`, `lookThrough`, `snapshotHash` regardless of resolver, thread count, host, locale or time of day. No floating point anywhere in the pipeline after baseline load. No iteration over hash maps in output paths (use ordered maps). `provenance` is the only place for non-deterministic data. A CI test runs the pipeline twice and compares bytes (HAL-029).

### 12. Out of scope and non-goals

* Entitlement, pro-rata payouts, rounding of distributions, withholding: the snapshot is an input to those (dtc-kit, Concord).
* Contracts holding for others: a `C` that is a vault, AMM pair or lending pool is a holder as-is; no look-through (candidate v2, HAL-adjacent brief).
* Identity or KYC of holders; sanction screening (G-LEGAL).
* Anything that signs or submits a transaction; custody (G-VALUE, G-LEGAL).
* Hosting the snapshot as a service.
* Ledgers before 2 and the pre-2025 history-archive-only era beyond what the lake serves.

### 13. Open items (each has a spike or ticket)

| Item | Ticket |
|---|---|
| Hubble `balance` units and float exactness; the ledger a day boundary maps to | HAL-011 |
| Baseline without BigQuery for old assets | HAL-012 |
| Claimable balance baseline | HAL-014 |
| Native decode cost per ledger | HAL-024 |
| Stellar Expert limits and terms | HAL-004 |
| Lake lag and availability distribution | HAL-008 |
| Testnet lake layout | HAL-031 |
| SEP-57 frozen-token exposure | HAL-032 |
| Token exception corpus (non-conforming tokens) | HAL-033 |

### 14. State at any past ledger (A1, added 2026-11-03)

Idea A1 of `../zero-to-one-discovery/reports/SDF open issues build gaps.md` section 5a (stellar-rpc#375): read ledger entries as of a past ledger N, and fork that state into a Soroban test. Crate `crates/state` (`sik-holders-at-ledger-state`, lib `hal_state`). Prior art and the scope cut are in [Prior art](#prior-art) (re-check 2026-11-03).

#### 14.1 Decoding (HAL-009)

`hal_sources::decode` decodes lake objects with `stellar-xdr` **=30.0.0** (checked on recorded protocol-23..29 pubnet ledgers and live protocol-30 testnet ledgers, 2026-12-03; 28.0.0 rejects the protocol-30 ones). The fork export is JSON and still loads in soroban-sdk 29.0.1, which uses 28 (`fork-test/`). Ledger-entry changes are emitted in this order, which the index **verifies** rather than assumes (14.2, pre-image check):

1. `fee_processing` of every transaction (core charges all fees before applying any transaction);
2. LedgerCloseMeta V0/V1: per transaction in `tx_processing` order, `tx_changes_before` (or V1 `tx_changes`), each operation's `changes`, `tx_changes_after`. LedgerCloseMeta V2 (protocol 23+): the **classic phase** first (classic transactions as above, in order), then the **Soroban phase**: the `tx_changes_before` (sequence bumps) of every Soroban transaction (a transaction whose meta has `soroban_meta`), then each Soroban transaction's operation changes and `tx_changes_after`. Derived from the pre-image check on pubnet ledgers 65,293,159, 65,293,160 and 65,293,162 (2026-11-04, `holders-at-ledger key-changes`): a Soroban transaction's sequence bump precedes another Soroban transaction's operation but follows a classic transaction's operation [P: meta; I: the phase model]. Moving every bump first produced 42 and 410 mismatches on two windows; this order produced 0;
3. `post_tx_apply_fee_processing` of every transaction (LedgerCloseMeta V2, protocol 23+ refunds);
4. `upgrades_processing` changes;
5. `evicted_keys` (V1/V2).

Change kinds: CREATED, UPDATED, REMOVED, STATE (pre-image), RESTORED (protocol 23+), and EVICTED (synthetic, from `evicted_keys`).

#### 14.2 Index (HAL-040)

A single redb file (`redb` 2.6, MIT/Apache-2.0). Tables: `versions[(LedgerKey XDR, ledger u32)] -> tag || LedgerEntry XDR`, `ledgers[u32] -> header facts`, `meta`. Tags: 0 absent, 1 live, 2 archived (persistent entry evicted to the hot archive; payload = last live entry if seen), 3 unknown.

* The window `[first, last]` is contiguous and grows forward only. `append` refuses a gap (`E_LAKE_GAP`) and refuses a ledger whose `previous_hash` differs from the stored hash of the ledger before it (`E_HASH_MISMATCH`): the indexed range is a verified hash chain.
* For every key changed in the window, a **baseline record** at `base = first - 1` comes from the first change seen for that key: a STATE pre-image (live), CREATED (absent), RESTORED (archived), anything else (unknown; counted). Then one record per ledger in which the key changed, holding its state after that ledger closed (last change in the ledger wins).
* **TTL entries (protocol 23+):** Soroban transactions in different parallel clusters can each extend the TTL of a shared read-only entry from the same stage-start value, so a TTL pre-image may be older than the running state (observed on pubnet ledger 65,290,624: transactions 129 and 145 both moved one TTL from 65,809,010 to 65,809,024 [P: `key-changes`]). Within a ledger the index keeps the **maximum** TTL, and such pre-images are counted as `ttl_stale_preimages`, not as mismatches. [I: matches core keeping the largest extension; the tip check compares the resulting `liveUntilLedgerSeq` with RPC.]
* **Pre-image check:** every STATE pre-image is compared with the running state the index reconstructed (from earlier changes in the same ledger or earlier records). Mismatches are counted in `preimage_mismatches`; a non-zero count means an ordering or decode bug and invalidates the index.
* Queryable ledgers: `[first - 1, last]`.

#### 14.3 Resolution of one key at N (HAL-041)

1. A record `<= N` exists: it is the answer (live / absent / archived / unknown).
2. No record (key never changed in `[first, last]`): the state at N equals the state at `last`. With an upstream RPC, an upstream entry with `lastModifiedLedgerSeq < first` is accepted; an upstream entry modified at or after `first` is *unresolved* (index behind upstream, or a missed change); an upstream absence is accepted only if the upstream tip is `<= last`.
3. `liveUntilLedgerSeq` of contract data/code is the TTL entry (key `sha256(LedgerKey XDR)`) resolved by the same rules.

Absent and unknown are never conflated: answers list `absent` keys and `unresolved` keys with reasons separately.

#### 14.4 JSON-RPC (HAL-041)

`holders-at-ledger serve --db <file> [--addr 127.0.0.1:8001] [--upstream <rpc url>]`, HTTP/1.1 POST, JSON-RPC 2.0:

* `getLedgerEntries {keys: [base64 LedgerKey] (1..200), ledger?: u32, xdrFormat?: "base64"}` -> `{entries: [{key, xdr, lastModifiedLedgerSeq, liveUntilLedgerSeq?, extXdr, source, archived?}], ledger, latestLedger, oldestLedger, absent: [key], unresolved: [{key, reason}]}`. `entries[]` members `key`, `xdr` (LedgerEntryData), `lastModifiedLedgerSeq`, `liveUntilLedgerSeq`, `extXdr` and the top-level `latestLedger` mirror Stellar RPC; `ledger`, `oldestLedger`, `absent`, `unresolved`, `source`, `archived` are additions. Default `ledger` = `latestLedger` (newest indexed).
* `getLatestLedger {}` -> `{sequence, protocolVersion, closeTime, id}` of the newest indexed ledger.
* `getHealth {}` -> `{status, oldestLedger, latestLedger}`.
* Errors: `-32602` invalid params (bad key, ledger outside the window), `-32601` unknown method, `-32603` internal.

Library: `hal_state::get_ledger_entries(&index, &keys_b64, Option<ledger>, Option<&RpcClient>)`. CLI: `get-entries --db F [--ledger N] [--upstream URL] KEY...` (keys as base64 or `account:G…`, `trustline:G…:CODE:ISSUER`, `instance:C…`), `history --db F KEY`, `index`, `index-info`.

#### 14.5 Fork export (HAL-044)

`holders-at-ledger fork --db F --ledger N [--contract C…]* [--account G…]* [--trustline G…:CODE:ISSUER]* [--key K]* [--upstream URL] --out snap.json` writes the soroban-ledger-snapshot 29.0.1 JSON (`protocol_version, sequence_number, timestamp, network_id (hex), base_reserve, min_persistent_entry_ttl, min_temp_entry_ttl, max_entry_ttl, ledger_entries: [{entry, live_until}]`), loadable with `Env::from_ledger_snapshot_file`, and `snap.provenance.json` (source of every key, unresolved keys). Header facts come from the index at N; TTL settings from the `StateArchival` config entry at N. Included: per contract the instance, its Wasm code, every contract-data key of it the index saw change, TTLs; per account the account entry and every trustline of it the index saw change; explicit trustlines and keys. Archived entries are left out (listed as unresolved). Limitation: contract-data keys that never changed in the window are not enumerable from a change log; pass them with `--key`.

#### 14.6 Record-date snapshot over the index (HAL-019 path)

`holders-at-ledger snapshot --asset <native|CODE:ISSUER> --at ledger:N --index F [--baseline-csv F] [--cache-dir D] [--out F] [--allow-unreconciled]`:

* candidate keys = every trustline (or account, for native), claimable balance, liquidity pool and SAC contract-data key in the index; each is resolved at N and fed to the `hal_assets` resolvers;
* a baseline CSV must have `asOfLedger == first - 1`; index data supersedes baseline rows key by key;
* without a baseline the classes are `included` only if completeness is proven: the issuer account was created inside the window (its baseline record is absent), so no entry of the asset can predate it. Otherwise all classes are excluded with a reason and the status is `unreconciled`;
* RC-03 `event_delta` = baseline sum + net CAP-67 `mint - burn - clawback` events of the asset's SAC over `[first, N]` (from the lake objects, normally the cache). RC-01/RC-02 are enforced by assembly; RC-05 and RC-06 are `skipped` in this version; RC-04 runs for contract tokens only.
* Contract tokens (`C…`): only the OpenZeppelin `stellar-tokens` v0.7 storage layout is read (instance `Meta` and `TotalSupply`, persistent `Balance(Address) -> i128`); anything else, including a SAC passed by its `C…` id, is `E_UNSUPPORTED_ASSET_CLASS`. Completeness is proven when the contract instance was created inside the window; there is no baseline format. Archived balance entries count (the holder can restore them). RC-04 compares `holdersSum` with `TotalSupply`; RC-03 compares it with net `mint - burn - clawback` events. Per-holder event derivation (5.6) is not implemented.
* The index records its network (`--network public|testnet`) and never mixes two; the snapshot's `network` comes from it.
* A request by instant is recorded as `provenance.requested = {kind: "time", valueUnix, nextLedgerClosedAtUnix?}`, so a reader can check that ledger N was the last one closed at or before the instant.
* `provenance.eventDelta` is present only when RC-03 ran (canonical output has no `null`; fixed 2026-11-08, before that an unreconciled snapshot could not be written).
* The base ledger `first - 1` is queryable per key, but the index stores no header for it, so a snapshot there fails with `E_LAKE_GAP` (no `closedAt`). HAL-049.
* Batch (HAL-048): candidate keys are enumerated once per batch (trustlines grouped by asset) and supply events are scanned once over `[first, max N]` for every SAC whose request can reconcile, with per-ledger nets so RC-03 at any N is a prefix sum (`hal_state::holders::EventDeltas`).

## Architecture

Read [Specification](#specification-normative) first; this file explains module boundaries and decisions. Normative behaviour lives in SPEC.

### Workspace layout

Own Cargo workspace (ADR-0002), `Cargo.lock` committed by the user after first build, toolchain `rust-toolchain.toml` = 1.97.1.

```
crates/
  core/       sik-holders-at-ledger-core       (lib hal_core)
  time/       sik-holders-at-ledger-time       (lib hal_time)
  sources/    sik-holders-at-ledger-sources    (lib hal_sources)
  assets/     sik-holders-at-ledger-assets     (lib hal_assets)
  reconcile/  sik-holders-at-ledger-reconcile  (lib hal_reconcile)
  state/      sik-holders-at-ledger-state      (lib hal_state)   state at any past ledger (SPEC 14)
  cli/        sik-holders-at-ledger-cli        (bin holders-at-ledger)
fork-test/    separate workspace: soroban-sdk 29.0.1 testutils loads fork exports
schemas/      holders-snapshot.schema.json     (JSON Schema 2020-12, authoritative for shape)
examples/     synthetic sealed + unsealed snapshot
fixtures/     captured data + *.provenance.json (see TESTING.md)
scripts/      capture + independent verifier
```

### Dependency graph (crate level)

```
            core  <------------------------------+
           /  |  \                               |
        time sources                             |
              |  \                               |
            assets  \                            |
              |      \                           |
          reconcile   \                          |
               \       \                         |
                +------ cli ----------------------+
```

* `core` has no I/O and no network. It owns: error codes, `Amount`, strkey validation, `AssetId`, canonical JSON + hashing, `HoldersSnapshot` types, RFC 3339 helpers and the pure lake layout functions. Everything that must be byte-identical across machines lives here.
* `time` depends on `core`; implements the `LedgerResolver` trait and the pure `bisect_at_or_before`. HTTP clients are added by HAL-004/005 behind small traits so tests inject recorded responses.
* `sources` depends on `core`; defines `BaselineSource` (CSV, optional BigQuery) and `LedgerLake` (HTTP lake reader) plus the decoded `EntryChange`/`Entry` types. It owns the XDR dependency when HAL-009 adds it.
* `assets` depends on `core` and `sources`; one `HolderResolver` per holder class plus the pure `look_through` function and `required_classes` (the holder-completeness rule).
* `reconcile` depends on `core` and `assets`; sorts and validates holders, builds `coverage`, decides `reconciliation.status`, seals the snapshot.
* `cli` wires them; it is thin by rule (no business logic, only argument parsing and exit codes).

### State at a past ledger (added 2026-11-04, SPEC 14)

```
 lake (HTTP or file://, cache) ──► sources::http ──► sources::decode (zstd + stellar-xdr 30, apply order)
                                                         │ RawChange{kind, key, entry, phase}
                                                         ▼
                         state::ingest (N workers fetch+decode, 1 ordered writer)
                                                         ▼
          state::index (redb: (LedgerKey, ledger) -> state; baseline at first-1; pre-image check; hash chain)
             │                         │                          │                         │
     state::query (rules 14.3)   state::server (JSON-RPC)   state::fork (snapshot JSON)   state::holders
             │  ▲ upstream RPC only for keys unchanged in the window                       (record-date snapshot
             └──┘ (state::rpc_client)                                                      via hal_assets resolvers)
```

Decisions: **D11** a change log, not a state copy: the index stores only keys that changed in the window plus their pre-window state from STATE pre-images, so its size grows with activity, not with total state; keys never touched are answered from an upstream only when provably unchanged. **D12** order is verified, not trusted: each pre-image is compared with the reconstructed running state (this found the protocol-23 sequence-bump order). **D13** redb (pure Rust, MIT/Apache-2.0) for a single-file, transactional store; no server. **D14** `stellar-xdr` =30.0.0 to read protocol-30 ledgers; the fork JSON is still read by soroban-sdk 29 (stellar-xdr 28), which `fork-test/` checks.

### Data flow

```
 TimeSpec ──► LedgerResolver ──► LedgerRef N
                                    │
 BaselineSource.rows(asset) ───────►│                  ┌─► HolderResolver[trustline]
   (asOfLedger B)                   ▼                  ├─► HolderResolver[claimable]
 LedgerLake.changes(B+1..N) ──► ordered EntryChange ───┼─► HolderResolver[lp reserve]
                                                       ├─► HolderResolver[sac]
                                                       └─► HolderResolver[sep41]
                                         Vec<Holder> ◄──────────┘
                                              │
                reconcile: sort, coverage, reference supply, checks RC-01..06
                                              │
                          assemble ──► HoldersSnapshot ──► seal (hashes) ──► JSON
```

Single pass over the lake: every `EntryChange` is offered to every resolver (cheap key filters), so a ledger is downloaded and decoded once even for an asset with four holder classes.

### Decisions

**D1. Rust for everything.** ADR-0004: replay is XDR-heavy; the activity ledger measured 4.3-8.2 s per ledger in JS (F-6). The CLI is Rust so the same binary is the library's reference consumer.

**D2. Amounts are `u128` in memory, decimal strings on the wire.** i128 does not fit a JSON number or a float. `Amount` rejects non-canonical text. Negative balances cannot be represented, which turns a whole class of bugs into a decode-time error (`E_NEGATIVE_BALANCE` at decode).

**D3. The exact-custody view is primary; look-through is derived.** Reserves sit with the pool, claimable balances sit in the entry. Merging them into account balances would make the hash depend on a policy choice and break reconciliation. The policy lives in an optional `lookThrough` object (SPEC 3.7).

**D4. `exact` is hard to get.** The status rule is encoded both in code (`hal_reconcile::reconcile`) and in the JSON Schema (`allOf` conditionals), and tested on both sides, so a consumer that only validates the schema still cannot be handed `exact` with a missing class.

**D5. Hash members exclude `provenance`.** The hash is a claim about the ledger, not about who computed it. Two independent runs with different resolvers, baselines (Hubble vs a pure-lake rebuild) and machines must agree on `snapshotHash`; disagreement is the signal.

**D6. Canonical JSON written here, not imported.** The RFC 8785 subset needed is ~60 lines; a dependency would couple the hash definition to someone else's release. An independent Python implementation (`scripts/verify-snapshot.py`) guards against shared-bug blindness.

**D7. Baselines are inputs, not queries.** BigQuery needs a login (not permitted for agents, optional for users). The tool reads a documented CSV; producing it is a recipe, with an optional feature-gated BigQuery reader later. No-baseline mode (SPEC 7.4) gives a login-free end-to-end path for recently issued assets.

**D8. Time resolution is a trait with two independent implementations.** Stellar Expert is convenient but third-party and unspecified; the lake HEAD-bisection is slower but uses the same data the replay uses (consistency by construction). When both run they must agree.

**D9. Stub functions use `todo!("HAL-NNN")`; the CLI maps unimplemented subcommands to exit 70** after validating arguments, so users get a ticket id, not a panic.

**D10. Errors are a closed enum of stable codes** (SPEC 9) with a numeric exit-code mapping; messages are free text.

### Cross-project contract

`schemas/holders-snapshot.schema.json` is the artefact other projects consume (`docs/ARCHITECTURE.md` "Cross-project contracts"). Consumers pin the major version and vendor a copy by value, not by path (ADR-0002). A change to a hashed member's meaning is a major version and needs an ADR. See TASKS HAL-028.

### Extension points

* New holder class (e.g. Soroban `claimable`-like contracts): add a `ResolverClass`, a resolver, a `holderType` enum value, a `coverage` member (schema minor bump), and a row in SPEC 3.5.
* New baseline source: implement `BaselineSource`.
* New reference supply method: add to the `referenceMethod` enum (minor bump) and a check id.

### Demo surfaces (added 2026-11-08)

**D11. Batch over the index (HAL-048).** `snapshot_batch` splits a snapshot into a per-request plan (window check, completeness, baseline), shared candidate keys (one trustline scan grouped by asset, claimable balances and pools once) and one supply-event scan (`EventDeltas`: per contract, per ledger nets, scanned with scoped threads), then finishes each request. `snapshot` is a batch of one, so both paths share every line that decides a hashed member.

**D12. Surfaces read only committed captures.** `web/` (Snapshot Explorer) and `site/` (docs) are static builds. `web/scripts/build-data.mjs` turns `fixtures/explorer/`, `fixtures/state/`, `fixtures/fork/` and `fixtures/golden/` into `src/data/catalog.json` (with sha256 of every source file) and copies the snapshot files byte for byte, so the browser re-verifies the files the CLI wrote. `web/src/lib/verify.ts` is a third implementation of SPEC 4 (WebCrypto SHA-256), sharing no code with the Rust or Python verifiers. The only network call from the browser is an optional, labelled Horizon read.

## Tasks

Statuses: `TODO`, `IN-PROGRESS(date)`, `DONE(date, note)`, `BLOCKED(reason or gate)`. Pick the lowest-numbered `TODO` whose dependencies are `DONE` (docs/AGENT_GUIDE.md). Sizes are `[E]`: S = half a day, M = 1 day, L = 2 days. Every acceptance criterion is a command or a checkable artefact. "Check" below means the project check script: `scripts/check.sh` (fmt, clippy -D warnings, test), created at scaffold and hardened by HAL-001.

Tickets referenced by `todo!("HAL-NNN")` in code are the ones that replace that stub.

**First five (start immediately, no dependencies, in parallel):** HAL-001, HAL-002, HAL-003, HAL-004, HAL-005. HAL-004 + HAL-005 turn the time crate from stubs into two real, cross-checkable resolvers.

---

#### HAL-001 Check script and CI-ready commands
Deps: none. Size S. Touches: `scripts/check.sh`, README.
Acceptance: extend the existing `scripts/check.sh` (created at scaffold) so it runs `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and exits non-zero on any failure; `bash scripts/check.sh` exits 0 on a clean tree. Add `cargo deny`-style licence listing as a non-failing step (full gate in HAL-035).
Status: DONE(2026-11-04, `scripts/check.sh` runs fmt, clippy -D warnings, workspace tests and the Python verifier; licence listing still HAL-035).

#### HAL-002 Schema conformance suite
Deps: none. Size M. Touches: `schemas/`, `fixtures/schema/valid|invalid/`, `crates/cli/tests/`, `scripts/verify-snapshot.py`.
Acceptance: >= 12 valid and >= 25 invalid documents (one per schema rule: unsorted holders are NOT a schema rule, so they live in the consistency tests; each invalid file has a sibling `.why.txt`); both the Rust test and `python3 scripts/verify-snapshot.py` agree on every file's validity (a script `scripts/run-conformance.sh` compares them); covers exact-with-excluded-class, missing `reason`, number amounts, unknown members, wrong address prefix per `holderType`, `claimants` on an account, `delta != "0"` with `exact`.
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-cli && bash scripts/run-conformance.sh`.

#### HAL-003 Canonical JSON cross-implementation vectors
Deps: none. Size S. Touches: `crates/core/src/canonical.rs`, `fixtures/canonical/`, `scripts/`.
Acceptance: >= 30 canonicalisation vectors (key order incl. non-BMP keys sorted by UTF-16, escapes, empty containers, big integers up to 2^53-1, nested arrays) in `fixtures/canonical/vectors.json` with expected canonical text and sha256; Rust test consumes it; a Python script independently produces the same expected values; a proptest property asserts `canonical(parse(canonical(v))) == canonical(v)` for random schema-shaped values. Any discrepancy is fixed in SPEC 4.1 first.
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-core canonical && python3 scripts/canonical-vectors.py --check`.

#### HAL-004 Stellar Expert resolver
Deps: none. Size M. Touches: `crates/time/src/lib.rs` (+ new `stellar_expert.rs`), `fixtures/time/stellar-expert/`.
Acceptance: `StellarExpertResolver` implements `LedgerResolver` over a minimal blocking HTTP client behind a trait so tests inject recorded responses; sends a `User-Agent` naming the tool; maps HTTP 400 on a future timestamp to `E_TIME_FUTURE`, timestamps before ledger 2 to `E_TIME_BEFORE_GENESIS`, network failure/5xx/429 to `E_RESOLVER_UNAVAILABLE` with bounded retry (3 tries, honours `Retry-After`); caches by `(network, timestamp)`. Recorded fixtures reproduce the 2026-10-31 answers (`1767225596 -> 60559443`, `1767225595 -> 60559442`, `1767225597 -> 60559443`). Records, in [Sources](#sources) S-SE-1, observed latency over >= 30 calls and any rate-limit header; states the terms-of-use status as [U] if no terms page is found. Live test behind `--ignored`.
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-time` and `cargo test -p sik-holders-at-ledger-time -- --ignored live_stellar_expert`.

#### HAL-005 Lake bisection resolver (HEAD-only)
Deps: none. Size M. Touches: `crates/time/src/lib.rs` (+ `lake.rs`), `crates/core/src/lake.rs`.
Acceptance: `LakeBisectResolver` finds the newest ledger by listing (delimiter listing, first partition prefix, first key), then uses `bisect_at_or_before` with `closed_at(s)` = HEAD of `hal_core::lake::object_url(s)` reading `x-amz-meta-start-ledger-close-time`; no body downloads; HTTP via the same injectable client; unit tests with a synthetic bucket; live test (ignored) resolves `2026-01-01T00:00:00Z` to 60559443 in <= 30 HEAD requests (assert the count) and `2025-12-31T23:59:56Z` to 60559443, `2025-12-31T23:59:55Z` to 60559442.
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-time && cargo test -p sik-holders-at-ledger-time -- --ignored live_lake`.

#### HAL-006 Fallback resolver and `resolve-time`
Deps: HAL-004, HAL-005. Size S. Touches: `crates/time`, `crates/cli`.
Acceptance: `FallbackResolver` implemented; with `--verify-time` it calls both and returns `E_RESOLVER_DISAGREE` listing both answers on difference; `holders-at-ledger resolve-time --at <spec>` prints `{"sequence","closedAt","closedAtUnix","resolver"}`; CLI test with fake resolvers covers success, fallback on `E_RESOLVER_UNAVAILABLE`, disagreement (exit 1, code printed).
Status: TODO. Test: `cargo test --workspace resolve_time`.

#### HAL-007 CSV baseline reader
Deps: none. Size M. Touches: `crates/sources/src/lib.rs` (+ `csv_baseline.rs`), `fixtures/baseline/`.
Acceptance: `CsvBaseline::open` validates header, rows (SPEC 7.1) and sidecar `baseline.meta.json`; rejects float/exponent/negative balances (`E_BASELINE_SCHEMA`); `rows(asset)` filters by asset; fixtures include a 20-row mixed baseline and 6 malformed files; no float parsing anywhere (grep test).
Status: DONE(2026-11-03, `CsvBaseline::open` + 20-row synthetic mixed baseline + 6 malformed fixtures from `scripts/gen-baseline-fixtures.py`; no float parsing, guarded by a test).

#### HAL-008 Lake head discovery and object fetch with cache
Deps: HAL-005 (shares the HTTP trait). Size M. Touches: `crates/sources` (HttpLake), `fixtures/lake/`.
Acceptance: `HttpLake::head()` via delimiter listing; `fetch(seq)` GETs one object, verifies zstd frame and size, caches to `--cache-dir` keyed by sequence; HEAD-before-GET to refuse objects > 1 MiB compressed unless `--allow-large`; measures and records in SOURCES S-LAKE-1 the lag between lake head and Horizon head over >= 20 samples; no more than 10 objects downloaded by tests (guard in code and in the test).
Status: DONE(2026-11-03, `HttpLake` fetch/head/cache, `file://` mirror, 8 MiB guard, `E_LAKE_GAP`; lake-lag sampling over 20 heads not done, moved to HAL-045).

#### HAL-009 Native LedgerCloseMeta decoding (classic entries)
Deps: HAL-008. Size L. Touches: `crates/sources` (new `decode.rs`), `fixtures/lake/slice-*/`.
Acceptance: decode `LedgerCloseMetaBatch` (V0/V1/V2 as present) with the `stellar-xdr` crate version matching protocol 25-29 (record version in SOURCES), emit ordered `EntryChange` for `Account`, `Trustline`, `ClaimableBalance`, `LiquidityPool` entries incl. fee, upgrade and operation changes; 50 consecutive ledgers captured by script (`scripts/capture-lake-slice.sh`, ~6 MB, ledger range stated in provenance) decode identically to `stellar xdr decode` (CLI 25.2.0) on a sampled 5 ledgers (script `scripts/diff-xdr.sh`); `E_XDR_DECODE` on corrupt input; unknown future entry types are skipped, not fatal, but counted.
Status: DONE(2026-11-04, stellar-xdr =28.0.0; ordered changes incl. fee, Soroban sequence bumps, refunds, upgrades, evictions; `fixtures/lake/slice-001` = 20 real ledgers. Instead of diffing with `stellar xdr decode` (CLI 25.2.0 bundles XDR 25), every STATE pre-image is checked against the reconstructed state; see SPEC 14.1).

#### HAL-010 Hubble export recipe and optional BigQuery reader
Deps: HAL-007. Size M. Touches: `docs/hubble-export.md` (new, inside the project), `crates/sources` feature `bigquery`.
Acceptance: `docs/hubble-export.md` gives the exact SQL per baseline class producing the SPEC 7.1 CSV (integer stroops via `CAST(ROUND(balance * 1e7) AS INT64)` only after HAL-011 confirms units), the way to obtain `asOfLedger`, and cost guidance; the feature-gated reader compiles with `--features bigquery` but is never built in default or test runs; nothing in the repo requires a login. Mark the SQL `[U]` until HAL-011 or a user run confirms it.
Status: TODO. Test: `cargo check --workspace && cargo check -p sik-holders-at-ledger-sources --features bigquery`.

#### HAL-011 SPIKE: Hubble baseline semantics (needs user)
Deps: HAL-010. Size M. Touches: SPEC 7.2, `docs/hubble-export.md`.
Question: what are `balance` units and exactness in `trustlines_snapshot` / `accounts_snapshot` / `liquidity_pools_snapshot`, which ledger does the last row before a day boundary correspond to, and is `contract_data_snapshot` complete for SAC balances? Method: the user (or an agent given an exported file) runs three bounded queries on one small asset; compare with the same entries read from the lake via HAL-009. Decision rule: if units are whole-unit floats or boundaries are not ledger-aligned, SPEC 7.1 gains a mandatory repair step (HAL-036) and `asOfLedger` is derived from `max(ledger_sequence)` of the rows; if a day boundary cannot be tied to a ledger, Hubble is demoted to "advisory cross-check" and HAL-012's lake-only baseline becomes the primary path.
Status: BLOCKED(needs user: Google Cloud login or an exported file; agents must not log in).

#### HAL-012 SPIKE: baseline without BigQuery
Deps: HAL-008. Size M. Touches: SPEC 7.4, RISKS.
Question: how can an asset's state before day D-1 be obtained with no login and without downloading the whole lake (65 million ledgers, about 130 KB each, roughly 8 TB [E: 65e6 x 130 KB])? Candidates: (a) Hubble export by the user; (b) history-archive bucket files at a checkpoint (size per checkpoint unknown [U]); (c) parquet partitions of the lake by date (each ledger ~275-310 KB; full history is larger than XDR); (d) per-asset index built incrementally and shipped as a static file. Measure the size of one checkpoint's bucket set from the archive index (listing and HEAD only, no download). Decision rule: pick (b) if one checkpoint is < 100 GB, else document (a) as the only supported baseline for assets older than the no-baseline window, and write the cost into README.
Status: TODO. Test: spike note added to SOURCES/RISKS with numbers and dates.

#### HAL-013 Native and trustline resolvers
Deps: HAL-007, HAL-009. Size M. Touches: `crates/assets`.
Acceptance: `TrustlineResolver` and `NativeAccountResolver` fold baseline rows and `EntryChange`s (create/update/remove, ordering within a ledger) into holders with `trustlineFlags`; zero balances dropped; liabilities do not alter balance; property test: random change sequences equal a reference model (BTreeMap) fold; fixtures: auth revoked trustline stays listed, removed trustline disappears, issuer never listed.
Status: DONE(2026-11-03, trustline + native resolvers; fold vs BTreeMap reference model over 200 pseudo-random sequences; removals and other assets ignored).

#### HAL-014 Claimable balance resolver and baseline policy
Deps: HAL-009, HAL-012. Size L. Touches: `crates/assets`, SPEC 5.4.
Acceptance: resolver folds `ClaimableBalanceEntry` creates/removes (claim, clawback, expiry by claim) for the asset, keeping claimants+predicates; implements the policy HAL-012 chose for balances created before the baseline, or records `claimableBalance.included=false` with a reason string when none exists; test that an excluded class forces `unreconciled` end to end; SPEC 5.4 updated to the final text.
Status: IN-PROGRESS(2026-11-03, resolver done (create/update/remove, claimants kept); baseline policy: with a Hubble baseline the class stays excluded (SPEC 5.4) unless completeness is proven or asserted; HAL-012 still open).

#### HAL-015 Liquidity-pool reserve resolver and look-through output
Deps: HAL-009, HAL-013. Size M. Touches: `crates/assets`, `crates/reconcile`, schema `lookThrough`.
Acceptance: reserve of the target asset per pool as `liquidity_pool` holders with `poolTotalShares`; `--look-through` builds the `lookThrough` object using `hal_assets::look_through` from `pool_share` trustlines; every pool's apportioned sum equals its reserve (assert in code, `E_SUPPLY_MISMATCH` otherwise); schema + Python verifier accept the output; includes a pool-share holder whose trustline is deleted mid-replay.
Status: IN-PROGRESS(2026-11-03, reserve resolver done; `--look-through` output not wired, exits 70).

#### HAL-016 SAC contract-balance resolver
Deps: HAL-009. Size L. Touches: `crates/assets`, `crates/sources` (contract data decode), `crates/core` (SAC id derivation).
Acceptance: compute the SAC contract id for a classic asset and for native from the passphrase (`HashIdPreimage::ContractId(FromAsset)`; vector checked against `stellar contract id asset --asset <a> --network ...` of CLI 25.2.0 for three assets); decode SAC `Balance(Address)` entries (value map `{amount, authorized, clawback}`) into `contract` holders; ignore non-balance keys; amounts > i64::MAX are legal in SAC? Check and record the answer in SPEC 5.2.
Status: DONE(2026-11-03, SAC id derivation matches `stellar contract id asset` for native/USDC/EURC (`scripts/check-sac-id.sh`); SAC `Balance` decode; amounts are i128 and must be >= 0 (`E_NEGATIVE_BALANCE`)).

#### HAL-017 SEP-41/SEP-57 token profiles (storage and events)
Deps: HAL-009, HAL-016. Size L. Touches: `crates/assets`, `fixtures/tokens/`, SPEC 5.6.
Acceptance: profile registry (TOML or JSON, in repo) describing key/value shapes; shipped profiles for OZ `stellar-tokens` v0.7/v0.8 `Balance(Address)` and the soroban-sdk token example; event derivation handling single-value and map data formats and `to_muxed_id`; if both storage and events are available both are computed and any disagreement fails RC-03; token without a profile and without conforming events -> `E_UNSUPPORTED_ASSET_CLASS`. Fixture contracts come from `projects/token-invariants` outputs by value copy only if licence-compatible (own code), recorded in provenance.
Status: IN-PROGRESS(2026-12-03, OZ `stellar-tokens` v0.7 `Balance(Address)` storage profile, hard-coded, tested in `crates/holders-at-ledger-state/tests/token.rs`. Not done: profile registry file, v0.8 and soroban-sdk example profiles, per-holder event derivation). Test: `cargo test -p sik-holders-at-ledger-assets sep41`.

#### HAL-018 Asset classification (SAC vs custom, canonicalisation)
Deps: HAL-009. Size M. Touches: `crates/assets`, `crates/core`.
Acceptance: for a `C...` input, read the contract instance entry at N: executable `StellarAsset` -> recover the underlying asset (from instance storage `METADATA`/asset info) and canonicalise to `CODE:ISSUER`/`native`; Wasm executable -> custom token (profile lookup, read `decimals()` from storage or via profile); unknown -> `E_UNSUPPORTED_ASSET_CLASS`. Tests with recorded entries for one SAC, one native SAC, one custom token.
Status: IN-PROGRESS(2026-12-03, instance executable inspected at N: SAC refused with a pointer to `CODE:ISSUER`, Wasm read as a token with `decimals` from storage. Not done: canonicalising a SAC id to its asset). Test: `cargo test -p sik-holders-at-ledger-assets classify`.

#### HAL-019 End-to-end `snapshot` (offline fixture)
Deps: HAL-006, HAL-007, HAL-009, HAL-013. Size L. Touches: `crates/cli`, `crates/reconcile`.
Acceptance: `snapshot` wires resolve -> baseline -> replay -> resolvers -> assemble -> write; works fully offline against a local mirror (`--lake-url file://...`) built from a recorded slice; the unsupported classes are recorded as excluded with reasons; writes canonical JSON; on non-`exact` exits 3 unless `--allow-unreconciled`; golden test: output hash equals `fixtures/e2e/expected.snapshotHash`.
Status: IN-PROGRESS(2026-11-08, `snapshot --index` and `snapshot-batch` work end to end on real data: 49 pubnet snapshots of 8 assets in `fixtures/explorer/` (45 `exact`, 4 `unreconciled`), Rust and Python verifiers agree; an unreconciled snapshot could not be written (`eventDelta: null`), fixed with a regression test. Still open: the lake-replay-from-baseline-day path without an index (exits 70), outside the MVP).

#### HAL-020 Reconciliation checks RC-01, RC-02, RC-06
Deps: HAL-019. Size M. Touches: `crates/reconcile`.
Acceptance: implements RC-01 (structure incl. address-kind validity per `holderType`), RC-02 (sums), RC-06 (deterministic spot checks with seed from `asset.canonical` + ledger, point-read via lake or RPC); `checks` sorted by id; failing a check yields `mismatch` even if `delta == 0`; table-driven tests for every status transition (SPEC 3.6).
Status: IN-PROGRESS(2026-11-04, RC-01/RC-02 enforced by assembly; RC-06 spot checks not built).

#### HAL-021 Event-delta reference supply (RC-03)
Deps: HAL-009, HAL-019. Size L. Touches: `crates/sources` (event extraction), `crates/reconcile`.
Acceptance: extract CAP-67 `mint`, `burn`, `clawback` (and issuer-side `transfer` per classic rules) for the asset over (B, N]; `referenceSupply = baselineSum + net`; test with synthetic ledgers where a claim, a pool deposit and a clawback occur; documents in SPEC 10 the classic-asset caveat that events may be rewritten retroactively [V: discussion #1843].
Status: DONE(2026-11-04, RC-03 from CAP-67 `mint`/`burn`/`clawback` events of the asset SAC over the window; i128 and map data forms).

#### HAL-022 Contract total supply reference (RC-04)
Deps: HAL-017. Size M. Touches: `crates/assets`, `crates/reconcile`.
Acceptance: read the token's supply from profile-defined storage at N (OZ `TotalSupply` extension key; SEP-57 `total_supply`); `referenceMethod = contract_total_supply`; skipped (not failed) when the token has none; test with a token whose supply drifts from the sum of balances -> `mismatch` with the correct signed delta.
Status: IN-PROGRESS(2026-12-03, OZ `TotalSupply` read at N, `contract_total_supply`, drift gives `mismatch` with the signed delta. Not done: SEP-57 `total_supply` of other layouts). Test: `cargo test -p sik-holders-at-ledger-reconcile contract_supply`.

#### HAL-023 External current-supply cross-check (RC-05)
Deps: HAL-004 (HTTP trait). Size S. Touches: `crates/reconcile` or `crates/time` client module.
Acceptance: `GET https://api.stellar.expert/explorer/public/asset/{canonical}` `supply` compared with `holdersSum` only when `N >= head - head_tolerance`; unit conversion between Stellar Expert's `supply` and base units documented and tested on a recorded response [U: the unit is not yet verified; this ticket verifies it]; skipped otherwise.
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-reconcile external`.

#### HAL-024 SPIKE: native XDR decode cost per ledger
Deps: HAL-009. Size S. Touches: SOURCES, BUILD-PLAN estimate, README.
Question: how long does Rust decode + entry-change extraction take per ledger (single thread and 4 threads), compared with JS 4.3-8.2 s (activity-ledger F-6)? Method: time decoding 50 captured ledgers (zstd + decode + filter) on this machine; report p50/p95 and CPU model. Decision rule: if p50 > 1 s/ledger single-threaded, restructure to decode only needed arms lazily (skip transaction bodies without relevant entry changes) before HAL-030; otherwise record the replay-time table (ledgers/day = 17,280 [I: 86,400 s / 5 s]).
Status: DONE(2026-11-04, absorbed by HAL-043; README "Measured").

#### HAL-025 SPIKE: resolver agreement and Stellar Expert limits
Deps: HAL-006. Size S. Touches: SOURCES S-SE-1, RISKS.
Question: do Stellar Expert and the lake agree on all of 200 pseudo-random timestamps across 2015-2026, and what are the observed limits (429 behaviour at 5 req/s for 60 s, from one IP)? Decision rule: any disagreement -> make `--verify-time` mandatory and file the discrepancy list for the user (G-OUTREACH: draft only); 429s -> set default rate limit and document.
Status: TODO. Test: committed spike result with raw samples in `fixtures/time/agreement.json`.

#### HAL-026 Real golden snapshot (no-baseline mode)
Deps: HAL-019, HAL-021. Size L. Touches: `fixtures/golden/`, docs.
Acceptance: choose a classic asset first seen within the last ~7 days (verify first-seen via a lake scan of the asset's issuer or Stellar Expert), replay from its first ledger to a recent ledger (<= 2,000 ledgers, <= 300 MB total; record size), `snapshot` returns `exact` or a documented, explained `mismatch`; compare `holders` against Stellar Expert `/asset/{id}/holders` taken at the same head (they must match when N = head within tolerance); fixture + `*.provenance.json` committed; `scripts/verify-snapshot.py` agrees.
Status: IN-PROGRESS(2026-11-08, real golden snapshot of robovac:GAFB...36GD at 65290900 is exact via `--assert-new`; reproduced byte-for-byte in hash (`sha256:619a9a01...a24bec`) by the batch path over the rebuilt index; five assets of issuer GDZ4...TC6Y are `exact` with proven completeness at 8 ledgers each. Stellar Expert holder comparison at the same head not done (the head has moved on; needs a fresh window)).

#### HAL-027 Concord cross-check
Deps: HAL-026. Size M. Touches: SOURCES, RISKS, `fixtures/golden/`.
Question: do Concord's record-date holder lists (useconcord/concord, `docs/corporate-actions.md`, issue #822 export) and ours differ, and why (claimable balances, pools, contracts)? Method: read Concord's code/docs and, if it can run locally read-only against a public RPC, run it on the same asset and ledger; do not post issues (G-OUTREACH). Output: a table of differences per holder class.
Status: BLOCKED(needs HAL-026; Concord export format [U]).

#### HAL-028 Consumer contract for dtc-kit/reconciliation and Concord
Deps: HAL-002. Size S. Touches: `docs/`, cross-project requests.
Acceptance: `schemas/holders-snapshot.schema.json` + sealed example + a 10-line consumer guide (validate, recompute hash, interpret `reconciliation.status`, handle `coverage.*.included=false`) in `docs/consumer-guide.md`; the list of questions for the dtc-kit owner written under "Cross-project requests" below; an ADR draft `docs/decisions/` request recorded (programme docs are not edited here).
Status: TODO. Test: `python3 scripts/verify-snapshot.py examples/holders-snapshot.example.json`.

#### HAL-029 Determinism and CLI polish
Deps: HAL-019. Size M. Touches: `crates/cli`.
Acceptance: running `snapshot` twice (different thread counts, with and without cache) produces byte-identical output files; `--out` writes atomically; `--format canonical|pretty`; progress on stderr only; exit codes per SPEC 8.4 each covered by a test.
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-cli determinism`.

#### HAL-030 Parallel replay and throughput
Deps: HAL-024, HAL-019. Size L. Touches: `crates/sources`, `crates/cli`.
Acceptance: bounded worker pool fetching and decoding in parallel while preserving apply order; measured ledgers/second table (1, 2, 4 workers) committed; memory bounded (no more than N ledgers in flight, flag `--max-in-flight`); output unchanged versus single-threaded (hash equality test).
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-sources parallel`.

#### HAL-031 Testnet support
Deps: HAL-008. Size M. Touches: `crates/core`, `crates/sources`, `crates/time`.
Acceptance: document the testnet lake layout (date-prefixed `ledgers/testnet/<date>/` observed 2026-10-31; no root `.config.json`) from listings, implement `--network testnet` for resolve-time (Stellar Expert `testnet` path works) and lake access, and note that testnet resets change sequence numbers (2026-01-01 -> 246457 on 2026-10-31).
Status: IN-PROGRESS(2026-12-03, `--network testnet` for `index`, `lake-head` and snapshots; the network is stored in the index. Not done: `resolve-time`). Test: `cargo test --workspace testnet`.

#### HAL-032 SEP-57 frozen-token exposure (schema minor)
Deps: HAL-017. Size M. Touches: schema, SPEC 5.6.
Acceptance: decision recorded (add optional `frozenBalance` to contract holders in schema 1.1.0, or keep out); if added, schema + Rust types + conformance fixtures + Python verifier updated, hash vectors regenerated, version bumped to 1.1.0 with `$id` changed; consumers notified through the cross-project request list.
Status: TODO. Test: `bash scripts/run-conformance.sh`.

#### HAL-033 Exception corpus for non-conforming tokens
Deps: HAL-017, HAL-021. Size L. Touches: `fixtures/exceptions/`, docs.
Acceptance: for >= 10 contract tokens (including the CHFD and GYEN classes named in stellar-etl#467 [V]), compute storage-derived and event-derived balances at one ledger, list tokens that disagree and the reason; machine-readable `fixtures/exceptions/corpus.json`; used as test input for RC-03.
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-assets exception_corpus`.

#### HAL-034 Operator runbook
Deps: HAL-019, HAL-010. Size S. Touches: `docs/runbook.md`.
Acceptance: step-by-step for an auditor to reproduce a snapshot from scratch, including the independent verification (`verify`, Python script), where to get the Hubble export, expected run time from HAL-024/030 measurements, and what each `reconciliation.status` means; reviewed by the user.
Status: TODO. Test: a second agent follows it on the HAL-026 asset and reproduces the hash.

#### HAL-035 Native asset support and licence gate
Deps: HAL-013, HAL-016. Size M. Touches: `crates/assets`, `deny.toml`, `docs/THIRD_PARTY.md` request.
Acceptance: `native` snapshots stream to disk without holding all accounts in memory (documented memory bound); `cargo deny check licenses` (config in repo) passes with Apache-2.0/MIT/BSD/ISC/Unicode-3.0 allowed; dependency licence list added to the cross-project request for `docs/THIRD_PARTY.md`.
Status: TODO. Test: `cargo deny check licenses && cargo test -p sik-holders-at-ledger-assets native`.

#### HAL-036 Float repair for large baseline balances
Deps: HAL-007, HAL-009, HAL-011. Size M. Touches: `crates/sources`, `crates/assets`.
Acceptance: baseline rows whose stroop value exceeds 2^53 - 1 (or all rows, if HAL-011 finds the column inexact) are re-read exactly from the ledger named by `last_modified_ledger` (post-state of that key); the number of repaired rows is recorded in `provenance.baseline.repaired`; test with a synthetic row at 2^53 + 1 whose float form differs from the entry.
Status: TODO. Test: `cargo test -p sik-holders-at-ledger-sources float_repair`.

---

### A1 extension: state at any past ledger (added 2026-11-03)

Source: `../zero-to-one-discovery/reports/SDF open issues build gaps.md` section 5a A1 (stellar-rpc#375). SPEC section 14 is normative.

#### HAL-037 Prior-art re-check (record-date + state-at-ledger)
Deps: none. Size S.
Acceptance: dated re-check in [Prior art](#prior-art) covering stellar-rpc#375 latest comments, RPC v2 #723 scope, lobotomoe/soroban-fork, kanatoko, iClef/Prism, stellar-cli snapshot, Hubble/Allium, Stellar Expert, SDF repos, GitHub/crates/npm searches since 2026-01-01; a STOP/narrow decision.
Status: DONE(2026-11-03, partial overlap, not a STOP: SDF draft rs-soroban-sdk PR #1657 covers per-key past-ledger state for fork tests; fork export kept thin, HAL-047 added).

#### HAL-040 Ledger-entry version index
Deps: HAL-008, HAL-009. Size L. Touches: `crates/state` (`index.rs`, `ingest.rs`).
Acceptance: redb index `(LedgerKey, ledger) -> state` with baseline records at `first-1` from STATE pre-images; contiguous, hash-chained appends (`E_LAKE_GAP`, `E_HASH_MISMATCH`); pre-image check counts mismatches (must be 0 on real data); parallel fetch/decode with identical results for any worker count; offline tests over `fixtures/lake/slice-001`.
Status: DONE(2026-11-04, 1,285 real ledgers indexed; pre-image checks found and fixed two ordering facts (Soroban sequence bumps first; parallel TTL extensions keep the max); 7 offline tests over the slice).

#### HAL-041 getLedgerEntries at ledger N: library, CLI, JSON-RPC
Deps: HAL-040. Size M. Touches: `crates/state` (`query.rs`, `server.rs`, `rpc_client.rs`), `crates/cli`.
Acceptance: SPEC 14.3/14.4 resolution rules (absent vs unresolved never conflated; upstream accepted only when `lastModifiedLedgerSeq < first`); `get-entries`, `history`, `serve` commands; JSON-RPC `getLedgerEntries{keys, ledger}`, `getLatestLedger`, `getHealth` with RPC-shaped members; tests via `server::handle`.
Status: DONE(2026-11-04, library + `get-entries`/`history`/`serve`; JSON-RPC tested via `server::handle`; RPC refuses TTL keys, so untouched TTLs come from the data entry response and are flagged `liveUntilFromTip` when the upstream is ahead).

#### HAL-042 Tip validation against live mainnet RPC
Deps: HAL-041. Size S. Touches: `crates/state/src/compare.rs`, `fixtures/state/`.
Acceptance: `compare-tip` samples keys per entry type deterministically, compares `xdr`, `lastModifiedLedgerSeq`, `liveUntilLedgerSeq`, `extXdr` with mainnet RPC for keys not modified after the index head; result + provenance committed under `fixtures/state/`; zero mismatches or each one explained.
Status: DONE(2026-11-04; re-run 2026-11-08 with the final decoder on a fresh 250-ledger index, `fixtures/state/tip-compare.json`: 99 entries + 59 absences match mainnet RPC, 0 mismatches, 71 skipped (changed after head), 9 not comparable (live locally, absent from an RPC 175 ledgers ahead), 2 unresolved; the 2026-11-04 capture is in `fixtures/state/archive/`).

#### HAL-043 Decode speed and storage measurements
Deps: HAL-040. Size S. Touches: README, SOURCES S-DECODE-1.
Acceptance: measured per-ledger decode p50/p95 (from cache, so network is excluded), index bytes per ledger and per version, ingest wall time for the measured window, CPU model; a scaling table marked [E] where extrapolated. (Absorbs HAL-024.)
Status: DONE(2026-11-04, README "Measured"; numbers taken on a machine at load ~40).

#### HAL-044 Fork export in soroban-ledger-snapshot format
Deps: HAL-041. Size M. Touches: `crates/state/src/fork.rs`, `fork-test/`, `fixtures/fork/`, `scripts/capture-fork-fixture.sh`.
Acceptance: `fork` writes the soroban-ledger-snapshot 29.0.1 JSON + provenance; `fork-test` (separate workspace, soroban-sdk 29.0.1 testutils) loads a captured real-pubnet fork with `Env::from_ledger_snapshot_file` and reads SAC balances of a C holder (contract data) and a G holder (classic trustline) equal to HAL's values at N.
Status: DONE(2026-11-04, `fixtures/fork/usdc-sac-65293391.json` (118 entries) loads in soroban-sdk 29.0.1; SAC `balance` of 3 G holders (trustlines) and 2 C holders equal HAL values; `cd fork-test && cargo test`: 1 passed).

#### HAL-045 Index scale-out (follow mode, pruning, larger windows)
Deps: HAL-043. Size L.
Acceptance: `index --follow` tails the lake head; optional pruning of versions older than a retention; documented size/time for a 7-day window (120,960 ledgers) measured, not extrapolated.
Status: TODO.

#### HAL-046 Enumerating never-changed contract keys for fork export
Deps: HAL-044. Size M.
Question: how to include contract-data keys untouched in the window (needs a full-state baseline: history-archive buckets at a checkpoint, cf. HAL-012, or the stellar-ledger-data-indexer Postgres). Decision rule: pick the source with no login and < 100 GB.
Status: TODO.

#### HAL-047 Align with rs-soroban-sdk PR #1657 (SDF draft)
Deps: HAL-044. Size S.
Acceptance: read #1657's code (Apache-2.0) and decide whether HAL's index can implement its snapshot-source trait; draft in `drafts/` (G-OUTREACH; user sends).
Status: TODO.

### MVP extension (added 2026-11-08, see `MVP-PLAN.md`)

#### HAL-048 Batch snapshots (one key scan, one event scan)
Deps: HAL-019, HAL-021. Size M.
Acceptance: `hal_state::holders::snapshot_batch` and `EventDeltas` (per-ledger net supply events, parallel scan); a batch gives the same documents as one-by-one `snapshot`; CLI `snapshot-batch --plan` validates the plan before opening the index; SPEC 8 and 14.6 updated.
Status: DONE(2026-11-08, tests `crates/state/tests/batch.rs` (4, real 20-ledger slice) and CLI smoke `snapshot_batch_validates_the_plan_before_opening_the_index`; 49 explorer snapshots in 98 s wall with a warm cache at load ~5; for scale, the single robovac run of 2026-11-04 took 433 s wall at load ~20, not a controlled comparison).

#### HAL-049 Store the base ledger header
Deps: HAL-040. Size S.
Acceptance: the index stores the header of `first - 1` (from the first object's previous-ledger fields or one extra fetch) so a snapshot at the window base gets `closedAt`; today it fails with `E_LAKE_GAP`.
Status: TODO.

#### HAL-050 Snapshot Explorer web app (`web/`)
Deps: HAL-048. Size L.
Acceptance: Vite + React + TS strict + Tailwind v4, kit tokens, HAL accent; data only from `pnpm demo:data` (committed fixtures, provenance shown); in-browser re-verification (third verifier, tests against all fixtures); optional labelled Horizon live read; gates visible; `pnpm build` offline; light, dark and 390 px checked.
Status: DONE(2026-11-08, `pnpm test` 7 passed (all 49 snapshots verify; one-stroop tamper detected), `pnpm build` clean, screenshots checked in both themes and at 390 px (no horizontal scroll)).

#### HAL-051 Developer docs site (`site/`)
Deps: none. Size M.
Acceptance: Astro 7.4.2 + Starlight 0.42.7 with the kit Starlight theme; quickstart, guides, CLI / format / JSON-RPC / library reference, measurements with provenance chips, status and limits; `pnpm build` offline.
Status: DONE(2026-11-08, 12 pages built).

#### HAL-052 Rebuild the demo index with the final decoder
Deps: HAL-040. Size S.
Acceptance: the 1,285-ledger index rebuilt from cached lake objects (no network) with 0 unexplained pre-image mismatches; report and provenance in `fixtures/state/`.
Status: DONE(2026-11-08, 2,198,642 checks, 0 mismatches, 3 parallel-TTL stale pre-images as documented; 15 min 07 s wall; `fixtures/state/ingest-rebuild-1285.*`).

#### HAL-053 Audit fix pass (2026-11-08)
Status: DONE(2026-11-08): zstd =0.13.4 (RUSTSEC-2026-0391), tip check re-run on a fresh 250-ledger index with the final decoder and the UI/docs relabelled, USDC holder table paged at 100 rows, partial chart title, favicons, DEMO.md Verify-all timing. Open: fork export predates the index rebuild (labelled, not re-exported); `fork-test/` crypto-bigint 0.5.5 advisory (upstream soroban-sdk pin, RISKS.md HAL-R20); npm audit not possible offline.

---

### Cross-project requests

* `dtc-kit` owner: confirm `reconciliation.status` semantics (`exact`/`mismatch`/`unreconciled`) and the view you need for entitlement (exact custody vs look-through) before HAL-015 freezes `lookThrough`.
* Programme docs: add `HoldersSnapshot` schema path and version to `docs/ARCHITECTURE.md` "Cross-project contracts"; add `deny`/licence listing to `docs/THIRD_PARTY.md` when HAL-035 lands.
* `sim-accuracy` (#6): past state is available as `hal_state::query::resolve` / `get_ledger_entries` (library) or `holders-at-ledger serve` JSON-RPC `getLedgerEntries {keys, ledger}`; see README "For other projects".
* `datalake-verifier` (#7): HAL verifies the header hash chain inside its window only; a signed lake manifest would anchor it (RISKS HAL-R19).
* Programme docs: `docs/THIRD_PARTY.md` needs stellar-xdr 28.0.0, zstd 0.13.3, ureq 2, redb 2.6, base64 0.22, soroban-sdk 29.0.1 (fork-test only).
* User: Google Cloud login or a Hubble export for HAL-010/011/036; sign-off on the claimable-balance policy (HAL-014).

## Testing

### Principles

1. **No network in default tests.** `cargo test --workspace` is offline once crates are cached. Live checks are `#[ignore]` tests (`-- --ignored`) and scripts that say "network" in their header.
2. **No login anywhere.** BigQuery is never touched; baselines in tests are CSV fixtures.
3. **Two implementations for anything that defines a hash.** The Rust canonicaliser and hasher are checked against `scripts/verify-snapshot.py`, which shares no code. Disagreement is a bug in SPEC or code, never "close enough".
4. **Tamper tests.** Every hashed member has a test that flips it and expects `E_HASH_MISMATCH` or `E_SCHEMA_VIOLATION`.
5. **Small real data over big synthetic data.** Real captures are tiny (<= 50 ledgers) with provenance; synthetic data is labelled synthetic in the file.
6. **Do not download large data.** Lake tests are capped (HAL-008 guard: <= 10 objects; HAL-009 slice: <= 50 ledgers). A ledger object is 100-170 KB compressed.

### Layers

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

### How to capture a fixture

1. Write or extend a script under `scripts/` that takes explicit ledger numbers and prints the URLs it hits.
2. The script writes `X.json` and `X.provenance.json` (format in `fixtures/README.md`): source URLs, capture time, ledger range, byte counts, what was not captured.
3. Read-only mainnet only; no keys; a new script that downloads more than ~10 MB needs a line in the ticket explaining why.
4. Commit nothing yourself (the user commits).

Existing capture: `bash scripts/capture-resolver-vectors.sh` (4 Stellar Expert GETs, 4 lake HEADs).

### Mutation-style checks to run when touching core logic

Before marking a ticket DONE, deliberately break the code in these ways and confirm a test fails (record the result in the ticket note): drop the `provenance` exclusion from the hash; sort holders by balance instead of address; treat an excluded class as included; use `<` instead of `<=` in the bisection; let the look-through leftover go to the last holder instead of the largest remainder.

### Running

```
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python3 -I scripts/verify-snapshot.py examples/holders-snapshot.example.json
bash scripts/check.sh            # all of the above
cargo test --workspace -- --ignored   # live checks (network, read-only)
```

## Risks

Gates are defined in [`docs/GATES.md`](../GATES.md). Tags per `docs/CONVENTIONS.md`.

### Gates touched

| Gate | How it applies |
|---|---|
| G-NOVELTY | No "first/novel" claims: PRIOR-ART.md records a dated search (2026-10-31) and the programme's own pitfall list says earlier verdicts were wrong repeatedly. The README says "open, ledger-exact, hash-verifiable", not "first". |
| G-LICENCE | No third-party code copied. Candidate reuse listed in PRIOR-ART (stellar-etl logic, wallet-backend) is ideas-only until a licence/attribution step. Dependencies are permissive (check in HAL-035). |
| G-OUTREACH | Anything to Stellar Expert (quota, terms), SDF (checkpoint index idea), Concord, dtc-kit owner is drafted, never sent. |
| G-LEGAL | The snapshot lists public on-chain addresses only; no identity data, no screening. A hosted service would need review; this scaffold is a local library/CLI. |
| G-DTCC | The reconciliation module consumer (dtc-kit) must label any DTCC-derived requirement `published`/`inferred`/`unknown`; this project makes no DTCC claim. |
| G-SECRETS / G-VALUE | No keys, no writes, no transactions. |

### Risks

| ID | Risk | Likelihood / impact [E] | Mitigation / what we do |
|---|---|---|---|
| HAL-R01 | **No demand.** The programme notes record no named buyer for a record-date artefact; a snapshot is a building block, not a business [P: corporate_action_payout_engine.md section 6, screen_H_P019.md]. | High / high | Demand gate before investing past M4 (BUILD-PLAN); pitch as a public-good component for dtc-kit and Concord consumers. |
| HAL-R02 | **Absorption.** stellar-rpc#375 (serve recent historical state), Hubble ledger-grain tables, Stellar Expert adding a ledger parameter, Concord adding export (#822) could make the raw API redundant [P]. | Medium / high | The differentiator is the verifiable artefact (hash, reconciliation, coverage, independent verifier), not the lookup. Keep the schema consumable even if the producer is replaced. |
| HAL-R03 | **Baseline gap.** Old assets need state before the no-baseline window. Hubble needs a login; claimable balances have no snapshot table; history-archive route unmeasured. | High / high | HAL-011, HAL-012, HAL-014; classes excluded with reason and `unreconciled` rather than a false `exact`. |
| HAL-R04 | **Float balances in Hubble** (`FLOAT` columns). Balances above ~9e15 stroops lose exactness; units possibly not stroops [P docs; U semantics]. | Medium / high (silent error) | HAL-036 repair from the lake; RC-03 delta check; RC-05 when near head. |
| HAL-R05 | **Decode cost.** JS needed 4.3-8.2 s per ledger; a day is 17,280 ledgers [P: activity-ledger F-6]. Native Rust cost unmeasured; a record date a month ago from a day-before baseline is one day, but no-baseline mode on an older asset is far larger. | Medium / medium | HAL-024 measure; HAL-030 parallel; lazy decode; document supported windows. |
| HAL-R06 | **Events are not immutable for classic assets** (dmkozh, discussion #1843: classic events can be changed retroactively) [V]. RC-03 depends on them. | Medium / medium | Entries are primary; events only cross-check; record `core-version`/`protocol-version` of the lake objects in provenance. |
| HAL-R07 | **Custom contract tokens have no standard storage** and SEP-41 has no supply; events can be non-conforming (CHFD/GYEN, stellar-etl#467) [V]. | High / medium | Token profiles (HAL-017), `E_UNSUPPORTED_ASSET_CLASS`, exception corpus (HAL-033). |
| HAL-R08 | **Third-party dependency for time** (Stellar Expert: closed source, no quota/SLA, terms unknown). | Medium / low | Lake bisection fallback (verified working by HEAD); `--verify-time` cross-check; HAL-025. |
| HAL-R09 | **Lake availability / schema drift.** The bucket layout is `v1.1`; AWS or SDF may change it. Lake lag a few ledgers. Testnet layout differs. | Low / medium | Layout in one module (`hal_core::lake`) with verified vectors; `.config.json` read at start and compared. |
| HAL-R10 | **Reorg/finality.** The lake holds closed ledgers (Stellar has deterministic finality), so no reorg risk for externalised ledgers [I]. Objects could be rewritten (HEAD shows `Last-Modified`). | Low / low | Record `ETag`s of replayed objects in provenance optionally (HAL-029). |
| HAL-R11 | **Contracts that hold for others** (Soroswap pairs, Blend pools, vaults) appear as one `contract` holder; entitlement consumers may mis-assume end-holders. | High / medium | Documented non-goal (SPEC 12); `holderType` makes it visible; v2 brief. |
| HAL-R12 | **Hash disagreement risk across languages** (canonicalisation subtleties). | Low / high | Two implementations, vectors (HAL-003), SPEC 4 deliberately small. |
| HAL-R13 | **Memory/volume** for `native` or very large assets (millions of holders). | Medium / low | Streaming output (HAL-035); per-class counts in `coverage`. |

#### Added 2026-11-03 (A1: state at any past ledger)

| ID | Risk | Likelihood / impact [E] | Mitigation / what we do |
|---|---|---|---|
| HAL-R14 | **SDF absorbs the fork half.** rs-soroban-sdk PR #1657 (draft, leighmcculloch, last push 2026-09-16) reads any key at any past ledger from the same AWS lake; if it merges, HAL's `fork` duplicates it [S: PRIOR-ART re-check 2026-11-03]. | Medium / medium | Fork export kept thin (writes the existing snapshot JSON). HAL-047: read #1657 and offer the index as a backend; draft in `drafts/`, the user decides (G-OUTREACH). |
| HAL-R15 | **Change log is not full state.** Keys never changed in the window cannot be enumerated or answered without an upstream; an upstream (RPC) answer is only valid if the entry is older than the window. | High / medium | SPEC 14.3 rules; `absent` vs `unresolved` never conflated; provenance per key; HAL-046 for a full-state baseline. |
| HAL-R16 | **Apply-order bugs in the decoder** would silently corrupt states at past ledgers. | Medium / high | Every STATE pre-image is compared with the reconstructed running state (`preimage_mismatches` must be 0); tip comparison with live RPC (HAL-042). |
| HAL-R17 | **Bandwidth and disk.** A ledger object is ~150-170 KB compressed; on this machine the lake downloaded at ~16-40 KB/s aggregate on 2026-11-03 (shared link, several agents) [P: curl timings]. A 7-day window is ~120,960 ledgers (~19 GB of objects [E: 120,960 x 160 KB]). | High / medium | Bounded windows, a local cache, prefetch script; scale numbers in README are measured on the window built here and extrapolated only with [E]. |
| HAL-R18 | **Evicted (archived) entries.** How RPC reports evicted persistent entries vs. what the index records (tag `archived`) is compared in HAL-042 only for sampled keys. | Medium / low | `archived: true` marker; fork export leaves archived entries out. |
| HAL-R19 | **Trust equals trust in the lake.** There are no ledger-entry proofs; the index verifies the header hash chain within its window but not against a validator-signed checkpoint. | Medium / medium | Pair with `datalake-verifier` (project #7) when it lands (cross-project request). |
| HAL-R20 | **Dependency advisories.** `cargo audit --no-fetch` on 2026-11-08: the workspace had RUSTSEC-2026-0391 on `zstd` 0.13.3 (stream-reuse data leak in archive decompression); fixed by pinning `zstd` =0.13.4, all 49 snapshot hashes re-verified after the bump. `fork-test/` (test harness, not shipped, signs nothing) still reports RUSTSEC-2026-0387 on `crypto-bigint` 0.5.5, which soroban-sdk 29.0.1 pins; waits for an upstream release. `paste` is flagged unmaintained (warning only). npm dependencies of `web/` and `site/` were not audited (registry unreachable from the build machine); they are exact-pinned with lockfiles. **2026-12-07:** `serde_json` (RUSTSEC-2026-0649, -0650) and `url` (RUSTSEC-2026-0592) updated to patched releases. Still reported in all three Rust workspaces: RUSTSEC-2026-0387 (`crypto-bigint` 0.5.5) and RUSTSEC-2026-0620 (`curve25519-dalek` 4.1.3 and 5.0.0), both reached through the pinned Soroban libraries and, for `curve25519-dalek` 4.1.3, `ed25519-dalek` 2. | Low / low | Re-run `cargo audit` and `pnpm audit` before any publish (DEPLOY.md). |

### Open questions for the user

1. Is a Google Cloud project available for HAL-010/011 (read-only BigQuery on `crypto-stellar`)? If not, the first real-data validation is limited to recently issued assets (no-baseline mode).
2. Which first consumer: dtc-kit/reconciliation, Concord export parity, or an issuer (BENJI-class assets need a baseline)? This sets the order of M3/M5.
3. Should claimable balances be mandatory for `exact` (current design) or may the user accept an `unreconciled` snapshot with the class excluded for older assets?
4. Appetite for a draft note to SDF about a lake-hosted checkpoint/ledger-time index (HAL-012 outcome). The user would send it.

### What would make us stop

* HAL-012 finds no feasible baseline route and HAL-011 shows Hubble data is not ledger-alignable: the product becomes "recent-window only", which Concord already covers; stop after M4.
* stellar-rpc#375 ships historical `getLedgerEntries` with a published retention far beyond 7 days **and** a verifiable-artefact consumer does not exist: stop.
* A dtc-kit owner or other consumer states the hash/coverage contract is not wanted: stop after the schema ships.
* Counsel (via the user) objects to publishing holder lists: stop hosting; keep the local CLI.

## Prior art

Searched on **2026-10-31** by a scaffold agent, read-only (`gh api` repository search and file reads, `curl` GET/HEAD, crates.io API). Method for repos created since 2026-01-01: GitHub repository search with keyword sets, then reading hits. GitHub search was flaky (several queries returned empty lists; an empty list is weak evidence). Earlier programme notes were wrong repeatedly on "nobody built it" (docs/AGENT_GUIDE.md pitfalls); nothing here is a novelty claim. G-NOVELTY: this file satisfies the dated-search requirement only for the sources listed under "Searched"; the list under "Not searched" is explicit.


### Re-check 2026-11-03 (HAL-037; state at any past ledger + record-date snapshot)

Read-only, by a research sub-agent of the build session using `gh api` (2 s between REST calls, 7 s between searches), crates.io and npm search APIs, and public docs. No posts, logins or contact. Session rule 1 verdict: **partial overlap, not a STOP; scope narrowed** (below).

| Item | URL | Licence | Created / last activity | Covers | Misses (for HAL) |
|---|---|---|---|---|---|
| stellar-rpc #375 "Serve recent historical state" | github.com/stellar/stellar-rpc/issues/375 | n/a | 2025-02-26 / last comment 2025-09-26 [P] | Design for recent historical state inside RPC's ~7-day window; Shaptic 2025-05-08: a "versioned map" `{ ledgerKey: [ deltaLedgerSeq, ... ] }`, "not sure if/when this work will be prioritized"; leighmcculloch 2025-09-26: core could keep buckets/indexes for a while "to support applications like fork testing" | Open, no assignee, label `rpc-sdk-scrum`, no linked PR, nothing new since 2025-09-26 (only a cross-reference from #556 on 2025-12-04) [P] |
| stellar-rpc #723 RPC v2 PRD | github.com/stellar/stellar-rpc/issues/723 | Apache-2.0 | 2026-05-05 / closed as shipped 2026-10-27 [P] | Full history for ledgers, transactions, events | No historical state: v2 `getLedgerEntries` still reads current state from core (#884) [P]. #1158 is operator migration, not state |
| **stellar/rs-soroban-sdk PR #1657 (draft)** | github.com/stellar/rs-soroban-sdk/pull/1657 | Apache-2.0 | 2025-12-19 / last push 2026-09-16 [P] | New crate `soroban-ledger-snapshot-source-tx`: per-key, lazy state at any ledger N (or just before a tx) from that ledger's meta, walking back through the AWS data lake to a checkpoint, then the history archive; caches entries for CI. Closes #1448 (assigned to leighmcculloch; 2025-10-27 "The prototype will be using the AWS Public Blockchain Dataset hosting of SEP-54") | Draft, unmerged, not on crates.io; per-key lazy lookups, no index; no JSON-RPC server with a `ledger` param; cache is one file per entry, not snapshot JSON; no holder lists [S: sub-agent read of the PR page; code not read by the build agent] |
| rs-soroban-sdk PR #1995 | github.com/stellar/rs-soroban-sdk/pull/1995 | n/a | 2026-08-07, closed unmerged | Prototype reading historical contract data from Hubble BigQuery | Needs paid GCP; not exact pre-tx state |
| lobotomoe/soroban-fork | github.com/lobotomoe/soroban-fork | Apache-2.0 (README: MIT OR Apache) | 2026-04-23 / 2026-06-03; crate 0.9.5 | Anvil-style lazy fork via RPC `getLedgerEntries`, JSON-RPC server, cheatcodes, test accounts/trustlines | `.at_ledger()` only changes the sequence the test sees; state is RPC latest, not a past ledger |
| roman-karpovich/kanatoko | github.com/roman-karpovich/kanatoko | Apache-2.0 | 2026-07-22 / 2026-11-02; crate 30.0.0-rc.1 | Captures every entry a test touches (contracts, accounts, trustlines, storage) at one ledger and replays offline in soroban-ledger-snapshot format | Latest ledger only: README "not a historical network-state fork" |
| theahaco/soroban-sim | github.com/theahaco/soroban-sim | Apache-2.0 | 2026-08-22 / 2026-11-03 | RPC facade over a fork; `--fork-mode checkpoint --fork-ledger N` rolls reads back to N using later ledgers' meta | Uses RPC `getLedgers`, so ~720 ledgers (~1 h) back at most; no data lake |
| iClef/Prism | github.com/iClef/Prism | none | 2026-09-06 / 2026-09-07 | Error decoding, tx replay on current state | "cold path" for old ledgers "not yet" implemented |
| OrderStream/soroban-snapshot-diff | github.com/OrderStream/soroban-snapshot-diff | none | 2026-10-23 | Snapshot diff demo | No historical source |
| stellar-cli `snapshot create` | github.com/stellar/stellar-cli | Apache-2.0 | n/a | History-archive checkpoint (every 64 ledgers), filter by address/wasm, snapshot JSON | Checkpoints only, GB downloads; #1739 (classic accounts/trustlines) open, PR #1746 open since 2024-11-20 (last update 2025-06-24); #2703 open |
| stellar/quickstart #625 / PR #957 | github.com/stellar/quickstart/issues/625 | n/a | #957 closed unmerged 2026-07-20 | n/a | "Quickstart does not yet provide a turnkey fork mode" |
| stellar/stellar-ledger-data-indexer | github.com/stellar/stellar-ledger-data-indexer | none listed | 2025-08-01 / 2026-10-30 | Galexie lake into Postgres `contract_data` | Primary key = entry key hash: latest state only; contract data only |
| Hubble (stellar-etl) | developers.stellar.org Hubble data dictionary | n/a | n/a | Daily SCD2 tables; change tables compacted to one change per ledger (stellar-etl #309, closed not planned 2026-09-15) so end-of-ledger state could be rebuilt in BigQuery [I] | Login + paid GCP; no completeness marker; not hash-verifiable |
| Allium `balance_snapshots`, `fungible_balances` | docs.allium.so (Stellar raw / assets) | commercial | n/a | One row per balance change with ledger seq and hash [V] | Paid vendor; no "as of ledger N" endpoint; not verifiable |
| Stellar Expert API | stellar.expert/openapi.html | closed | n/a | `/asset/{asset}/holders`, `/position` | Current state only; no ledger/at parameter [P] |

Searches with empty results (weak evidence): GitHub repo searches for "stellar historical ledger entries", "stellar state at ledger", "soroban fork mainnet", "stellar getLedgerEntries history", "galexie index", "stellar ledger entry history", "soroban fork testing" (pushed or created since 2026); npm "soroban fork", "stellar historical state". crates.io surfaced kanatoko, soroban-fork, soroban-sim, soroban-snapshot-diff (all above).

Not checked: Mercury, Goldsky, Bitquery and Dune Stellar datasets (no public evidence found either way); code of go-stellar-sdk ingest, stellar-galexie, wallet-backend (README-level only; wallet-backend #683 builds from checkpoints); silhilston/soroban-fork-test (README keyword check only); the code of rs-soroban-sdk PR #1657 (whether it covers classic accounts/trustlines is [U]).

#### Scope decision (rule 1: partial overlap narrows scope)

* **Fork export overlaps SDF's own draft (PR #1657)** for "state at N for a key". HAL does not compete with it: the fork export is kept small (one command, writes the existing `soroban-ledger-snapshot` JSON) and is positioned as an output format of the index, and as a possible indexed backend for #1448/#1657 (draft note in `drafts/`, G-OUTREACH: the user decides whether to send). If #1657 merges, HAL's `fork` should become a thin adapter onto it.
* **Indexed `getLedgerEntries(keys, ledger=N)` JSON-RPC server over the lake** and the **ledger-exact, holder-complete, hash-verified record-date snapshot**: not found in the searched sources. These are HAL's core.
* No novelty claim is made (G-NOVELTY): "not found in the searched sources" only.

### Verdict (2026-10-31, kept for history)

The discovery verdict stands as PARTIAL: day-grain snapshots (Hubble), current-state holder lists (Stellar Expert, wallet-backend), event-replay record-date snapshots limited to the RPC window (Concord), and vendor per-change tables (Allium) exist. What we did not find, and what this project targets: an **open, runnable, ledger-exact, holder-complete (claimable balances, pool reserves, contract holders) record-date snapshot with a deterministic hash, a published schema and an independent verifier**. Treat that as "not found in the searched sources", not as "nobody has it".

### What exists

| Item | Link / id | Licence | Last push / stars | Covers | Misses (for our purpose) |
|---|---|---|---|---|---|
| Hubble SCD2 snapshots (trustlines, accounts, LP, contract data) | stellar-docs `silver/*-snapshot.mdx`, BigQuery `crypto-stellar.snapshots` | n/a (data) | docs 2026-10-22 | Day-level state for classic trustlines, LP reserves/shares, SAC balances | Daily grain ("not multiple changes within the same day"); no claimable-balance snapshot; FLOAT balances; needs a Google Cloud login; not a verifiable artefact |
| Stellar Expert API | `api.stellar.expert/explorer/{net}/...` | closed | live | Time<->ledger from genesis (verified), current holders and supply | Holders/supply are current-state only (no ledger parameter seen: P019 screen probed `ledger=`/`ts=`); no quota/SLA; closed source |
| SDF wallet-backend | `stellar/wallet-backend` | Apache-2.0 | 2026-10-30, 29 stars | Per-account balances for native, classic, SAC, SEP-41, LP; bootstraps from the history-archive checkpoint | Current state; per-account not per-token holder list; supply request #676 open |
| Concord | `useconcord/concord` | MIT | 2026-10-26, 1 star, 779 open issues | Record-date snapshot by Horizon baseline + CAP-67 events; frozen with ledger + per-holder units | Understates supply (no pools, claimable balances, contract holders; its own docs); contract tokens only inside the ~7-day RPC window; export is an open issue (#822) |
| Allium `balance_snapshots` | docs.allium.so (vendor) | commercial | n/a | Per-change balances with ledger sequence | Vendor; LP shares / claimable not documented [V]; not open |
| Plimsoll indexer | `plimsoll-protocol/plimsoll-indexer` | Apache-2.0 | 2026-10-30, 0 stars | Circulating supply across Horizon buckets incl. claimable, LP, contracts; SHA-256 of the breakdown posted on-chain | Current supply only, not at a past ledger |
| stellar-etl `get_ledger_range_from_times` | `stellar/stellar-etl` `internal/input/ledger_range.go` | Apache-2.0 | 2026-10-28, 40 stars | SDF's time->ledger range logic on a GCS datastore | Batch CLI needing a datastore, not a lookup |
| stellar-cli #2285 | issue, open since 2025-11-12, 0 comments | n/a | | Request for a time->ledger command | Unimplemented |
| stellar-ledger-data-indexer #38 | issue, open | n/a | updated 2026-03-24 | Request for ledger-by-time index | Unimplemented |
| stellar-rpc #375 "Serve recent historical state" | issue, open, 27 comments, updated 2025-09-26 | n/a | | Could provide historical `getLedgerEntries` | Not shipped as of 2026-10-31 [P: issue state] |
| StellarViewOrg/stellarview-indexer | repo | Apache-2.0 | 2026-10-30, 4 stars | General ledger indexer (RPC or S3 lake) | Token balance logic not read [U] |
| Hobby holders tools | e.g. `stellar-asset-explorer` clones (created 2026-08-09, MIT, Horizon holders), `token-leaderboard` | MIT / none | 2026 | Current holders from Horizon | Current-state, no verification |

Repository searches run (all with `pushed:>=2026-01-01` or `created:>=2026-01-01`): "stellar holders snapshot record date", "stellar asset holders ledger snapshot", "stellar trustline snapshot historical balance", "stellar holders-at-ledger", "soroban token holders historical balance", "stellar claimable balance liquidity pool holders snapshot", "stellar holders snapshot", "stellar trustline holders", "stellar asset holders", "soroban token holders", "stellar record date". Hits relevant to the claim: none beyond the table above. Hits irrelevant: RWA/DAO apps mentioning "holders" (Escelit/PropFi, forever8896/dvdnd, Aura-vault RWA-Yield-Distribution-Suite, ClinicaDAO).

### Candidate reuse (G-LICENCE: ideas only until attributed)

* stellar-etl (Apache-2.0): bisection logic for time->ledger and the datastore model. We re-implemented from the lake layout (verified independently). Reusing code requires `NOTICE` + `docs/THIRD_PARTY.md` entries.
* wallet-backend (Apache-2.0): SAC classification by instance entry; SEP-41 spec comparison by `contractspecv0`. Ideas for HAL-017/018.
* stellar-xdr crate (Apache-2.0) as a dependency for HAL-009 (not copied code).

### Searched

GitHub repositories (queries above), SDF repos named in the table, stellar-docs Hubble silver listing and trustlines/contract-data/LP/claimable pages, Concord docs (`history-and-baselines.md`, `corporate-actions.md`) and issue #822 metadata, wallet-backend `token-tracking.md`, Stellar Expert endpoints, the Galexie lake listing, crates.io for `soroban-sdk`/OZ crates (sister project).

### Not searched (G-NOVELTY)

OpenZeppelin repos beyond `stellar-contracts` listing; vendors' non-public products (Taurus, Fireblocks, BitGo, Securitize, Vertalo, Tokeny corporate-action modules); Mercury, Bitquery, Dune and Goldsky dataset contents (only the discovery notes' summaries); StellarIndex (repo 404 in the discovery note); npm and PyPI; non-GitHub forges; Stellar Discord/forums; SCF project pages; any repo created before 2026-01-01 other than those named; crates.io for holder/snapshot crates (not queried).

## Sources

Tags: [P] primary read by an agent on the date, [S] secondary, [V] vendor, [I] inference, [E] estimate, [U] unverified. Agents never logged in, signed up, posted or contacted anyone. Dates are 2026-10-31 unless stated.

### Discovery notes (inputs; research output, not truth)

| Note | Used for |
|---|---|
| `../zero-to-one-discovery/notes/screen_H_P019.md` | the pipeline, Stellar Expert endpoints, lake layout, Hubble limits, prior-art table, cheapest deliverable |
| `../zero-to-one-discovery/notes/screen_H_P014_P015_P016.md` | SEP-41 balance reconstruction facts (S-NOTE-P015), wallet-backend, Hubble dbt, drift detector idea, non-conforming tokens |
| `../zero-to-one-discovery/notes/corporate_action_payout_engine.md` | record-date snapshot verdict (PARTIAL), Concord scope, Hubble daily-snapshot caveat |
| `../zero-to-one-discovery/notes/dtc_participant_package_and_requirements.md` | consumer context (participant-side reconciliation), token forms; DTC rows `inferred`/`unknown` for Stellar |
| `../zero-to-one-discovery/notes/screen_I1_devtools.md` | (P029) context for the sister project; not used here |
| `../zero-to-one-discovery/notes/canton_vs_stellar_gap_map.md` | context only |
| `../activity-ledger/docs/VERIFIED-FINDINGS.md` | F-3 lake layout, F-5 classic payments emit CAP-67 transfers, F-6 JS decode 4.3-8.2 s per ledger, F-7 RPC retention ~7 days |

### Primary sources verified by the scaffold agent

#### S-LAKE-1: Galexie public lake (anonymous S3 over HTTPS) [P, 2026-10-31]

* `GET https://aws-public-blockchain.s3.amazonaws.com/v1.1/stellar/ledgers/pubnet/.config.json` -> 200, `{"networkPassphrase":"Public Global Stellar Network ; September 2015","version":"1.0","compression":"zstd","ledgersPerBatch":1,"batchesPerPartition":64000}`.
* Delimiter listing of `v1.1/stellar/` -> `ledgers/`, `parquet/`. `ledgers/` -> `pubnet/`, `testnet/`. `parquet/` -> `pubnet/`, `testnet/`.
* Partition and key naming (reversed numbering `0xFFFFFFFF - n`), examples confirmed by listing and HEAD: `FFFFFFFF--0-63999/FFFFFFFD--2.xdr.zst`, `FFFFFFFF--0-63999/FFFF0600--63999.xdr.zst`, `FC642BFF--60544000-60607999/FC63EFAC--60559443.xdr.zst`, `FC1CE1FF--65216000-65279999/FC1C983E--65234881.xdr.zst`. Ledgers 0 and 1: HTTP 404; ledger 2: 200.
* HEAD of ledger 60559443: `Content-Length 129740`, user metadata `x-amz-meta-start-ledger: 60559443`, `end-ledger`, `start-ledger-close-time: 1767225596`, `end-ledger-close-time: 1767225596`, `protocol-version: 24`, `core-version: stellar-core 25.0.0 (e9748b05...)`, `compression-type: zst`, `network-passphrase`. Ledger 2: `start-ledger-close-time 1443631614` (2015-09-30T16:46:54Z); ledger 3: `1443633354`.
* Newest partition at capture: `FC1CE1FF--65216000-65279999`; newest key at capture was ledger 65,235,013 (Last-Modified 15:34:12Z) while Horizon reported 65,235,016 closed 15:34:24Z: lag about 3 ledgers on one sample [U: distribution].
* Parquet layout: `parquet/pubnet/v1/date=YYYY-MM-DD/<ledger>.parquet`, first date prefix `2015-09-30`, sizes 275-313 KB for 2025-12-31 [P].
* Testnet: `ledgers/testnet/` contains date-like prefix `2025-06-18/`; `.config.json` at the testnet root returns NoSuchKey [P]. Layout otherwise [U] (HAL-031).
* Bodies were **not** downloaded; the `LedgerCloseMetaBatch` XDR content is from activity-ledger F-3 [P, its date 2026-10-24/25].
* Capture: `scripts/capture-resolver-vectors.sh` -> `fixtures/time/resolver-vectors.json` (+ provenance).

#### S-SE-1: Stellar Expert ledger/time API [P, 2026-10-31]

* `GET https://api.stellar.expert/explorer/public/ledger/sequence-from-timestamp?timestamp=2026-01-01T00:00:00Z` -> `{"sequence":60559443,"timestamp":1767225596,"date":"2025-12-31T23:59:56.000Z"}`.
* Unix input: `1767225596` -> 60559443; `1767225595` -> 60559442 (`timestamp 1767225591`); `1767225597` -> 60559443. Exact-equal returns that ledger.
* `.../ledger/timestamp-from-sequence?sequence=60559443` -> same object; `sequence=1` -> `{"sequence":1,"timestamp":0,"date":"1970-01-01T00:00:00.000Z"}` (ledger 1 is not in the lake; ledger 2 is).
* `.../explorer/testnet/ledger/sequence-from-timestamp?timestamp=2026-01-01T00:00:00Z` -> sequence 246457 (testnet resets).
* `timestamp=2099-01-01T00:00:00Z` -> HTTP 400 `{"error":"Bad request. Invalid parameter: \"timestamp\".","status":400}`. (The P019 screen saw "Cannot resolve ledgers from the timestamp in the future" for a nearer-future value; message text varies, treat any 400 as `E_TIME_FUTURE`.)
* Latency: 10.7 s on the first call, then 0.73-1.2 s on 8 sequential calls. Response headers: `access-control-allow-origin: *`, served by Cloudflare. No rate-limit headers seen. Quota, SLA, terms of use: [U] (HAL-004, HAL-025).

#### S-HUBBLE-1: Hubble silver tables [P, stellar-docs commit `700ed32d` of 2026-10-22]

`docs/data/analytics/hubble/data-catalog/data-dictionary/silver/`: `trustlines-snapshot.mdx`, `accounts-snapshot.mdx`, `liquidity-pools-snapshot.mdx`, `contract-data-snapshot.mdx`, `evicted-keys-snapshot.mdx`, and `*-current` tables including `claimable-balances-current.mdx` (**no claimable-balances snapshot**). `index.mdx`: snapshots are SCD2 and "run on a daily basis ... not multiple changes that occur within the same day". Dataset path in the example SQL: `crypto-stellar.snapshots.trustlines_snapshot`. Columns: `trustlines_snapshot.balance` FLOAT, `accounts_snapshot.balance` FLOAT, `liquidity_pools_snapshot.asset_a_amount/asset_b_amount` FLOAT, `contract_data_snapshot.balance` STRING with `balance_holder`. [U] Whether the BigQuery dataset actually contains these tables today (no query run; needs a login).

#### S-SEP41: SEP-41 [P, stellar-protocol master `62a67297`, file last changed `4db3e802` 2026-09-15]

v0.5.2 (updated 2026-08-24), Draft. Events `approve`, `transfer`, `burn`, `mint`, `clawback`; single-value vs map data formats; `to_muxed_id`; no `total_supply` function; "a mint action that emits a mint event must increase total supply"; clawback is a burn with no separate event.

#### S-SEP57: SEP-57 [P, same master; file last changed `2b45c64e` 2026-09-09]

v0.4.0 (updated 2026-09-08), Draft. Used here only for `total_supply()` (line ~241) and the frozen-token events (`address_frozen`, `tokens_frozen`, `tokens_unfrozen`).

#### S-CONCORD-1: Concord docs [P, repo `useconcord/concord` commit `433d7a84` of 2026-10-26, MIT]

`docs/history-and-baselines.md`: classic assets use "baseline mode" from Horizon `GET /accounts?asset=` (current state) then CAP-67 events forward from RPC; "opening baseline ... omits liquidity pools, claimable balances, smart contracts via SAC"; contract tokens use "window mode" starting inside the RPC retention window (~7 days). `docs/corporate-actions.md`: the snapshot is frozen once, with ledger number, time and every holder's units. Issue #822 "Show and download the record-date snapshot holders of an action" open, 0 comments, updated 2026-10-16.

#### S-WB-1: SDF wallet-backend token tracking [P, doc `docs/architecture/token-tracking.md` read 2026-10-31]

Balance kinds native/classic trustline/SAC/SEP-41/LP; SAC rows `["Balance", holder]` with instance confirming a SAC; "On an empty database, live ingestion first loads the ledger-entry balances from the history archive's latest checkpoint" (relevant to HAL-012 option b); SEP-41 only kind built from events. Issue #676 (total supply) open.

#### S-NOTE-P015 (secondary, from the discovery note, repo evidence not re-read)

Hubble dbt `int_account_balances__contracts.sql`, seed `contract_token_balance_sources.csv`, stellar-etl#467 non-conforming tokens, discussion #1843 (classic events may change retroactively), discussion #1857.

### External repos and licences (as read; re-check before copying, G-LICENCE)

| Repo | Licence | Use |
|---|---|---|
| stellar/stellar-etl | Apache-2.0 | ideas for `get_ledger_range_from_times`; not copied |
| stellar/wallet-backend | Apache-2.0 | token-tracking ideas; not copied |
| useconcord/concord | MIT | comparison target |
| plimsoll-protocol/plimsoll-indexer | Apache-2.0 | pattern: hashed breakdown posted on-chain |

### Dependencies chosen at scaffold (crates.io versions resolved 2026-10-31)

`serde`, `serde_json`, `sha2` 0.10.9, `hex`, `thiserror` 2, `clap` 4; dev: `jsonschema` 0.30.0 (default features off; Draft 2020-12). See `Cargo.lock` after first build.

### Added 2026-11-03 (A1 build session)

#### S-RPC-1: mainnet RPC [P, 2026-11-03]

* `POST https://mainnet.sorobanrpc.com` `getLatestLedger` -> `protocolVersion: 29`, `sequence: 65289600`, `closeTime: 1793734039` (read at the start of the session). Used read-only for `getLedgerEntries` (upstream for untouched keys, tip comparison HAL-042), paced to <= 2 req/s.
* `getLedgerEntries` with a TTL key returns error `-32602 "ledger ttl entries cannot be queried directly"` [P, 2026-11-04]; TTLs come back as `liveUntilLedgerSeq` on the data/code entry instead.
* `getLedgerEntries` request/response members mirrored by `serve`: `keys`, `xdrFormat`; `entries[].{key, xdr, lastModifiedLedgerSeq, liveUntilLedgerSeq, extXdr}`, `latestLedger` (as observed in the HAL-042 capture, `fixtures/state/`).

#### S-LAKE-2: lake head and bandwidth [P, 2026-11-03]

* Newest partition `FC1BE7FF--65280000-65343999`; newest key at 2026-11-03 ~21:40Z: ledger 65,290,615 (listing).
* One object (ledger 65,290,615) is 156,450 bytes; it took 9.9 s (15.8 KB/s); four parallel GETs took 35.7 s in total (~5.5-16 KB/s each). The link was shared with other build agents, so this is a floor for this machine, not a property of the bucket [P: curl timings].
* `fixtures/lake/slice-001`: ledgers 65,290,000-65,290,019, 3,188,244 bytes (`slice.provenance.json`).

#### S-XDR-1: decoder and snapshot format [P, crates read from the local cargo registry 2026-11-03]

* `stellar-xdr` 28.0.0 (Apache-2.0): `LedgerCloseMeta` V0/V1/V2, `TransactionMeta` V0-V4, `LedgerEntryChange::{Created, Updated, Removed, State, Restored}`, `LedgerCloseMetaV1/V2.evicted_keys`, `TransactionResultMetaV1.post_tx_apply_fee_processing`. soroban-env-common 29.0.1 and 29.0.2 pin `stellar-xdr =28.0.0`; crates.io lists stellar-xdr 30.0.0 (2026-10-08) for protocol 30.
* `soroban-ledger-snapshot` 29.0.1 (Apache-2.0) `src/lib.rs`: `LedgerSnapshot { protocol_version, sequence_number, timestamp, network_id (hex), base_reserve, min_persistent_entry_ttl, min_temp_entry_ttl, max_entry_ttl, ledger_entries }`; `ledger_entries` serialises as the "V2" form `[{entry, live_until}]` and also reads the "V1" form `[[key, [entry, live_until]]]`.
* SAC ids: `stellar contract id asset` (CLI 25.2.0) for native, USDC (GA5Z...KZVN) and EURC (GDHU...NPP2) equal `hal_sources::decode::sac_contract_id` (`scripts/check-sac-id.sh`, 2026-11-03).

#### S-ORDER-1: apply order found by the pre-image check [P, 2026-11-04, `holders-at-ledger key-changes`]

* Ledger 65,293,159, account GAQ6...ZVF2: the operation pre-image of tx 334 already carries the sequence bump of tx 352 (Soroban); ledgers 65,293,160 and 65,293,162: a Soroban tx's bump pre-image follows a classic tx's operation. Hence SPEC 14.1 step 2 (classic phase, then Soroban bumps, then Soroban operations).
* Ledger 65,290,624: transactions 129 and 145 both extend one TTL from 65,809,010 to 65,809,024 with the same pre-image (parallel clusters), hence the max rule in SPEC 14.2.

#### S-DECODE-1: decode and index measurements

See README "Measured" (HAL-043). Numbers there are [P] measurements on this machine with the stated window; anything beyond the window is [E] with the method stated.

### Dependencies added 2026-11-03

`stellar-xdr` =30.0.0 (Apache-2.0), `zstd` =0.13.3 (BSD-3-Clause; libzstd BSD/GPLv2 dual, used under BSD), `ureq` 2 (MIT OR Apache-2.0, rustls), `redb` 2.6 (MIT OR Apache-2.0), `base64` 0.22 (MIT OR Apache-2.0). Dev/test only: `soroban-sdk` =29.0.1 with `testutils` in the separate `fork-test/` workspace (Apache-2.0). No code copied (G-LICENCE); licence list goes to the `docs/THIRD_PARTY.md` cross-project request.

### Not verified

* Stellar Expert quota/terms/SLA; when the endpoints were added.
* Any Hubble query result (login required).
* Native Rust decode cost; size of a history-archive checkpoint.
* Whether SDF or others host a ledger-time index (searched GitHub only, see PRIOR-ART).

### Testnet lake and protocol 30 (2026-12-03) [P]

* `https://aws-public-blockchain.s3.amazonaws.com/v1.1/stellar/ledgers/testnet/2025-12-18/`: same partition and key layout as pubnet, one ledger per object, Test SDF passphrase in `.config.json`; head about 6,047,750. The dated prefix changes at a testnet reset.
* Testnet RPC `getVersionInfo`: protocol 30, stellar-core 30.0.0. `stellar-xdr` 28.0.0 fails on these ledgers (`LedgerCloseMetaBatch: xdr value invalid`); 30.0.0 decodes ledgers 6,046,838-6,047,752 with 120,507 pre-image checks and 0 mismatches.
* OpenZeppelin `stellar-tokens` 0.7.1 `src/fungible/storage.rs`: `FungibleStorageKey::{Meta, TotalSupply}` in instance storage, `Balance(Address)` persistent `i128`.

## Deploy and publish checklist (later phase)

Nothing here has been deployed or published (2026-11-08). This is the list of mechanical steps for when the user decides to launch. Agents do not run them: publishing, hosting accounts and logins are the user's (G-OUTREACH).

### What must never happen

* **No mainnet writes, ever** (G-VALUE). The tool has no signing code and holds no keys; keep it that way. No hosted variant may accept or store user keys.
* No secrets in the repo, the static sites or CI logs. None are needed: every read is anonymous (AWS Open Data lake, public RPC, public Horizon).
* Do not host decrypted or private data (G-LEGAL); HAL only handles public ledger data.
* Do not describe snapshots of assets older than the indexed window as complete. The UI and the files already say `unreconciled`; marketing copy must too.

### 1. Static sites

| Site | Build | Output | Size (2026-11-08) | Notes |
|---|---|---|---|---|
| Snapshot Explorer | `cd web && pnpm install --frozen-lockfile && pnpm build` | `web/dist/` | 2.5 MB | `base: './'`, so it works under any path. Needs https (WebCrypto). Data is baked in from `fixtures/explorer/` at build time |
| Docs | `cd site && pnpm install --frozen-lockfile && pnpm build` | `site/dist/` | 1.5 MB | Set `site:` in `site/astro.config.mjs` to the final URL (enables the sitemap) |

Any static host works (GitHub Pages, Cloudflare Pages, Netlify, S3 + CloudFront). No server, no env vars. Suggested headers:

```
Content-Security-Policy: default-src 'self'; connect-src 'self' https://horizon.stellar.org; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'
```

(`'unsafe-inline'` covers the inline theme script in `index.html`; replace it with a hash if the host supports it. `connect-src` lists Horizon for the optional live read.)

Link the two sites to each other once their URLs exist (the explorer has no docs link yet because the URL is unknown).

### 2. Rust crates and binary

Today every crate has `publish = false` (workspace `Cargo.toml`) and version `0.0.0`.

1. Set `version = "0.1.0"`, remove `publish = false`, add `repository`, `homepage`, `readme`, `keywords`, `categories` in `[workspace.package]`.
2. Run `cargo deny check licenses` (HAL-035) and add `NOTICE` / `docs/THIRD_PARTY.md` entries for bundled licences.
3. Publish in dependency order: `sik-holders-at-ledger-core`, `-time`, `-sources`, `-assets`, `-reconcile`, `-state`, `-cli` (`cargo publish -p <name>`). Crate names are free on crates.io as far as checked [U: re-check right before publishing].
4. Release binaries: `cargo build --release -p sik-holders-at-ledger-cli` for linux-x86_64, linux-aarch64, macOS (aarch64, x86_64), Windows; attach to a GitHub release with SHA-256 sums. `rust-toolchain.toml` pins 1.97.1.
5. `stellar-xdr = "=30.0.0"`: re-run `fork-test/` after any change of it, because soroban-sdk 29 reads the export with 28.

### 3. JSON-RPC server (optional hosted read-only service)

`holders-at-ledger serve --db <index> --addr 0.0.0.0:8001 --upstream https://mainnet.sorobanrpc.com` behind a reverse proxy with TLS and rate limiting. Needs a machine with the index on local disk: about 1.1 MB per indexed ledger today (1.08 GB for 1,285 ledgers [P]; about 17 GB per day [E]). Run `index --last K` on a timer until follow mode exists (HAL-045). No env vars; flags only.

### 4. GitHub Action (proposed, not built)

A composite action `snapshot-at-record-date`: inputs `asset`, `ledger`, `index-cache` (actions/cache key); steps: build or download the binary, `index --from <window start> --to <ledger>`, `snapshot --assert-new|--baseline-csv`, `verify`, `python3 scripts/verify-snapshot.py`, upload the JSON as an artifact. Cache the lake objects between runs. Read-only; needs no secrets.

### 5. Testnet / contracts

None. HAL deploys no contracts, on testnet or mainnet. Testnet *reading* is HAL-031 (not built).

### 6. Before calling it production

* External review of the decoder apply order (SPEC 14.1), the index and the reconciliation rules ([Risks](#risks)).
* Run `compare-tip` on a fresh window and on protocol < 23 ledgers; record results in `fixtures/state/`.
* Re-run the prior-art search ([Prior art](#prior-art)), in particular rs-soroban-sdk PR #1657 and stellar-rpc #375, before any public claim.
* Replace `fixtures/explorer/` with a window that includes the asset the audience cares about, re-run `scripts/capture-explorer.sh`, rebuild `web/`.
* Run `cargo audit` (workspace and `fork-test/`) and `pnpm audit` in `web/` and `site/`; the npm side was never audited from the build machine (RISKS.md HAL-R20).
