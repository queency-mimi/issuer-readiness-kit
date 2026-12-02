# token-invariants: SOURCES

Tags: [P] primary read by an agent on the date, [S] secondary, [V] vendor, [I] inference, [E] estimate, [U] unverified. Agents never logged in, signed up, posted or contacted anyone. Dates 2026-10-31.

## Discovery notes (inputs; research output, not truth)

| Note | Used for |
|---|---|
| `../zero-to-one-discovery/notes/screen_I1_devtools.md` (P029) | tool landscape, the "standard-conformance invariant packs are the open slice" verdict, suggested first deliverable (~20 invariants: conservation, allowance semantics, freeze, forced-transfer) |
| `../zero-to-one-discovery/notes/dtc_participant_package_and_requirements.md` | token forms (SAC / SEP-57 / SEP-41), `forced_transfer`/`recover_balance`/freeze mapping to DTC controls (inferred), SEP status checks; DTCC row status is `unknown`/`inferred` for Stellar (G-DTCC) |
| `../zero-to-one-discovery/notes/canton_vs_stellar_gap_map.md` | context: conformance suite idea for the readiness kit |
| `../zero-to-one-discovery/notes/screen_H_P014_P015_P016.md` | event-replay / balance drift idea, SEP-41 has no total supply, non-conforming tokens (stellar-etl#467) |
| `docs/ARCHITECTURE.md`, `docs/ROADMAP.md` (programme) | `ScenarioPack` ownership by dtc-kit/conformance; Phase 0/2 placement |

## Primary sources verified by the scaffold agent

### S-SEP41: SEP-41 [P]
`ecosystem/sep-0041.md` in `stellar/stellar-protocol`: Draft, version 0.5.2, updated 2026-08-24; latest commit touching the file `4db3e802b2929c865a27bd43f2544c979150137d` (2026-09-15, "SEP-41: permit additional event topics (#1994)"); repo master `62a67297ea14562ada30702d7e0f9d1cfbbfd2fa`. Interface and events as quoted in SPEC 5.1. Changelog: 0.4.1 clawback clarification, 0.5.0 data formats, 0.5.1 approve/transfer_from clarifications, 0.5.2 additional topics.

### S-SEP57: SEP-57 [P]
`ecosystem/sep-0057.md`: Draft, version 0.4.0, updated 2026-09-08; latest commit `2b45c64ef4efee873a405fb261113b13bc381758` (2026-09-09, "SEP-57: Add muxed address event (#2013)"). Interface `RWAToken: TokenInterface`, events, hook semantics (changelog 0.3.0), `MuxedTransfer` (0.4.0).

### S-OZ: OpenZeppelin/stellar-contracts [P]
Licence MIT (GitHub API and workspace `Cargo.toml`). Releases: v0.8.0 and v0.7.3 both published 2026-10-20; v0.8.0-rc.3 2026-06-16; v0.7.2 2026-06-09. Tag commits: v0.8.0 `ddc327eb92d63709436da3a8455f641c2d5476c5`, v0.7.3 `252b35fe1a39fc524499e97d43cfe4598247a4cd`, v0.7.0 `9e8df92a065bff9ffa595b3697f4bd3c243a6d02`. `soroban-sdk` per tag: v0.5.1 23.0.2; v0.6.0 23.4.0; v0.7.0 25.3.0; v0.7.3 26.1.0; v0.8.0 28.0.0. Packages: `access accounts confidential contract-utils fee-abstraction governance macros tokens zk-email`; `tokens/src`: `fungible non_fungible rwa vault`; fungible extensions: `allowlist blocklist burnable capped combinations total_supply votes`. crates.io `stellar-tokens` 0.8.0 (2026-10-20). Files read at v0.8.0: `fungible/mod.rs` (trait, errors 100-114, events: `Transfer` single-value, `MuxedTransfer`, `Approve`/`Mint` default map format), `extensions/allowlist/{mod,storage}.rs`, `extensions/blocklist/{mod,storage}.rs`, `extensions/burnable/mod.rs` (`Burn` default format), `extensions/total_supply/mod.rs` (`total_supply`), `rwa/mod.rs` (`RWAToken`, batch functions, unfreeze-before-forced-move docs, recover_balance event list).

### S-SDK: soroban-sdk and Stellar CLI [P]
`stellar --version` -> `stellar 25.2.0 (28484880988199233a7e8e87c97cb12dac323cb3)`, `stellar-xdr 25.0.0`. `stellar contract init p` in a scratch directory (no deployment) wrote `soroban-sdk = "25"`. crates.io soroban-sdk: 25.3.2 (2026-07-21, rust-version 1.91) newest 25.x; 26.1.1, 27.0.6, 28.0.0, 29.0.1 stable and 30.0.0-rc.1 exist (list fetched 2026-10-31). Local source of 25.3.2 read for: `token::TokenInterface` (`#[contracttrait]`, `TokenClient`), `#[contractevent]` data formats (default map; `vec`; `single-value`), `testutils::Events::all` ("If the last contract invocation failed, no events are returned"), `MuxedAddress` API.

### S-CRATES: crates.io API [P]
`stellar-tokens`, `stellar-contract-utils`, `stellar-access`, `stellar-macros` 0.8.0 published 2026-10-20 17:02 UTC. (The dependencies endpoint did not return usable data for 0.7.x/0.8.0 in this session; SDK lines per tag were read from `Cargo.toml` instead.)

## Not verified

* Whether OZ 0.7.0/0.7.3 build with `soroban-sdk` 25.3.2 on Rust 1.97.1 (INV-003).
* Licence of `stellar-protocol` text (no root LICENSE; GitHub reports none) [U].
* Behaviour of SAC and OZ for zero-amount/self-transfer (INV-009).
* Whether `soroban-sdk` 25.3.2's `Env` allows ledger sequence changes the way INV-010 assumes (API names unchecked).
* Any claim about deployed mainnet tokens; no mainnet contract was called.

## Added 2026-11-03 (census A3 and invariant tickets)

| Id | Source | Tag | Used for |
|---|---|---|---|
| S-A3 | `../zero-to-one-discovery/reports/SDF open issues build gaps.md` section 5a A3 | [S] research output | scope of the census |
| S-WB610 | github.com/stellar/wallet-backend/issues/610 and PR #764 (body read 2026-11-03) | [P] | CPAL (`CAS3FL6TLZKDGGSISDBWGGPXT3NRR4DYTZD7YOD3HMYO6LTJUVGRVEAM`) "mints shares without emitting an event"; PR hides it via YAML list |
| S-ETL467 | github.com/stellar/stellar-etl/issues/467 (open, updated 2026-09-18) | [P] | non-conforming token classes; "exclusion lists in monitoring" |
| S-HUBBLE-SEED | github.com/stellar/stellar-dbt-public `seeds/contract_token_balance_sources.csv`, `.yml`, `models/docs/seeds/contract_token_balance_sources.md` (read 2026-11-03; 25 rows; added #318 2026-09-08) | [P] | prior art; seed controls in the population; parser-column format of suggestions |
| S-VERIFY | github.com/stellar/go-stellar-sdk `processors/token_transfer/verify_events.go` (read 2026-11-03; last commit `990270d32e` 2026-10-14) | [P] | prior art; excludes contract holders |
| S-EXPERT | api.stellar.expert `/explorer/public/asset?sort=trustlines&order=desc&limit=200&cursor=…`, `/asset/<C…>`, `/contract/<C…>` (2026-11-03) | [V] vendor API | population, holder counts (`trustlines.total`); CPAL supply reported negative |
| S-DATALAKE | aws-public-blockchain.s3.us-east-2.amazonaws.com/v1.1/stellar/ledgers/pubnet/.config.json (2026-11-03): zstd, 1 ledger per batch, 64,000 batches per partition | [P] | ledger meta; object naming verified on ledger 65,290,000 (HTTP 200, 120,771 bytes) |
| S-RPC | mainnet.sorobanrpc.com, `getLatestLedger` 2026-11-03: sequence 65,290,109, protocol 29 | [P] | RPC reads |
| S-XDR28 | `soroban-env-common-29.0.2/Cargo.toml` pins `stellar-xdr = "=28.0.0"` (local registry, 2026-11-03) | [P] | XDR line for decoding protocol-29 meta |
| S-SEPCOMMITS | `gh api repos/stellar/stellar-protocol/commits?path=…` 2026-11-03: SEP-41 last commit still `4db3e802…` (2026-09-15), SEP-57 still `2b45c64e…` (2026-09-09) | [P] | catalogue still current |
| S-SDK-TESTUTILS | local source soroban-sdk 25.3.2: `Env::auths`, `testutils::Ledger::set_sequence_number`, `testutils::MuxedAddress::{generate,new}` (contract addresses cannot be muxed), `register_stellar_asset_contract_v2` | [P] | INV-008, INV-010, INV-011, INV-013 |
