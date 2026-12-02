# token-invariants: investor brief

<!-- SPDX-License-Identifier: Apache-2.0 -->

One page. Facts are tagged: [P] primary source or run read on the date given, [I] inference, [E] estimate. Run evidence lives in `fixtures/runs/` and `census/`.

## Problem

Stellar tokens are specified in prose (SEP-41 for every token, SEP-57 for regulated real-world assets) and built from libraries (OpenZeppelin `stellar-contracts`). Nothing executable sits between the text and a deployed token, so deviations surface in production, in indexers and wallets:

- Comet's CPAL token "mints shares without emitting an event"; Stellar's wallet-backend hides it with a hand-maintained YAML list (wallet-backend issue #610, PR #764) [P, read 2026-11-03].
- stellar-etl issue #467 says non-conforming tokens are "handled by exclusion lists in monitoring" [P, open, updated 2026-09-18]; SDF's Hubble keeps a hand-curated seed of such tokens (`contract_token_balance_sources`, 25 rows) [P, 2026-11-03].
- SDF's own Go event verifier skips contract-held balances because "there is no standard way to derive/verify from contractData" [P, source comment, 2026-11-03].

## What it does

1. **Invariant packs**: 61 properties across four packs (SEP-41 core, SEP-57, OZ allowlist, OZ blocklist), each with its source (SEP section and version, or OZ file and version), exported as portable JSON with a content hash.
2. **A harness** that runs the packs as property tests (random action sequences plus a reference model) against any Soroban token in `soroban-sdk` testutils, and names the invariant and step on failure.
3. **A census** that applies the event rules to mainnet tokens read-only: do events replay to stored balances, which event shapes and interfaces are in use.

## Who it is for

Token issuers and RWA platforms before an audit; auditors who want a regression suite they can rerun; indexers and wallets deciding which tokens need special handling; library maintainers (OpenZeppelin) as a conformance suite.

## Measured today (2026-11-08 unless stated)

| Figure | Value | Source |
|---|---|---|
| Invariants the harness checks | 61 of 61 | `token-invariants export` [P] |
| Planted bugs reported under the expected invariant | 56 of 56 (27 in the project's own SEP-41 token, 29 in OZ wrappers); they target 55 of the 61 invariants. The other six have no planted bug, with the reason for each in the catalogue | `fixtures/runs/mutants.json` [P] |
| Tests passing | 69 of 69, 7 test binaries | `fixtures/runs/tests.json` [P] |
| Token implementations exercised | 6: own SEP-41 token, Stellar Asset Contract, OZ 0.7.1 fungible, allowlist, blocklist, RWA (SEP-57) | same [P] |
| OZ 0.7.1 RWA differences from SEP-57 text reproduced | 2 (forced transfer to an unverified recipient; muxed id dropped); both handled in OZ 0.8.0 per source reading, not yet run [I] | tests `oz_0_7_1_*` [P] |
| Mainnet census (2026-11-04) | 45 tokens; replay consistent in sample 14, drift 0, 30 without events in the window; 33 of 42 Wasm tokens declare `transfer(to: Address)`; 5 emit the legacy mint shape | `census/census.json`, ledgers 65,173,046 to 65,293,974 [P] |

Not measured: any testnet or mainnet deployment (none exists), full-history replay, OZ 0.8.0.

## Why Stellar

SEP-41 and SEP-57 are the standards Stellar's RWA and payments ecosystem is converging on; CAP-67 unified event shapes make event-level rules checkable; testutils runs a real Soroban host locally, so property tests exercise the same host code as the network [I].

## Prior art (no novelty claim)

Generic fuzzing and mutation tooling exists (cargo-fuzz, cargo-mutants, Breakwater, Soroban-Fuzzer); SDF's Go verifier reconciles classic balances; Hubble's seed is the hand-curated version of the census output. In the sources searched (`PRIOR-ART.md`, 2026-10-31 and 2026-11-03) we did not find a maintained, standard-derived pack for these four standards with a portable export. That is a statement about the searched sources, not a claim to be first.

## Roadmap

1. Move to OZ 0.8.0 / `soroban-sdk` 28 and test SEP-57 batch functions (INV-032).
2. Run packs against deployed testnet tokens with throwaway keys (INV-022, needs review) and mainnet forks read-only (INV-023).
3. Counterexample-to-scenario export and golden pack versions (INV-014, INV-025); map to the kit's `ScenarioPack` (INV-015).
4. Weekly census refresh and storage-change sampling (TIN-004, TIN-006).

## Risks and gates

Property tests sample behaviour; passing is not proof and **not an audit or certification**. Test tokens are DEMO-ONLY and never deployed (G-VALUE). The census is read-only and sampled. No outreach to OpenZeppelin or SDF has been made (G-OUTREACH); findings are drafts for the user.

## What launch needs

Static hosting for the demo app (no server, no keys); crates.io publication of the catalogue, harness and CLI under public names; a licence check (`cargo deny`, INV-030); golden pack versions; an external review of the pack wording against SEP-57 by its authors before anyone relies on it. Details in `DEPLOY.md`.
