# holders-at-ledger

> Part of the [Issuer Readiness Kit](../../README.md). Written for the standalone project: see [how to read paths](../README.md#reading-the-per-tool-documents).

An open, ledger-exact, holder-complete, hash-verifiable record-date snapshot of a Stellar asset: classic trustlines, claimable balances, liquidity-pool reserves, and SAC / SEP-41 / SEP-57 contract-token balances, at ledger N or time T, reconciled to total supply, with a deterministic SHA-256 so a third party can re-run it and compare. Library plus CLI (Rust). Consumers: `dtc-kit/reconciliation` and Concord (`docs/ARCHITECTURE.md`). A time T is resolved only within the ledgers already indexed (`snapshot --index`); the standalone `resolve-time` command, which would look a time up from public sources, is not built.

**Status: investor MVP (2026-11-08), first working version 2026-11-04.** Demo: `DEMO.md`; launch checklist: `DEPLOY.md`. Two parts. (1) **State at any past ledger** (idea A1, stellar-rpc#375): a ledger-entry version index built from the public Galexie lake answers `getLedgerEntries(keys, ledger=N)` through a library, the CLI and a local JSON-RPC server, and exports state at N as a soroban-ledger-snapshot file. (2) The **record-date holder snapshot** now runs on top of that index. Prior-art re-check 2026-11-04: partial overlap, not a stop. SDF's draft rs-soroban-sdk PR #1657 reads past-ledger state per key for fork testing, so the fork export is kept thin (see `PRIOR-ART.md`). No novelty claim is made. Nothing here signs or sends a transaction, holds a key, or needs a login.

## Read in this order

`DEMO.md` -> `SPEC.md` (normative; section 14 = state at ledger) -> `ARCHITECTURE.md` -> `TASKS.md` (HAL-001..047) -> `TESTING.md` -> `RISKS.md` -> `PRIOR-ART.md` -> `SOURCES.md`.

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
| Dependencies | `cargo audit` 2026-11-08 on the workspace: no vulnerabilities after bumping `zstd` 0.13.3 to 0.13.4 (RUSTSEC-2026-0391, stream-reuse data leak). `fork-test/` (test harness only, not shipped) still reports RUSTSEC-2026-0387 on `crypto-bigint` 0.5.5, pulled in by soroban-sdk 29.0.1; not fixable here (see `RISKS.md` HAL-R20). npm dependencies were not audited (registry unreachable from the build machine); all are exact-pinned with lockfiles. Re-run 2026-12-07: `serde_json` and `url` updated to patched releases; `crypto-bigint` 0.5.5 and `curve25519-dalek` still reported (see `RISKS.md` HAL-R20) |
| Not done (later phase) | hosting, crates.io publishing (`publish = false`), release binaries, external review (`DEPLOY.md`) |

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
* Network, read-only: `bash scripts/capture-resolver-vectors.sh` -> wrote `fixtures/time/resolver-vectors.json`; the layout, Stellar Expert and Hubble-docs facts in `SOURCES.md` were checked the same day.
* Not run: anything needing a Google Cloud login (BigQuery), live resolver/lake integration tests (not written yet), lake body downloads (none were made), `cargo deny` (HAL-035).
* A cold `cargo test --workspace` took about 3 minutes here because `jsonschema` (dev-dependency of the CLI tests) compiles regex engines; the CLI integration tests then take about 20 s.
