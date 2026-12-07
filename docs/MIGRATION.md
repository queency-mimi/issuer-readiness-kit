# Migration map

Where each source project lands. Source paths are relative to `stellar-institutional-kit/projects/`. Status: `planned` until the move is done and the tool's checks pass in this repo, then `done (M#)`.

Never copied: `node_modules/`, `target/`, `.cache/` (holders-at-ledger has 1.6 GB of lake + index there), built `dist/`, `.competitors/`, per-tool `docs/screenshots/` (old per-tool UIs; the console gets new captures in M19).

## Layout rule

Code goes in `packages/` (TypeScript) or `crates/` (Rust), prefixed with the tool name. Everything else a tool owns goes under a folder named after the tool, so two tools never share a path:

| What | Where |
|---|---|
| fixtures and recorded runs | `fixtures/<tool>/` |
| published JSON Schemas | `schemas/<tool>/` |
| tool-level scripts | `scripts/<tool>/` |
| SPEC, ARCHITECTURE, TASKS and the other project docs | `docs/<tool>/`; merged into one `docs/<tool>/README.md` per tool on 2026-12-07 |

Each move keeps the tool's recorded evidence byte-identical. Provenance files keep the script path that was true at capture time.

## TypeScript (`packages/`)

| Source | Target | Package | Status |
|---|---|---|---|
| `dtc-kit/packages/profile-spec` | `packages/dtc-kit-profile-spec` | `@sik/dtc-kit-profile-spec` | done (M2) |
| `dtc-kit/packages/core` | `packages/dtc-kit-core` | `@sik/dtc-kit-core` | done (M2) |
| `dtc-kit/packages/sandbox` | `packages/dtc-kit-sandbox` | `@sik/dtc-kit-sandbox` | done (M2) |
| `dtc-kit/packages/adapter-stellar-sac` | `packages/dtc-kit-adapter-stellar-sac` | `@sik/dtc-kit-adapter-stellar-sac` | done (M2) |
| `dtc-kit/packages/adapter-stellar-sep57` | `packages/dtc-kit-adapter-stellar-sep57` | `@sik/dtc-kit-adapter-stellar-sep57` | done (M2) |
| `dtc-kit/packages/conformance` | `packages/dtc-kit-conformance` | `@sik/dtc-kit-conformance` | done (M2) |
| `dtc-kit/packages/reconciliation` | `packages/dtc-kit-reconciliation` | `@sik/dtc-kit-reconciliation` | done (M2) |
| `dtc-kit/scripts/{capture-fixture,lint}.ts` | `scripts/dtc-kit/` | n/a | done (M2) |
| `dtc-kit/scripts/demo-data.ts` | moves with the web console | n/a | planned (M19) |
| `dtc-kit/fixtures` | `fixtures/dtc-kit/` | n/a | done (M2) |
| `dtc-kit/*.md`, `dtc-kit/readiness-pack` | `docs/dtc-kit/`, `docs/dtc-kit/readiness-pack/` | n/a | done (M2, M7) |
| `preflight-harness/{src,test,scripts}` | `packages/preflight-harness` (`test/golden/` stays with the tests) | `@sik/preflight-harness` | done (M3) |
| `preflight-harness/schemas` | `schemas/preflight-harness/` | n/a | done (M3) |
| `preflight-harness/fixtures` | `fixtures/preflight-harness/` | n/a | done (M3) |
| `preflight-harness/*.md`, `docs/FINDINGS-2026-11-08.md` | `docs/preflight-harness/` | n/a | done (M3, M7) |
| `preflight-harness/web`, `scripts/demo-data.ts` output | `scripts/demo-data.ts` moved with the package; it still writes to `packages/preflight-harness/web/`, re-pointed when the console lands | n/a | planned (M19) |
| `maker-checker/{src,test,scripts,openapi}` | `packages/maker-checker` (OpenAPI stays beside the server it describes) | `@sik/maker-checker` | done (M3) |
| `maker-checker/schemas` | `schemas/maker-checker/` | n/a | done (M3) |
| `maker-checker/fixtures` (incl. `wasm/rwa-demo.wasm`) | `fixtures/maker-checker/` | n/a | done (M3) |
| `maker-checker/*.md` | `docs/maker-checker/` | n/a | done (M3, M7) |
| `maker-checker/web`, `scripts/build-demo-data.ts` output | `scripts/build-demo-data.ts` moved with the package; it still writes to `packages/maker-checker/web/`, re-pointed when the console lands | n/a | planned (M19) |

## Rust (`crates/`, one workspace)

