# holders-at-ledger: PRIOR-ART

Searched on **2026-10-31** by a scaffold agent, read-only (`gh api` repository search and file reads, `curl` GET/HEAD, crates.io API). Method for repos created since 2026-01-01: GitHub repository search with keyword sets, then reading hits. GitHub search was flaky (several queries returned empty lists; an empty list is weak evidence). Earlier programme notes were wrong repeatedly on "nobody built it" (docs/AGENT_GUIDE.md pitfalls); nothing here is a novelty claim. G-NOVELTY: this file satisfies the dated-search requirement only for the sources listed under "Searched"; the list under "Not searched" is explicit.


## Re-check 2026-11-03 (HAL-037; state at any past ledger + record-date snapshot)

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

### Scope decision (rule 1: partial overlap narrows scope)

* **Fork export overlaps SDF's own draft (PR #1657)** for "state at N for a key". HAL does not compete with it: the fork export is kept small (one command, writes the existing `soroban-ledger-snapshot` JSON) and is positioned as an output format of the index, and as a possible indexed backend for #1448/#1657 (draft note in `drafts/`, G-OUTREACH: the user decides whether to send). If #1657 merges, HAL's `fork` should become a thin adapter onto it.
* **Indexed `getLedgerEntries(keys, ledger=N)` JSON-RPC server over the lake** and the **ledger-exact, holder-complete, hash-verified record-date snapshot**: not found in the searched sources. These are HAL's core.
* No novelty claim is made (G-NOVELTY): "not found in the searched sources" only.

## Verdict (2026-10-31, kept for history)

The discovery verdict stands as PARTIAL: day-grain snapshots (Hubble), current-state holder lists (Stellar Expert, wallet-backend), event-replay record-date snapshots limited to the RPC window (Concord), and vendor per-change tables (Allium) exist. What we did not find, and what this project targets: an **open, runnable, ledger-exact, holder-complete (claimable balances, pool reserves, contract holders) record-date snapshot with a deterministic hash, a published schema and an independent verifier**. Treat that as "not found in the searched sources", not as "nobody has it".

## What exists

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

## Candidate reuse (G-LICENCE: ideas only until attributed)

* stellar-etl (Apache-2.0): bisection logic for time->ledger and the datastore model. We re-implemented from the lake layout (verified independently). Reusing code requires `NOTICE` + `docs/THIRD_PARTY.md` entries.
* wallet-backend (Apache-2.0): SAC classification by instance entry; SEP-41 spec comparison by `contractspecv0`. Ideas for HAL-017/018.
* stellar-xdr crate (Apache-2.0) as a dependency for HAL-009 (not copied code).

## Searched

GitHub repositories (queries above), SDF repos named in the table, stellar-docs Hubble silver listing and trustlines/contract-data/LP/claimable pages, Concord docs (`history-and-baselines.md`, `corporate-actions.md`) and issue #822 metadata, wallet-backend `token-tracking.md`, Stellar Expert endpoints, the Galexie lake listing, crates.io for `soroban-sdk`/OZ crates (sister project).

## Not searched (G-NOVELTY)

OpenZeppelin repos beyond `stellar-contracts` listing; vendors' non-public products (Taurus, Fireblocks, BitGo, Securitize, Vertalo, Tokeny corporate-action modules); Mercury, Bitquery, Dune and Goldsky dataset contents (only the discovery notes' summaries); StellarIndex (repo 404 in the discovery note); npm and PyPI; non-GitHub forges; Stellar Discord/forums; SCF project pages; any repo created before 2026-01-01 other than those named; crates.io for holder/snapshot crates (not queried).
