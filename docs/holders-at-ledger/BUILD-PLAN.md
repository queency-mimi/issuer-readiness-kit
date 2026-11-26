# holders-at-ledger: BUILD-PLAN

Estimates are `[E]`: an engineer-day count from the ticket sizes in `TASKS.md`, assuming one agent or engineer per ticket and no external blockers. None was measured. Tickets are referenced by id.

| Milestone | Scope | Tickets | Exit criteria | Estimate [E] | Needs the user |
|---|---|---|---|---|---|
| **M0 Scaffold** (done 2026-10-31) | Docs, schema, canonical hashing, CLI `verify`/`seal`, pure helpers, smoke tests | n/a | `cargo test --workspace` green, example hash reproduced by independent Python | done | no |
| **M1 Time + hardening** | Real resolvers, schema conformance suite, cross-language hash vectors, check script | HAL-001..006 | `holders-at-ledger resolve-time --at 2026-01-01T00:00:00Z` returns ledger 60559443 via both resolvers and they agree; conformance fixtures pass in Rust and Python | 6-8 days [E] | no |
| **M2 Baseline + replay core** | CSV baseline, lake head/fetch/cache, native XDR decode, decode-cost spike, Hubble semantics spike | HAL-007..012, HAL-024 | A recorded 50-ledger lake slice decodes to `EntryChange`s that match an independent decoder (stellar-cli `xdr`) for classic entries; HAL-011/HAL-024 decisions written into SPEC | 10-14 days [E] | HAL-011 and HAL-010 need a Google Cloud login (the user) or an exported file from the user |
| **M3 Holder classes** | Trustline+native, claimable, LP reserve (+look-through), SAC, SEP-41 profiles, classification | HAL-013..018, HAL-036 | Each class passes fixture tests; a synthetic mixed-asset replay yields the expected holders | 10-14 days [E] | no |
| **M4 Reconcile + end-to-end** | Checks RC-01..06, event-delta, contract supply, external check, `snapshot` command, determinism test | HAL-019..023, HAL-029 | `snapshot` on a recently issued classic asset (no-baseline mode, short window) returns `exact`, byte-identical on two runs, verified by `verify` and the Python verifier | 8-10 days [E] | no |
| **M5 Real-data validation** | Golden real snapshot, differential vs Stellar Expert holders, Concord comparison, exception corpus | HAL-025..027, HAL-033 | A published fixture of a real asset at a real ledger with provenance; documented disagreements with Concord/Stellar Expert explained | 6-10 days [E] | Concord comparison needs a Concord export or running it; a BENJI-class comparison needs a Hubble export (user) |
| **M6 Consumers + release hygiene** | dtc-kit contract test, perf, testnet, frozen tokens, native asset, licence tooling | HAL-028, HAL-030..032, HAL-034, HAL-035 | dtc-kit/reconciliation can ingest the sealed example; `cargo deny` clean; runbook reviewed by the user | 8-12 days [E] | schema review with dtc-kit owner; any outreach is the user's (G-OUTREACH) |

Total `[E]`: roughly 50-70 engineer-days, i.e. about 3-4 weeks for a team of three working in parallel on independent crates. The P019 screen estimated "2-4 weeks" for classic + LP + SAC from Hubble plus replay [P: screen_H_P019.md]; this plan is longer because it also covers claimable balances, SEP-41 profiles, reconciliation and determinism, and because the screen assumed BigQuery access.

## Critical path

HAL-009 (native decode) -> HAL-013 (trustlines) -> HAL-019 (end-to-end) -> HAL-026 (real golden). Everything else can run alongside.

## What needs the user

1. A Google Cloud project (or a Hubble export file) for HAL-010/011 and any old-asset baseline; agents may not log in.
2. Decision on the claimable-balance policy if HAL-012/014 find no cheap baseline (SPEC 5.4).
3. Whether to approach SDF/Stellar Expert about a documented quota or a lake-hosted checkpoint index (G-OUTREACH: user sends).
4. Go/no-go after the demand gate: the programme notes record no named buyer for a record-date artefact [P: corporate_action_payout_engine.md, screen_H_P019.md]; do not invest beyond M4 without it.
