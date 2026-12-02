# token-invariants: MVP plan

<!-- SPDX-License-Identifier: Apache-2.0 -->

Date: 2026-11-08. Goal: an investor-ready, working MVP. Hosting, crates.io publishing and deployment come later (`DEPLOY.md`); this plan makes them mechanical. Skill used for the plan: writing-plans.

## 1. Current state (2026-11-08, before this plan)

* Rust workspace, 5 crates (spec, harness, subject-min, cli, census). `scripts/check.sh` green on 2026-11-04: 46 tests, 17/17 planted bugs caught [P: README "Verified on"].
* Catalogue: 61 invariants, 30 implemented (all `sep41-core` except IV-S41-02/06). The 31 others are `planned`: SEP-57 (IV-T57-01..14), OZ allowlist (IV-OZA-01..08), OZ blocklist (IV-OZB-01..07).
* The OZ-dependent tickets (INV-016..021) were never started because the INV-003 spike (can OZ `stellar-tokens` build with our `soroban-sdk` 25 pin?) was open.
* Census: 45 mainnet tokens, committed fixtures with provenance (2026-11-04), deterministic offline re-analysis.
* No demo surface; no DEMO/PITCH/DEPLOY docs. `target/` is 9.3 GB: every new compile must reuse it (same `soroban-sdk` line).

## 2. MVP definition: what an investor sees in 3-5 minutes

**Web app `web/`** (Vite + React + TS strict + Tailwind v4, static, data from committed JSON):

1. **Overview**: one sentence, gate badges (DEMO-ONLY subjects, NOT AN AUDIT, MAINNET READ-ONLY), the headline counts (invariants implemented per pack, planted bugs caught, census tokens) each with a provenance chip (which run, which date).
2. **Invariant catalogue**: all 61 invariants, filter by pack/status/basis, each with statement, source (SEP section or OZ file + commit), level, status, and which subject it was checked against. Planned ones are shown as planned, never as passing.
3. **Planted-bug results**: the mutant matrix (minimal subject + OZ subjects): bug, the invariant that must fire, the result of the last real run (recorded from `scripts/mutants.sh` output, with timestamp).
4. **Subjects**: which tokens the packs ran against (minimal SEP-41 token, Stellar Asset Contract in testutils, OZ fungible/allowlist/blocklist/RWA wrappers), with the test command and the recorded result.
5. **Mainnet census**: 45 tokens, replay verdicts, event shapes, interface deviations; chart + table view; labelled "recorded mainnet capture, ledgers 65,173,046..65,293,974, 2026-11-04".
6. **Reproduce**: exact commands.

**Surface choice:** web app only (the recommended surface). The developer-tool side is a Rust library + CLI whose docs are the README/SPEC; a separate docs site would duplicate them without adding a demo moment. Reason recorded here per the task rules.

## 3. Tasks (this session)

| Id | Task | Acceptance |
|---|---|---|
| M1 | INV-003 spike: OZ `stellar-tokens` with `soroban-sdk` 25.3.2 | crates.io check: 0.7.0/0.7.1 declare `soroban-sdk ^25.3.0`, 0.7.2+ need 26, 0.8.0 needs 28; `cargo check` of a workspace crate with `=0.7.1` succeeds without a second soroban-env-host; result table in SPEC 2 |
| M2 | Harness extension (INV-007 scope needed here): list-managed and SEP-57 runners that reuse the SEP-41 model | unit tests for the new models |
| M3 | INV-018: OZ fungible base as a second SEP-41 subject | `sep41-core` runner passes unchanged (proptest + fixed sequences); differences documented |
| M4 | INV-016/017: OZ allowlist and blocklist subjects; IV-OZA-01..08, IV-OZB-01..07 | proptest + negative cases; planted bugs in our wrapper caught by the named invariant |
| M5 | INV-019..021: OZ RWA subject with stub identity verifier and compliance contracts; IV-T57-01..14 as far as feasible | each flipped invariant has a passing test and a catching mutant; anything not reached stays `planned` with its ticket |
| M6 | Demo data: `scripts/demo-data.sh` -> `web/src/data/*.json` from the CLI export, census.json, recorded mutant/test runs (with timestamps) | no hand-typed numbers in the UI |
| M7 | `web/` app | `pnpm build` offline, typecheck strict |
| M8 | DEMO.md, PITCH.md, DEPLOY.md, README status table, TASKS statuses, SPEC table | numbers traced to files |

## 4. Explicitly left out (and why)

* **`run` against a deployed testnet token (INV-022)**: BLOCKED by design, needs user review; the demo shows it as not yet available.
* **Fork runs against mainnet state (INV-023)**, coverage-guided fuzzing (INV-029): spikes, not on the demo path.
* **Upgrading to OZ 0.8.0 / soroban-sdk 28**: would compile a second Soroban host stack (several GB on a 9.3 GB target) and break the CLI-template pin. We test OZ 0.7.1, the newest OZ line that shares our SDK; the demo says so. Moving the pin is a later one-ticket change.
* **Census refresh**: reuse the 2026-11-04 fixtures (no multi-hour network job). TIN-004..010 stay TODO.
* **`ScenarioPack` mapping (INV-015)**: blocked on dtc-kit.
* **Live mode**: the census needs data-lake XDR decoding; a browser live mode would be a different, lesser check. Not built; the census tab says "recorded capture".
* Hosting, crates.io publishing: later phase, `DEPLOY.md`.

## 5. Outcome (2026-11-08)

| Id | Result |
|---|---|
| M1 | Done: OZ 0.7.1 builds on our SDK once `stellar-governance` is pinned (SPEC 2) |
| M2 | Done: `Extension` trait; `listed.rs` and `rwa.rs` extensions with unit tests |
| M3 | Done: OZ fungible passes `sep41-core` unchanged |
| M4 | Done: IV-OZA-01..08, IV-OZB-01..07, 15 wrapper mutants |
| M5 | Done: IV-T57-01..14 (batch functions not in OZ 0.7.1, moved to INV-032); two OZ 0.7.1 deviations pinned by tests |
| M6 | Done: `scripts/record-tests.sh`, `MUTANTS_JSON` in `scripts/mutants.sh`, `scripts/demo-data.sh` |
| M7 | Done: `web/` builds offline; screenshots checked light/dark, 1440 and 390 px |
| M8 | Done: DEMO.md, PITCH.md, DEPLOY.md, README, TASKS, SPEC, TESTING, RISKS |

Skills used: writing-plans (plan), design-taste-frontend + high-end-visual-design + dataviz (web app; the kit `design/DESIGN.md` governs specifics: no entry animations, no pills, accent for chrome only), verification-before-completion (final checks).
