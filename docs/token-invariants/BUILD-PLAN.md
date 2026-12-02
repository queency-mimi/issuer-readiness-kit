# token-invariants: BUILD-PLAN

Estimates are `[E]`: engineer-days summed from ticket sizes (S 0.5, M 1, L 2), one engineer per ticket, no blockers. None measured.

| Milestone | Scope | Tickets | Exit criteria | Estimate [E] | Needs the user |
|---|---|---|---|---|---|
| **M0 Scaffold** (done 2026-10-31) | Catalogue (61 invariants, 17 implemented), model, runner, minimal subject, 7 executable scenarios, export + schema, CLI, smoke tests | n/a | `cargo test --workspace` green; export validates; 7 scenarios pass on the subject | done | no |
| **M1 Prove the catalogue can fail** | Check script, schema suite, wasm build, remaining core SEP-41 invariants, mutant matrix | INV-001, 002, 004, 005, 006 | every implemented invariant is caught by at least one mutant; wasm builds; schema suite green in Rust and Python | 4.5 days [E] | no |
| **M2 SEP-41 depth** | Auth, expiry, muxed, clawback, zero/self policy, SAC run, counterexample exporter, ActionSet | INV-007..014 | SEP-41 pack fully `implemented` (22 + 10 invariants) except those blocked by tooling; SAC run documented | 8 days [E] | no |
| **M3 OZ subjects** | Spike on OZ/SDK versions, OZ fungible, allowlist, blocklist as subjects | INV-003, 016, 017, 018, 030 | `oz-allowlist` and `oz-blocklist` packs fully implemented; OZ base passes `sep41-core` with documented format differences | 6.5 days [E] | licence/attribution entries applied by the user (programme docs) |
| **M4 SEP-57** | RWA subject, supply/mint/burn/forced_transfer, freeze/pause/recovery/batch, authority/compliance | INV-019..021 | `sep57-trex` pack implemented; fixture size for RWA documented | 5 days [E] | no |
| **M5 Interop and reality** | Export drift guard, TS reader, ScenarioPack mapping, drift detector, standards watcher, testnet/fork | INV-015, 022..026, 028, 029, 031 | dtc-kit can consume the export; one deployed testnet token run; fork feasibility decided | 10 days [E] | dtc-kit schema (INV-015); testnet run needs user go-ahead; any reports upstream are the user's |

Total `[E]`: about 34 engineer-days, or 2 calendar weeks for three engineers. The programme roadmap puts first SEP-41 invariants in Phase 0 and SEP-57/allowlist as conformance packs in Phase 2 [P: docs/ROADMAP.md]; this plan is consistent with that order. The P029 screen's own estimate was "about 20 invariants" for the first deliverable [P: screen_I1_devtools.md]; the catalogue is already larger, but only 17 are implemented.

## Critical path

INV-005 -> INV-006 (mutants) -> INV-007 (ActionSet) -> INV-019 (RWA subject) -> INV-020/021. INV-003 (spike) gates all OZ work and is a half-day.

## What needs the user

1. Sign-off on the SDK pin (25 per the CLI template) versus following OZ's current line (28) if INV-003 shows OZ 0.7.0 is unusable.
2. Appetite for upstream reports (draft only): OZ trait docs vs emitted event data format; OZ allowlist mint gating.
3. dtc-kit owner contact for `ScenarioPack` (G-OUTREACH: the user contacts).
4. Go-ahead and a funding path before any testnet run (INV-022); no mainnet writes ever (G-VALUE).