| Source | Target | Status |
|---|---|---|
| `holders-at-ledger/schemas/holders-snapshot.schema.json` | `schemas/holders-at-ledger/` | copied early (M2, dtc-kit reconciliation reads it) |
| `holders-at-ledger/fixtures/golden/robovac-65290900.*` | `fixtures/holders-at-ledger/golden/` | copied early (M2, dtc-kit reconciliation test) |
| `holders-at-ledger/crates/{core,time,sources,assets,reconcile,state,cli}` | `crates/holders-at-ledger-{...}` (package names `sik-holders-at-ledger-*` and lib names `hal_*` unchanged); `cli/src/main.rs` `include_str!` and `sources/src/csv_baseline.rs` fixture path move to `schemas/holders-at-ledger/` and `fixtures/holders-at-ledger/` | done (M4) |
| `holders-at-ledger/{fixtures,examples,scripts}` (rest) | `fixtures/holders-at-ledger/` (`examples/` as `fixtures/holders-at-ledger/examples/`), `scripts/holders-at-ledger/` | done (M4) |
| `holders-at-ledger/Cargo.lock` | root `Cargo.lock`, so every dependency keeps the version it was tested with | done (M4) |
| `token-invariants/crates/{spec,harness,subject-min,subject-oz,cli,census}` | `crates/token-invariants-{...}`, package names unchanged; source `Cargo.lock` merged into the root one (newest of each compatible version: `cc` 1.11.0, `jiff` and `jiff-static` 0.2.39, `jiff-core` 0.1.2) | done (M5) |
| `token-invariants/{schemas,fixtures,census,scripts}` | `schemas/token-invariants/`, `fixtures/token-invariants/` (the generated `census/` report as `report/`), `scripts/token-invariants/` | done (M5) |

## Separate Rust workspaces

| Source | Target | Why separate | Status |
|---|---|---|---|
| `holders-at-ledger/fork-test` | `fork-test/` (own `Cargo.lock` and `rust-toolchain.toml` kept) | soroban-sdk =29.0.1 | done (M4) |
| `maker-checker/contracts/rwa-demo` | `contracts/rwa-demo` (own `Cargo.lock` and `rust-toolchain.toml` kept) | soroban-sdk 25 + OZ =0.7.1 | done (M3) |

## Web and docs

| Source | Target | Status |
|---|---|---|
| five `*/web` apps (same stack: Vite 8, React 19, Tailwind v4, kit tokens) | `web/` one console, one section per tool | planned (M19) |
| `holders-at-ledger/site` (Astro + Starlight) | decide: kit docs site or drop | open (not copied in M4) |
| `holders-at-ledger/web/test/verify.test.ts` (third, browser-side verifier over `fixtures/explorer/`) | moves with the web console; until then the Rust and Python verifiers cover the same fixtures | planned (M19) |
| `holders-at-ledger/drafts/` (unsent upstream comment, G-OUTREACH) | stays in the source project; not part of the kit | not moved |
| each project's SPEC, ARCHITECTURE, RISKS, TESTING, PRIOR-ART, SOURCES | `docs/<tool>/` | dtc-kit (M2), preflight-harness and maker-checker (M3), holders-at-ledger (M4) done: copied with each move, links fixed in M7 |

## Cross-tool links rewritten on the move

