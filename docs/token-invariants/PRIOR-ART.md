# token-invariants: PRIOR-ART

## Re-check 2026-11-03 (TIN-001, session rule 1): invariant packs + A3 census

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

## Original scaffold search (2026-10-31)

Searched on **2026-10-31** by a scaffold agent, read-only (`gh api` repository search and repo metadata, `gh api` file reads of stellar-protocol and OpenZeppelin/stellar-contracts, crates.io API, `stellar` CLI run locally). GitHub search was flaky (some queries returned empty lists or a connection error; an empty list is weak evidence). Earlier programme verdicts of "nobody built this" were wrong repeatedly (docs/AGENT_GUIDE.md); this file makes **no novelty claim**. G-NOVELTY is satisfied only for the sources searched below; the list of what was not searched is explicit.

## Verdict (re-checked)

The discovery verdict (screen_I1_devtools.md, P029) stands as PARTIAL: the generic harness space is crowded (SDF teaches cargo-fuzz and cargo-mutants; at least six invariant/fuzz/mutation repos were created in 2026). What we did not find in the searched sources is a **maintained, standard-derived invariant pack for SEP-41, SEP-57 and OZ allowlist/blocklist with a portable export**. brson/soroban-token-fuzzer targets tokens but is stale (last push 2024-03-24). Read this as "not found in the searched sources".

## What exists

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

## Candidate reuse (G-LICENCE: ideas only unless attributed)

* Breakwater / Soroban-Fuzzer (Apache-2.0): possible *backends* for our invariants (INV-029); reuse by dependency only.
* soro-mutants (Apache-2.0): mutation operators map to our mutant matrix (INV-006); ideas only.
* OZ `stellar-contracts` (MIT): dev-dependency subject (INV-016..019), exact version, attribution.

## Searched

GitHub repositories named above; SEP-41 and SEP-57 texts and histories (`gh api` commits); OZ `stellar-contracts` releases, tags, `Cargo.toml` at v0.5.1/0.6.0/0.7.0/0.7.3/0.8.0, `packages/tokens/src/fungible/**` and `rwa/mod.rs` at v0.8.0; crates.io for `soroban-sdk`, `stellar-tokens`, `stellar-contract-utils`, `stellar-access`, `stellar-macros`; the local `stellar` CLI template.

## Not searched (G-NOVELTY)

OpenZeppelin repos other than `stellar-contracts`; SDF repos beyond `stellar-protocol` and docs listings (e.g. `soroban-examples` token tests, `rs-soroban-sdk` tests); Certora Sunbeam and other formal-verification vendors' public suites; CoinFabrik/OtterSec/Veridise audit repositories; crates.io and npm keyword searches for "sep41"/"token conformance"; non-GitHub forges; Discord and forums; SCF project pages and hackathon galleries; repos created before 2026-01-01 other than those named.
