# token-invariants: ARCHITECTURE

Read `SPEC.md` first. Normative behaviour lives there; this file explains module boundaries and decisions.

## Workspace layout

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

## Dependency graph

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

## Data flow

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

## Decisions

**D1. Reference model plus real execution.** Properties are checked by comparing a token's behaviour with a small model, not by re-deriving expectations from the token under test. A bug that is consistent with itself (e.g. burns one unit on every transfer and reports it everywhere) is still caught because the model is independent.

**D2. Events are decoded from XDR and compared structurally**, in both the single-value/vec and map formats (SEP-41 v0.5.0). The replay check (IV-EVT-07) folds what the token actually emitted, not what the model expected, so it can detect events that disagree with state (the "drift" idea from the programme's P015 screen).

**D3. The catalogue is data, mirrored in SPEC.** `catalogue.rs` is the source; `SPEC.md` carries the human table; a unit test fails if the id sets differ. Export is generated from the same data, so the three cannot disagree on ids.

**D4. `status` is honest.** `implemented` means a harness check exists and a test exercises it (and, from INV-006, a mutant is caught by it). Everything else is `planned`.

**D5. We do not define a runner.** The export carries scenarios and properties; execution semantics beyond the in-repo interpreter belong to dtc-kit/conformance (`docs/ARCHITECTURE.md`). The in-repo interpreter exists to test the export, and says so.

**D6. Own minimal subject first, OZ second.** Rationale in SPEC section 2 (version coupling, no deployable OZ token, mutants need owned source, speed).

**D7. Strings for amounts everywhere in JSON.** i128 does not fit a JSON number.

**D8. Hash definition kept simple.** `contentHash` = SHA-256 of compact JSON with sorted keys; valid because keys are ASCII and the format has no floats; a cross-language check is INV-026.

**D9. Auth is mocked (`mock_all_auths`) in the model-checking loop**, with explicit auth assertions as a separate invariant (IV-S41-17, INV-008) so that auth checking does not mask logic bugs and vice versa.

**D10. No network in tests, no keys, no deployment.** Everything runs in `soroban-sdk` testutils. The one exception is `crates/token-invariants-live` (`run`, INV-022): it talks to testnet RPC and is not part of any test; its recorded report is checked offline. Fork runs are INV-023.

## Interfaces other projects may rely on

* `schemas/invariant-pack.schema.json` and the export documents (format `sik.invariant-pack` 0.1.0). Consumers pin `formatVersion`.
* The CLI (`list`, `export`, `validate`, `schema`).
* Nothing else; no Rust API is promised across projects.

## Census (A3, added 2026-11-03)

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