| File | Before | After | Status |
|---|---|---|---|
| `packages/dtc-kit-reconciliation/src/holders-source.ts` | `../../../../holders-at-ledger/schemas/holders-snapshot.schema.json` | `schemas/holders-at-ledger/holders-snapshot.schema.json` | done (M2) |
| `packages/dtc-kit-reconciliation/test/holders-source.test.ts` | holders-at-ledger golden fixture by sibling path | `fixtures/holders-at-ledger/golden/` | done (M2) |
| `preflight-harness/scripts/demo-data.ts:37`, `test/smoke.test.ts:144` | `../dtc-kit/packages/conformance/schema/scenario-pack.schema.json`, skipped when the sibling was absent | `packages/dtc-kit-conformance/schema/scenario-pack.schema.json`, always validated (then the shared package, M9) | done (M3) |
| `preflight-harness` and `maker-checker` tests and scripts | `fixtures/`, `schemas/` under the project root | `fixtures/<tool>/`, `schemas/<tool>/` at the repo root | done (M3) |
| `preflight-harness/src/cli.ts` | default `--fixtures fixtures/cases`, relative to the working directory | `fixtures/preflight-harness/cases`, resolved from the module, so `pnpm pfh` works from any directory | done (M3) |
| `maker-checker/scripts/lib/world.ts`, `package.json` `contract:*` | `fixtures/wasm/rwa-demo.wasm`, `contracts/rwa-demo` | `fixtures/maker-checker/wasm/rwa-demo.wasm`, `contracts/rwa-demo` at the repo root | done (M3) |
| `fixtures/maker-checker/capture/capture-auth-entries.ts` (MKR-016 stub) | `../../src/errors.ts`, default out `fixtures/auth-entries` | `../../../packages/maker-checker/src/errors.ts`, `fixtures/maker-checker/auth-entries`; `fixtures/**/*.ts` is now typechecked | done (M3) |
| both tools' `scripts/lint.ts` | walked the project root | walk the package plus `fixtures/<tool>`, `schemas/<tool>`, `docs/<tool>` (and `contracts/rwa-demo` for maker-checker) under their old relative paths, so every rule still applies to the same files | done (M3) |
| `crates/holders-at-ledger-cli/src/main.rs` | `include_str!("../../../schemas/holders-snapshot.schema.json")` | `../../../schemas/holders-at-ledger/holders-snapshot.schema.json` | done (M4) |
| `crates/holders-at-ledger-sources/src/csv_baseline.rs` | `../../fixtures/baseline` | `../../fixtures/holders-at-ledger/baseline` | done (M4) |
| `crates/holders-at-ledger-cli/tests/smoke.rs` | `schemas/holders-snapshot.schema.json`, `examples/holders-snapshot.example.json` | `schemas/holders-at-ledger/...`, `fixtures/holders-at-ledger/examples/...` (one line re-wrapped by `cargo fmt`) | done (M4) |
| `crates/holders-at-ledger-state/tests/{slice,batch}.rs` | `fixtures/lake/slice-001` | `fixtures/holders-at-ledger/lake/slice-001` | done (M4) |
| `fork-test/tests/load_fork.rs` | `../fixtures/fork` | `../fixtures/holders-at-ledger/fork` | done (M4) |
| `scripts/holders-at-ledger/*` | `cd "$(dirname "$0")/.."`, `fixtures/<x>`, `schemas/`, `examples/` | `cd "$(dirname "$0")/../.."`, `fixtures/holders-at-ledger/<x>`, `schemas/holders-at-ledger/`; provenance these scripts write now names `scripts/holders-at-ledger/...` (provenance already committed keeps the old path). `gen-baseline-fixtures.py` still regenerates the committed baseline fixtures byte for byte | done (M4) |
| `crates/token-invariants-spec/src/catalogue.rs` | `../../SPEC.md` | `../../docs/token-invariants/SPEC.md`; since 2026-12-07 the Specification section of `docs/token-invariants/README.md` | done (M5) |
| `crates/token-invariants-cli/src/main.rs` | `include_str!("../../../schemas/invariant-pack.schema.json")` | `../../../schemas/token-invariants/invariant-pack.schema.json` | done (M5) |
| `crates/token-invariants-census` | `fixtures/census/`, `census/census.{json,md}`, `scripts/census.sh` | `fixtures/token-invariants/census/`, `fixtures/token-invariants/report/`, `scripts/token-invariants/census.sh`. `census.json` is byte-identical; `census.md` differs only in the paths its header names | done (M5) |
| `scripts/token-invariants/*` | `cd "$(dirname "$0")/.."`; wasm built with `--release` | `cd "$(dirname "$0")/../.."`; the root release profile is for host binaries, so wasm builds use `--profile release-wasm`; `check.sh` and `record-tests.sh` are scoped to the six crates | done (M5) |
| `scripts/holders-at-ledger/check.sh` | whole workspace | the seven `sik-holders-at-ledger-*` packages plus the Python verifier; `scripts/check.sh` runs the Python verifier too | done (M4) |

## Shared code (after the moves)

| Shared | Replaces | Status |
|---|---|---|
| `packages/canonical`, `crates/canonical` (canonical JSON + SHA-256, vectors in `fixtures/canonical/`) | the writers in `maker-checker/src/canonical.ts`, `holders-at-ledger-core/src/canonical.rs` and `token-invariants-spec/src/pack.rs` | done (M8) |
| `packages/scenario-pack` (schema, types, id namespaces) | dtc-kit's schema and types, and preflight-harness's mirrored copies. Pack format `2`: each pack declares `idPrefix`; preflight-harness ids move from `SC-NNN` to `WR-NNN` (dtc-kit keeps `SC`, which its recorded testnet run names) | done (M9) |
| `dtc-kit-profile-spec/src/reasons.ts` (one `DTC_*` reason list) | `PRECHECK_REASONS` rows in `dtc-kit-core` and `DTC_REASON_ROWS` in preflight-harness. All codes take the `DTC_` prefix; `FRACTIONAL_QUANTITY` became `DTC_AMOUNT_NOT_WHOLE_TOKENS` and `DTC_WALLET_CONTROL_STATE_ACTIVE` became `DTC_DEST_RESTRICTED` | done (M10) |

dtc-kit keeps its own `canonicalJson` for reconciliation checksums: it writes bigints as strings and drops `undefined`, which the shared subset refuses. The Python verifier stays independent on purpose.

## Fixed doc mismatch (M7)

dtc-kit's documents said the recorded-testnet conformance run gives "28 pass, 1 observed, 0 fail, 7 skipped". The CLI (`pnpm dtc:conformance run --target testnet-recorded --adapter stellar-sac`) gives 27 pass, 1 observed, 0 fail, 8 skipped, both in the original dtc-kit folder and here. The documents now say what the CLI prints.
