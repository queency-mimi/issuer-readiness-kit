# holders-at-ledger: investor brief

<!-- SPDX-License-Identifier: Apache-2.0 -->

**Who held a Stellar asset at ledger N, reconciled to supply and sealed with a hash anyone can recompute.** Open source (Apache-2.0): Rust library, CLI, local JSON-RPC server, and a browser explorer. Date of this brief: 2026-11-08. Tags: [P] primary/measured, [S] secondary, [E] estimate, [U] unknown.

## Problem

Tokenised funds, bonds and stablecoins pay coupons and dividends, hold votes and settle corporate actions against the holder list at a **record date**. On Stellar, the public tools do not give that list at an exact past ledger in a form a third party can check:

* Explorers and SDF's wallet-backend give **current** holders only; Stellar Expert's holder API has no ledger parameter [P: PRIOR-ART.md, 2026-11-03].
* SDF's Hubble dataset has **day-level** snapshots, needs a Google Cloud login, stores balances as FLOAT and has no claimable-balance snapshot [P: stellar-docs Hubble pages, read 2026-10-31, SOURCES.md S-HUBBLE-1].
* Stellar RPC serves **current** ledger state; historical state is an open issue (stellar-rpc #375, open since 2025-02-26, no linked PR) [P: PRIOR-ART.md, re-checked 2026-11-03].
* An open record-date tool (Concord) states in its docs that its opening baseline **omits liquidity pools, claimable balances and SAC contract holders**, and contract tokens only work inside the ~7-day RPC window [P: Concord `docs/history-and-baselines.md`, commit 433d7a84, 2026-10-26; SOURCES.md S-CONCORD-1].

A holder list that silently misses pools, claimable balances or contract wallets pays the wrong people, and nobody can prove otherwise afterwards.

## What it does

1. **State at any past ledger.** Reads the public ledger archive (the Galexie lake on AWS Open Data, anonymous HTTPS) into a version index, then answers `getLedgerEntries(keys, ledger = N)` through a library, CLI and JSON-RPC server, and exports that state for Soroban fork tests.
2. **Record-date holder snapshot.** Lists every holder class of a classic asset and its Stellar Asset Contract: trustlines, contract balances, claimable balances, pool reserves. Reconciles the sum to an independent supply figure (the contract's mint, burn and clawback events). Calls it `exact` only if every class is included and the delta is zero to the last unit; otherwise `unreconciled` or `mismatch`, with the reason sealed in the file.
3. **Verifiable.** Two SHA-256 hashes over a canonical JSON form. Three verifiers that share no code (Rust, Python stdlib, browser) recompute them.

## Who it is for

Transfer agents and issuers of tokenised securities on Stellar (record dates, corporate actions); the kit's own `dtc-kit` reconciliation and Concord as consumers; auditors who need to re-derive a holder list; Soroban developers who need past state for fork tests and simulations.

## Measured today (real pubnet data; nothing simulated)

| Figure | Value | Source |
|---|---|---|
| Rebuilt state vs live mainnet RPC at the head of a fresh 250-ledger index (current decoder, separate from the 1,285-ledger snapshot index) | 158 of 158 matched (99 entries, 59 absences), 0 mismatches; 71 skipped (changed after head), 9 not comparable (live in the index, absent from an RPC 175 ledgers ahead), 2 unresolved | [P] `fixtures/state/tip-compare.json`, ledger 65,375,697, 2026-11-08 (earlier 189-of-189 capture of 2026-11-04 kept in `fixtures/state/archive/`) |
| Decoder self-check while indexing 1,285 pubnet ledgers | 2,198,642 pre-image checks, 0 mismatches | [P] `fixtures/state/ingest-rebuild-1285.report.json`, 2026-11-08 |
| Sealed snapshots of real assets | 49 snapshots of 8 assets: 45 `exact`, 4 `unreconciled` (USDC, AQUA: predate the window) | [P] `fixtures/explorer/`, 2026-11-08 |
| Determinism | robovac at ledger 65,290,900: same `snapshotHash` from two index builds and two code paths (2026-11-04, 2026-11-08) | [P] `fixtures/golden/`, `fixtures/explorer/` |
| Independent verification | Rust, Python and browser verifiers agree on all 49 files | [P] `scripts/capture-explorer.sh`, `web/test/` |
| Fork export | 118-entry pubnet state loads in soroban-sdk 29.0.1; 5 SAC balances equal | [P] `fixtures/fork/`, 2026-11-04 |
| Cost | 1,285 ledgers: 200 MB of archive objects, 1.08 GB index, 15 min to build from cache on a shared 4-core laptop CPU | [P] 2026-11-08 |
| One day of history | about 17 GB of index, about 1 CPU-hour | [E] linear extrapolation, not measured |

## Why Stellar

Classic assets, their contract (SAC) form, claimable balances and AMM pools all hold supply in different ledger entries; a correct record-date list must cover all of them, and CAP-67 events (protocol 23+) give an independent supply check for classic assets. Stellar's public ledger archive makes every past ledger readable without a node or a login, so a holder list can be rebuilt by anyone.

## Roadmap

1. **Holder-complete lists for established assets** (USDC and other assets older than the window): a baseline at the window start without a login (HAL-012), then the Hubble route for users who have it (HAL-010/011).
2. Longer windows: value compression, pruning and follow mode (HAL-045); measured, not extrapolated, cost of a 7-day window.
3. Snapshot at a date and time (HAL-004..006); RC-04..06 supply cross-checks; SEP-41 custom tokens (HAL-017/018); native XLM (HAL-035).
4. Hosted read-only explorer and a GitHub Action that seals a snapshot at a record date.

## Risks and gates

* **Unaudited.** No external review of the decoder, index or reconciliation (`RISKS.md`).
* **Coverage limits today:** a 1,285-ledger window (about two hours of pubnet); established assets stay `unreconciled` until a baseline exists; protocol < 23 ledgers not tested.
* **G-VALUE:** read-only; never signs or sends transactions. **G-OUTREACH:** no contact with SDF or vendors without the user. **G-NOVELTY:** prior-art search in `PRIOR-ART.md` found partial overlaps (SDF draft rs-soroban-sdk PR #1657 for per-key past state; Hubble; Concord; Allium). No "first" claim is made.
* Dependencies on third parties: the AWS Open Data lake (anonymous, no SLA [U]); mainnet RPC only for keys the window never touched.

## What launch needs

Static hosting for `web/dist` (2.5 MB) and `site/dist`; publishing the crates (`publish = false` today) and a release binary; an external review of decoding and reconciliation; a machine with about 20-120 GB of disk for multi-day windows; a decision on the baseline source. Checklist: `DEPLOY.md`.
