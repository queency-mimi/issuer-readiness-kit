# Issuer Readiness Kit

**Move your token between Stellar and Monad in seconds, and prove it is ready to issue.**

[![check](https://github.com/queency-mimi/issuer-readiness-kit/actions/workflows/check.yml/badge.svg)](https://github.com/queency-mimi/issuer-readiness-kit/actions/workflows/check.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
![Node >= 22.18](https://img.shields.io/badge/node-%3E%3D22.18-339933.svg)
![Rust 1.97.1](https://img.shields.io/badge/rust-1.97.1-orange.svg)
![Status: 0.2.0, unaudited](https://img.shields.io/badge/status-0.2.0%2C%20unaudited-lightgrey.svg)

Open-source tooling for issuers of tokenized assets on Stellar, in two parts: a **bridge** that burns a token on one chain and mints it on the other, and **checks** that record whether the token is ready to issue.

## The bridge

![A transfer from Stellar to Monad that arrived in 6.4 seconds and was confirmed by Stellar's validators after 13.6](docs/media/bridge.png)

```sh
pnpm install
pnpm demo        # http://127.0.0.1:7100
```

- **Fast.** Of 15 recorded testnet transfers approved by the signers, twelve took 3.5 to 7.1 s. The other three took 10.4 to 13.7 s.
- **Nothing to rob in the middle.** Tokens are burned and minted, never locked in a pool. Two of three signers must each find the burn themselves.
- **Checked by Stellar's own validators.** About 14 seconds after a transfer leaves Stellar, the Monad contract has checked their signatures over the burn itself. With every signer switched off, [the tokens still arrive](docs/rail/PROOF.md). Stellar to Monad only.
- **Stops itself.** We robbed a throwaway copy of the earlier contracts with our own signer keys. The watcher paused both chains 13.8 s later, with nobody touching it.

Contracts: [Stellar testnet](https://stellar.expert/explorer/testnet/contract/CC3RB2KFURZW3JCLQFHX37NJOQJHTRMUE4EIY5HKBULABGY4OK7VBBEO) · [Monad testnet](https://testnet.monadscan.com/address/0xe4e5635713646a41a75bbaae7d82fa6693ab15b8) · [every transfer](fixtures/rail/transfers.testnet.json) · [the theft drill](fixtures/rail/drill.testnet.json)

**What is not real yet:** test tokens on test networks, one person running all three signers on one machine ([you can run one](docs/rail/OPERATOR.md)), and no audit. Sending needs the deployment's keys, which are not in the repository; without them `pnpm demo` shows the recorded transfers and reads both chains live. Design, attacks tried and weak points: [`docs/rail/README.md`](docs/rail/README.md).

**What comes next:** a [ZK prover](docs/rail/PROOF.md#what-comes-next), so the validators' check stays affordable with mainnet's many validators. Not built yet.

**When it was built:** the checks below are earlier work, from 22 November to 7 December 2026. The bridge (`contracts/rail`, `contracts/rail-evm`, `packages/rail`, `fixtures/rail` and its web page) was started and built on 26 December 2026.

## The checks

The checks are for issuers, transfer agents and auditors. The kit walks one token through five questions and records the answer to each as evidence that can be re-checked:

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

**Contents:** [The bridge](#the-bridge) · [The checks](#the-checks) · [Who it is for](#who-it-is-for) · [How it works](#how-it-works) · [Try it](#try-it) · [Status](#status) · [Working on the kit](#working-on-the-kit) · [Evidence pack](#one-command-one-evidence-pack) · [Console](#console) · [Recorded tokens](#recorded-tokens) · [Layout](#repository-layout) · [Documentation](#documentation) · [Contributing](#contributing) · [Security](#security) · [License](#license)

## Who it is for

Issuers preparing a token, transfer agents who must keep records about it, and auditors who want to re-derive a result instead of trusting it. No customer or partner uses the kit yet.

**Looking for:** one issuer or platform, one wallet or custody vendor, and one transfer agent or auditor willing to say what their file would need to contain.

## How it works

```mermaid
flowchart LR
  net[("Public Stellar data<br/>Horizon, Soroban RPC,<br/>issuer's stellar.toml")]
  check["Asset check<br/>web page or irk asset"]
  report["Asset report<br/>identity, issuer powers, wallets,<br/>behaviour, holders now"]
  net --> check --> report

  runs[("Recorded runs<br/>testnet demo token,<br/>read-only mainnet tokens")]
  tools["Five tools<br/>wallets, behaviour, approvals,<br/>record-date holders, DTC-shaped rows"]
  fixtures[("fixtures/<br/>evidence with provenance")]
  readiness["irk readiness"]
  pack["Evidence pack<br/>pass, fail or not checked"]
  runs --> tools --> fixtures --> readiness --> pack

  verify{{"irk verify<br/>re-checks the SHA-256 seal"}}
  report --> verify
  pack --> verify
```

There are two ways in. The **asset check** works on any classic asset: it reads public data live and answers what that data can show. The **evidence pack** answers all five questions, but only for the four built-in tokens, from runs recorded in `fixtures/`. Both are sealed with SHA-256, and `irk verify` confirms that nothing in them was changed.

## Try it

Node.js 22.18 or later and pnpm. No keys, no accounts, no Rust needed for this part.

```sh
pnpm install
pnpm irk readiness   # writes out/readiness/demo/pack.{json,html}; exit 1 means it found failures
pnpm web             # the console
pnpm irk asset USDY:GAJMPX5NBOG6TQFPQGRABJEEB2YE7RFRLUKJDZAZGAD5GFX4J7TADAZ6   # a live, read-only mainnet check
```

The evidence pack covers four built-in tokens: the testnet demo token and read-only observations of BENJI, USDY and CETES. For your own classic asset, use the web page or `pnpm irk asset CODE:ISSUER`; it answers what public data can ([scope](docs/PRODUCT.md)). **The five-question evidence pack does not cover your own token.**

## Status

| Tool | Language | Location | Status |
|---|---|---|---|
| [dtc-kit](docs/dtc-kit/README.md#commands-in-this-repository) | TypeScript | `packages/dtc-kit-*` | In repo: 7 packages, 272 tests passing |
| [preflight-harness](docs/preflight-harness/README.md#commands-in-this-repository) | TypeScript | `packages/preflight-harness` | In repo: 92 tests (1 opt-in skip), read-only |
| [maker-checker](docs/maker-checker/README.md#commands-in-this-repository) | TypeScript, Soroban | `packages/maker-checker`, `contracts/rwa-demo` | In repo: 70 tests; demo contract builds and passes its 4 tests as its own workspace |
| [holders-at-ledger](docs/holders-at-ledger/README.md#commands-in-this-repository) | Rust | `crates/holders-at-ledger-*`, `fork-test/` | In repo: 7 crates, 71 tests offline; testnet record-date snapshot of the demo token; fork-test loads a real pubnet fork as its own workspace; independent Python verifier passes |
| [token-invariants](docs/token-invariants/README.md#commands-in-this-repository) | Rust | `crates/token-invariants-*` | In repo: 6 crates, 69 tests, 56 planted bugs all caught; mainnet census re-derives offline |

Each tool name links to its document: commands, specification, tests and limits. What is done, what has gaps and what comes next is in [`MILESTONES.md`](MILESTONES.md).

## Working on the kit

### Requirements

- Node.js 22.18 or later (24 recommended; see `.nvmrc`). TypeScript runs directly through Node's type stripping, so there is no build step.
- pnpm 10.22.0
- Rust 1.97.1 with the `wasm32v1-none` target, pinned in `rust-toolchain.toml`
- Python 3 with `jsonschema` (the independent holders-at-ledger verifier)

### Install and verify

The rules a pull request has to meet are in [`CONTRIBUTING.md`](CONTRIBUTING.md).

```sh
pnpm install
pnpm check              # lint, typecheck and tests for all TypeScript packages
bash scripts/check.sh   # every check in the repository, TypeScript and Rust
SKIP_MUTANTS=1 bash scripts/check.sh   # same, without the slow planted-bug matrix
```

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

## Recorded tokens

- **Testnet demo token**: a SEP-57 token with holders, a frozen address and an unverified account, deployed so all five checks can run against one token. How to redeploy it, the controls run and the record date: [`fixtures/testnet/`](fixtures/testnet/README.md).
- **BENJI, USDY and CETES on mainnet**: read-only, with no key and nothing sent. The receive libraries agree with a simulated transfer, and the behaviour checks that need no transaction pass; there is no record-date holder list, because these assets are older than the indexed window. Observations of public data, not assessments of any issuer, and no affiliation. Details and how to rerun: [`fixtures/mainnet/`](fixtures/mainnet/README.md).

## Repository layout

```
packages/    TypeScript packages (one pnpm workspace); canonical/ is the shared hash format
crates/      Rust crates (one Cargo workspace)
contracts/   Soroban contracts (separate Cargo workspaces; soroban-sdk pins differ) and the EVM side of the bridge
fork-test/   fork tests (separate Cargo workspace; soroban-sdk 29)
web/         web page for the bridge and the five checks
fixtures/    recorded testnet and mainnet evidence, each file with provenance
schemas/     published JSON Schemas
scripts/     repository-wide and per-tool scripts
docs/        architecture decisions, one document per tool, migration map
```

Code lives in `packages/` and `crates/`, prefixed with the tool name. Everything else a tool owns sits under a folder named after it (`fixtures/<tool>/`, `schemas/<tool>/`, `scripts/<tool>/`, `docs/<tool>/`), so no two tools share a path.

## Documentation

- [`docs/rail/README.md`](docs/rail/README.md): the bridge, its design, attacks tried and weak points
- [`DEMO.md`](DEMO.md): demo script for the checks
- [`docs/releases/`](docs/releases/): release notes
- [`MILESTONES.md`](MILESTONES.md): roadmap to the MVP and beyond
- [`docs/README.md`](docs/README.md): documentation index
- [`docs/GATES.md`](docs/GATES.md): what the kit never claims or does, including testnet-only writes
- [`docs/adr/ADR-0001-monorepo.md`](docs/adr/ADR-0001-monorepo.md): why the five tools share one repository
- [`docs/MIGRATION.md`](docs/MIGRATION.md): where each source file lands, and its move status
- [`docs/dtc-kit/`](docs/dtc-kit/), [`docs/preflight-harness/`](docs/preflight-harness/), [`docs/maker-checker/`](docs/maker-checker/), [`docs/holders-at-ledger/`](docs/holders-at-ledger/), [`docs/token-invariants/`](docs/token-invariants/): each tool's specification, architecture, risks and testing

## Contributing

Issues and pull requests are welcome; start with [`CONTRIBUTING.md`](CONTRIBUTING.md). If you tried the asset check and something was missing, [say what you needed](https://github.com/queency-mimi/issuer-readiness-kit/issues/new?template=feedback.yml). Maintained by [@queency-mimi](https://github.com/queency-mimi).

## Security

Report security problems privately through the repository's Security tab, not in a public issue. See [`SECURITY.md`](SECURITY.md).

## License

Licensed under the [Apache License 2.0](LICENSE). See [`NOTICE`](NOTICE) for attributions.
