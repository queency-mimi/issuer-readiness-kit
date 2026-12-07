# Issuer Readiness Kit

**Verifiable evidence that a tokenized asset on Stellar is ready to issue.**

[![check](https://github.com/queency-mimi/issuer-readiness-kit/actions/workflows/check.yml/badge.svg)](https://github.com/queency-mimi/issuer-readiness-kit/actions/workflows/check.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
![Node >= 22.18](https://img.shields.io/badge/node-%3E%3D22.18-339933.svg)
![Rust 1.97.1](https://img.shields.io/badge/rust-1.97.1-orange.svg)
![Status: 0.2.0, unaudited](https://img.shields.io/badge/status-0.2.0%2C%20unaudited-lightgrey.svg)

The Issuer Readiness Kit is open-source tooling for issuers, transfer agents and auditors of tokenized assets on Stellar. It walks one token through five questions and records the answer to each as evidence that can be re-checked:

| # | Question | Tool |
|---|---|---|
| 1 | Can the wallets that will hold the token receive it? | preflight-harness |
| 2 | Does the token behave as SEP-41 / SEP-57 require? | token-invariants |
| 3 | Did every freeze or forced transfer go through maker-checker approval, with an audit trail? | maker-checker |
| 4 | Who held the token at the record date, reconciled to supply? | holders-at-ledger |
| 5 | How ready is the setup against DTC-shaped requirements, row by row? | dtc-kit |

> [!IMPORTANT]
> **0.2.0, unaudited.** Anything that writes to a network runs on testnet only. Requirement profiles are **DTC-shaped, not DTC-certified**: the kit makes no claim of DTC certification or compatibility.

![The console showing the demo token: 6 lines failed, 50 passed, 52 not checked](docs/media/console.png)

**[Check an asset](https://queency-mimi.github.io/issuer-readiness-kit/)**: paste `CODE:ISSUER` to see whether the issuer's website points back at it, what the issuer can do to holders, how many keys that takes, which wallets can receive it, how it behaves and who holds it now; then save the report. No account or wallet.

**[Open the sample report](https://queency-mimi.github.io/issuer-readiness-kit/#/demo/overview)** · [Watch the one-minute walkthrough](docs/media/demo.mp4) · [Demo script](DEMO.md) · [What works and what does not](docs/releases/0.2.0.md)

## Who it is for

Issuers preparing a token, transfer agents who must keep records about it, and auditors who want to re-derive a result instead of trusting it. No customer or partner uses the kit yet.

**Looking for:** one issuer or platform, one wallet or custody vendor, and one transfer agent or auditor willing to say what their file would need to contain.

## Try it

Node.js 22.18 or later and pnpm. No keys, no accounts, no Rust needed for this part.

```sh
pnpm install
pnpm irk readiness   # writes out/readiness/demo/pack.{json,html}; exit 1 means it found failures
pnpm web             # the console
pnpm irk asset USDC:GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5 --network testnet
```

The evidence pack covers four built-in tokens: the testnet demo token and read-only observations of BENJI, USDY and CETES. For your own classic asset, use the web page or `pnpm irk asset CODE:ISSUER`; it answers what public data can ([scope](docs/PRODUCT.md)). **The five-question evidence pack does not cover your own token.**

## Status

| Tool | Language | Location | Status |
|---|---|---|---|
| dtc-kit | TypeScript | `packages/dtc-kit-*` | In repo: 7 packages, 260 tests passing |
| preflight-harness | TypeScript | `packages/preflight-harness` | In repo: 87 tests (1 opt-in skip), read-only |
| maker-checker | TypeScript, Soroban | `packages/maker-checker`, `contracts/rwa-demo` | In repo: 70 tests; demo contract builds and passes its 4 tests as its own workspace |
| holders-at-ledger | Rust | `crates/holders-at-ledger-*`, `fork-test/` | In repo: 7 crates, 69 tests offline; testnet record-date snapshot of the demo token; fork-test loads a real pubnet fork as its own workspace; independent Python verifier passes |
| token-invariants | Rust | `crates/token-invariants-*` | In repo: 6 crates, 69 tests, 56 planted bugs all caught; mainnet census re-derives offline |

What is done, what has gaps and what comes next is in [`MILESTONES.md`](MILESTONES.md).

## Working on the kit

### Requirements

- Node.js 22.18 or later (24 recommended; see `.nvmrc`). TypeScript runs directly through Node's type stripping, so there is no build step.
- pnpm 10.22.0
- Rust 1.97.1 with the `wasm32v1-none` target, pinned in `rust-toolchain.toml`
- Python 3 with `jsonschema` (the independent holders-at-ledger verifier)

### Install and verify

```sh
pnpm install
pnpm check              # lint, typecheck and tests for all TypeScript packages
bash scripts/check.sh   # every check in the repository, TypeScript and Rust
SKIP_MUTANTS=1 bash scripts/check.sh   # same, without the slow planted-bug matrix
```

## Usage

### DTC readiness (dtc-kit)

```sh
pnpm dtc:profiles check       # requirement profiles and the trust level of each row
pnpm dtc:conformance run      # 36 scenarios against the mock DTC sandbox
pnpm dtc:sandbox              # mock DTC registry API on 127.0.0.1:8080
pnpm dtc:export-pack          # regenerate the ScenarioPack JSON
```

Replay the recorded testnet run through the Stellar Asset Contract adapter:

```sh
pnpm dtc:conformance run --target testnet-recorded --adapter stellar-sac
```

Each requirement row carries a trust level: `published` (from a public DTC source), `inferred` (derived from published material) or `unknown`. Every result reports the weakest level behind it, so a pass is never stronger than the requirement it was checked against.

### Wallet receive checks (preflight-harness)

```sh
pnpm pfh adapters             # the receive-check libraries compared side by side
pnpm pfh run --out out/pfh    # replay the 33 recorded testnet cases through each library
pnpm pfh dtc run              # DTC registered-wallet scenarios on the same cases
```

Read-only: nothing is signed or submitted. Stellar-Preflight is compared only after you clone it yourself with `packages/preflight-harness/scripts/fetch-competitors.sh`.

### Control-action approvals (maker-checker)

```sh
pnpm mkr policy validate fixtures/maker-checker/policies/example-treasury.policy.json
pnpm mkr audit verify fixtures/maker-checker/testnet/e2e-audit.jsonl
pnpm mkr:contract:test        # the demo SEP-57 token (contracts/rwa-demo)
```

Demo only: testnet, unaudited, never holds keys.

### Token behaviour (token-invariants)

```sh
cargo run -p sik-token-invariants-cli -- list --pack sep41-core
pnpm dtc:conformance run --pack fixtures/token-invariants/packs/token-invariants.pack.json
bash scripts/token-invariants/mutants.sh   # 56 planted bugs, each must trip its named invariant
bash scripts/token-invariants/census.sh --offline   # re-derive the mainnet census from fixtures
```

Property tests against `soroban-sdk` testutils, not an audit. Running them against the deployed demo token is below, under the shared demo token.

### Record-date holders (holders-at-ledger)

```sh
cargo run -p sik-holders-at-ledger-cli -- verify fixtures/holders-at-ledger/golden/robovac-65290900.json
python3 -I scripts/holders-at-ledger/verify-snapshot.py fixtures/holders-at-ledger/golden/robovac-65290900.json
bash scripts/holders-at-ledger/check.sh   # this tool's crates and the Python verifier only
```

The CLI and the Python script share no code, so the snapshot hash is checked by two implementations. Read-only mainnet: the lake and state index it builds live in `.cache/`, which is never committed.

## One command, one evidence pack

```sh
pnpm irk readiness                      # the demo token; --token benji|usdy|cetes for the mainnet observations
pnpm irk verify out/readiness/demo/pack.json
```

It answers the five questions for one token and writes `pack.json` and a printable `pack.html`. Every line says pass, fail or not checked, names what the requirement behind it rests on, and points at the evidence file; the pack and its files are SHA-256 sealed, and discrepancies are listed first. It reads recorded ledger state, not the live network, and says so. Examples: [`fixtures/packs/`](fixtures/packs/).

The demo token's pack is not a clean sheet: a frozen and an unverified wallet cannot receive, one SEP-41 invariant fails, only 4 of its 44 administrative operations have an approval record (the rest are setup and test runs with the operator key), and the token does not itself stop a forced transfer to an unverified address.

## Console

```sh
pnpm web          # development server
pnpm web:build    # static build in web/dist
```

The asset check, the five questions, the evidence pack and a live testnet tab in one page. Everything but
the asset check and the live tab is built from the committed packs and works offline. The asset check reads
Horizon, Soroban RPC and the issuer's `stellar.toml` from the browser. The live tab only simulates against testnet: no key, no
wallet, nothing sent. See [web/README.md](web/README.md).

## Shared demo token (testnet)

All five checks are meant to run against one token. It is a SEP-57 token (OpenZeppelin `stellar-tokens` 0.7.1) with 0 decimals and a deliberately minimal identity and compliance registry, recorded in [`fixtures/testnet/demo-token.json`](fixtures/testnet/demo-token.json): holders, one frozen address, one never-verified account.

```sh
pnpm demo-token:deploy --force   # new keys and contracts, e.g. after a testnet reset
```

Keys are generated at run time and kept only in the git-ignored `.cache/`. Demo only: not audited, not for value.

```sh
bash scripts/token-invariants/live-demo.sh   # SEP-41 and SEP-57 invariants against the deployed token
```

```sh
pnpm demo-token:controls   # maker-checker approvals, adapter plans, override behaviour; undoes every change
```

The record date: who held the token at 20:00 New York time on 2026-12-02, 900 + 600 + 250 adding up to the token's own supply of 1750, reconciled against a (synthetic) cash credit with no breaks. Recorded, with the commands to reproduce it, in [`fixtures/testnet/record-date/`](fixtures/testnet/record-date/).

Recorded 2026-12-03 in [`fixtures/testnet/controls/`](fixtures/testnet/controls/): freeze, forced transfer and unfreeze approved by three people and executed, with the audit log; the DTC adapter's own plans submitted; and one thing to know: on this token the forced transfer also works **to an unverified address**, so that rule has to be enforced before the call.

Last recorded invariant run ([report](fixtures/testnet/token-invariants-run.json)): 36 pass, 1 fail, 9 not checked, each with its reason. The failure is real: OpenZeppelin 0.7.1 drops the muxed id from the transfer event (IV-S41-21).

## Real tokens, read-only (mainnet)

```sh
pnpm --filter @sik/irk run mainnet
```

Recorded 2026-12-03 against BENJI, USDY and CETES with no key and nothing sent: the receive libraries agree with what a simulated transfer says, and the invariants that can be observed without writing pass. The record-date run does **not** produce a holder list for them: they are older than the indexed window and no baseline is available, and the result says so. Details and limits in [`fixtures/mainnet/`](fixtures/mainnet/). These are observations of public ledger state, not assessments of any issuer, and imply no affiliation.

## Repository layout

```
packages/    TypeScript packages (one pnpm workspace); canonical/ is the shared hash format
crates/      Rust crates (one Cargo workspace)
contracts/   Soroban contracts (separate Cargo workspace; soroban-sdk pins differ)
fork-test/   fork tests (separate Cargo workspace; soroban-sdk 29)
web/         web console for the five checks
fixtures/    recorded testnet and mainnet evidence, each file with provenance
schemas/     published JSON Schemas
scripts/     repository-wide and per-tool scripts
docs/        architecture decisions, per-tool specifications, migration map
```

Code lives in `packages/` and `crates/`, prefixed with the tool name. Everything else a tool owns sits under a folder named after it (`fixtures/<tool>/`, `schemas/<tool>/`, `scripts/<tool>/`, `docs/<tool>/`), so no two tools share a path.

## Documentation

- [`DEMO.md`](DEMO.md): demo script
- [`docs/releases/`](docs/releases/): release notes
- [`MILESTONES.md`](MILESTONES.md): roadmap to the MVP and beyond
- [`docs/README.md`](docs/README.md): documentation index
- [`docs/GATES.md`](docs/GATES.md): what the kit never claims or does, including testnet-only writes
- [`docs/adr/ADR-0001-monorepo.md`](docs/adr/ADR-0001-monorepo.md): why the five tools share one repository
- [`docs/MIGRATION.md`](docs/MIGRATION.md): where each source file lands, and its move status
- [`docs/dtc-kit/`](docs/dtc-kit/), [`docs/preflight-harness/`](docs/preflight-harness/), [`docs/maker-checker/`](docs/maker-checker/), [`docs/holders-at-ledger/`](docs/holders-at-ledger/), [`docs/token-invariants/`](docs/token-invariants/): each tool's specification, architecture, risks and testing

## License

Licensed under the [Apache License 2.0](LICENSE). See [`NOTICE`](NOTICE) for attributions.
