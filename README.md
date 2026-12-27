# Counterfoil

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/logo-dark.png">
  <img src="docs/media/logo-light.png" alt="Counterfoil logo: a round piece missing from one block, and the same piece beside it" width="360">
</picture>

**Get your stablecoin or tokenized asset ready for Stellar: check it, get the result signed, and move it in seconds.**

[![check](https://github.com/queency-mimi/issuer-readiness-kit/actions/workflows/check.yml/badge.svg)](https://github.com/queency-mimi/issuer-readiness-kit/actions/workflows/check.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
![Node >= 22.18](https://img.shields.io/badge/node-%3E%3D22.18-339933.svg)
![Rust 1.97.1](https://img.shields.io/badge/rust-1.97.1-orange.svg)
![Status: 0.2.0, unaudited](https://img.shields.io/badge/status-0.2.0%2C%20unaudited-lightgrey.svg)

DTCC and the Stellar Development Foundation [expect DTC-tokenized assets on Stellar in the first half of 2027](https://www.dtcc.com/press-releases/2026/tokenization-service-to-connect-with-stellar-public-blockchain-as-dtc-advances-multi-chain-strategy), and the US stablecoin law [takes effect on 18 January 2027](https://www.occ.gov/news-issuances/bulletins/2026/bulletin-2026-50.html). An issuer who wants to be there needs a token that works on Stellar, proof that others can trust, and a way to bring it over. Counterfoil does one job for each:

1. **[Check](#the-checks).** Five questions about a token. Every line says pass, fail or not checked.
2. **[Sign](#signed-certificates).** A reviewer signs that exact report on Stellar. A market can refuse a token without one.
3. **[Move](#the-bridge).** Burn on one chain, mint on the other, between Stellar and Monad.

**[Open the page](https://queency-mimi.github.io/issuer-readiness-kit/)** · [Check your token](https://queency-mimi.github.io/issuer-readiness-kit/#/check) · [Sample report](https://queency-mimi.github.io/issuer-readiness-kit/#/demo/overview)

![The home page. The signed stub and the report shown beside it no longer match, because one failure was hidden](docs/media/home.png)

A counterfoil is the stub you keep when a cheque or a ticket is torn off: if the two halves match, it is real. The lines above are drawn from each half's fingerprint, so they meet only when the report is the one that was signed.

This project is not affiliated with DTCC or the Stellar Development Foundation. It began as the Issuer Readiness Kit, and the repository and its commands keep that name.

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

**[Check your token](https://queency-mimi.github.io/issuer-readiness-kit/#/check)**: paste `CODE:ISSUER` to see whether the issuer's website points back at it, what the issuer can do to holders, how many keys that takes, which wallets can receive it, how it behaves and who holds it now; then save the report. No account or wallet.

**[Open the sample report](https://queency-mimi.github.io/issuer-readiness-kit/#/demo/overview)** · [Watch the one-minute walkthrough](docs/media/demo.mp4) (recorded under the earlier name) · [Demo script](DEMO.md) · [What works and what does not](docs/releases/0.2.0.md)

**Contents:** [The checks](#the-checks) · [Signed certificates](#signed-certificates) · [The bridge](#the-bridge) · [Who it is for](#who-it-is-for) · [How it works](#how-it-works) · [Try it](#try-it) · [Status](#status) · [Working on the kit](#working-on-the-kit) · [Evidence pack](#one-command-one-evidence-pack) · [Console](#console) · [Recorded tokens](#recorded-tokens) · [Layout](#repository-layout) · [Documentation](#documentation) · [Contributing](#contributing) · [Security](#security) · [License](#license)

## Signed certificates

**A market can now refuse a token whose readiness report nobody has signed.** The kit checks a token and writes a sealed report. A reviewer signs that exact report on Stellar, until a date. A market contract then turns away any token with no signed report, an expired or revoked one, or more failures than it accepts. Hide one failure in the report and it no longer matches what was signed.

**Entry for Stellar Hacks: Full Orbit.** Stellar testnet only, not audited.

```sh
pnpm demo:certificate   # checks the certificate, then tries to get round it; no keys needed
```

Certificate contract: [`CBUXUBKA6AKLUX6CRGVVV72U4OM6FXZLV2JKWB5KJNJ7HMQANR22ITXI`](https://stellar.expert/explorer/testnet/contract/CBUXUBKA6AKLUX6CRGVVV72U4OM6FXZLV2JKWB5KJNJ7HMQANR22ITXI) (source: [`contracts/readiness-certificate`](contracts/readiness-certificate/src/lib.rs)). The recorded run, with the kit's own demo token and its 6 real failures:

| Step | Result | Transaction |
|---|---|---|
| The token asks for a listing with no certificate | Refused: no certificate from this reviewer | [`0d5b16b1`](https://stellar.expert/explorer/testnet/tx/0d5b16b1ac69868cc4a25b9504df9726616c3e0752193c3be9d5a3c44d5fc520) |
| The token asks again with a certificate that has run out | Refused: the certificate expired | [`27e6a131`](https://stellar.expert/explorer/testnet/tx/27e6a1311b3a7675bcd8aa723b8de566f25b2513a1b76234bea2040a2b99a4d9) |
| The reviewer signs the exact report | Signed for 90 days, with its 6 failures on record | [`a3f899da`](https://stellar.expert/explorer/testnet/tx/a3f899daf3bacf6f281ef85f5f70f87f9b40457255ac1a267bfeb3b439bb9707) |
| A market that accepts no failures | Refused: the report has more failures than this market accepts | [`65f22e39`](https://stellar.expert/explorer/testnet/tx/65f22e39bc5e1709a17a4ab2113a6d0e1fbd2a9edc54adb995d2b4b57fa6acb3) |
| A test market that accepts the known failures | Listed | [`143ef8f8`](https://stellar.expert/explorer/testnet/tx/143ef8f8cd77c4a17a3734dbba6392571f7ff533ac73fc0390ca93d91d3a9d8a) |
| The reviewer takes the certificate back | Revoked | [`7347c3e9`](https://stellar.expert/explorer/testnet/tx/7347c3e96c380675fab3322e9df938e4f2d07054b72a82cbf5f9c5c5b5d8aab6) |
| The same test market, after that | Refused: the reviewer revoked the certificate | [`ac65702d`](https://stellar.expert/explorer/testnet/tx/ac65702d0eaff0482307cb097bff9d16751d640b92c2f9d0242ecbbbd834aaf9) |
| The reviewer signs again | Signed for 90 days | [`c34f331e`](https://stellar.expert/explorer/testnet/tx/c34f331e4f4cd4a8dce1337cada93f6f473ef90461eeebf0ee74db2a07bf47dc) |

**What is not real yet:** the reviewer is this project, with a throwaway key. No outside reviewer has signed a certificate, and the two markets are demos. A certificate shows who signed which report. It is not an audit, and it does not show that the report is right.

**New since the event opened on 14 December 2026:** the certificate contract, the demo markets, the demo and its [page](https://queency-mimi.github.io/issuer-readiness-kit/#/demo/certificate). The checks and reports are earlier work.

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

**When it was built:** the checks are earlier work, from 22 November to 7 December 2026. The bridge (`contracts/rail`, `contracts/rail-evm`, `packages/rail`, `fixtures/rail` and its web page) was started and built on 26 December 2026.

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
| [readiness-certificate](contracts/readiness-certificate/src/lib.rs) | Soroban, TypeScript | `contracts/readiness-certificate`, `packages/irk/src/certificate` | On testnet: the certificate contract and a demo market, 9 tests |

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
