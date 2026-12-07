# holders-at-ledger: RISKS

Gates are defined in [`docs/GATES.md`](../GATES.md). Tags per `docs/CONVENTIONS.md`.

## Gates touched

| Gate | How it applies |
|---|---|
| G-NOVELTY | No "first/novel" claims: PRIOR-ART.md records a dated search (2026-10-31) and the programme's own pitfall list says earlier verdicts were wrong repeatedly. The README says "open, ledger-exact, hash-verifiable", not "first". |
| G-LICENCE | No third-party code copied. Candidate reuse listed in PRIOR-ART (stellar-etl logic, wallet-backend) is ideas-only until a licence/attribution step. Dependencies are permissive (check in HAL-035). |
| G-OUTREACH | Anything to Stellar Expert (quota, terms), SDF (checkpoint index idea), Concord, dtc-kit owner is drafted, never sent. |
| G-LEGAL | The snapshot lists public on-chain addresses only; no identity data, no screening. A hosted service would need review; this scaffold is a local library/CLI. |
| G-DTCC | The reconciliation module consumer (dtc-kit) must label any DTCC-derived requirement `published`/`inferred`/`unknown`; this project makes no DTCC claim. |
| G-SECRETS / G-VALUE | No keys, no writes, no transactions. |

## Risks

| ID | Risk | Likelihood / impact [E] | Mitigation / what we do |
|---|---|---|---|
| HAL-R01 | **No demand.** The programme notes record no named buyer for a record-date artefact; a snapshot is a building block, not a business [P: corporate_action_payout_engine.md section 6, screen_H_P019.md]. | High / high | Demand gate before investing past M4 (BUILD-PLAN); pitch as a public-good component for dtc-kit and Concord consumers. |
| HAL-R02 | **Absorption.** stellar-rpc#375 (serve recent historical state), Hubble ledger-grain tables, Stellar Expert adding a ledger parameter, Concord adding export (#822) could make the raw API redundant [P]. | Medium / high | The differentiator is the verifiable artefact (hash, reconciliation, coverage, independent verifier), not the lookup. Keep the schema consumable even if the producer is replaced. |
| HAL-R03 | **Baseline gap.** Old assets need state before the no-baseline window. Hubble needs a login; claimable balances have no snapshot table; history-archive route unmeasured. | High / high | HAL-011, HAL-012, HAL-014; classes excluded with reason and `unreconciled` rather than a false `exact`. |
| HAL-R04 | **Float balances in Hubble** (`FLOAT` columns). Balances above ~9e15 stroops lose exactness; units possibly not stroops [P docs; U semantics]. | Medium / high (silent error) | HAL-036 repair from the lake; RC-03 delta check; RC-05 when near head. |
| HAL-R05 | **Decode cost.** JS needed 4.3-8.2 s per ledger; a day is 17,280 ledgers [P: activity-ledger F-6]. Native Rust cost unmeasured; a record date a month ago from a day-before baseline is one day, but no-baseline mode on an older asset is far larger. | Medium / medium | HAL-024 measure; HAL-030 parallel; lazy decode; document supported windows. |
| HAL-R06 | **Events are not immutable for classic assets** (dmkozh, discussion #1843: classic events can be changed retroactively) [V]. RC-03 depends on them. | Medium / medium | Entries are primary; events only cross-check; record `core-version`/`protocol-version` of the lake objects in provenance. |
| HAL-R07 | **Custom contract tokens have no standard storage** and SEP-41 has no supply; events can be non-conforming (CHFD/GYEN, stellar-etl#467) [V]. | High / medium | Token profiles (HAL-017), `E_UNSUPPORTED_ASSET_CLASS`, exception corpus (HAL-033). |
| HAL-R08 | **Third-party dependency for time** (Stellar Expert: closed source, no quota/SLA, terms unknown). | Medium / low | Lake bisection fallback (verified working by HEAD); `--verify-time` cross-check; HAL-025. |
| HAL-R09 | **Lake availability / schema drift.** The bucket layout is `v1.1`; AWS or SDF may change it. Lake lag a few ledgers. Testnet layout differs. | Low / medium | Layout in one module (`hal_core::lake`) with verified vectors; `.config.json` read at start and compared. |
| HAL-R10 | **Reorg/finality.** The lake holds closed ledgers (Stellar has deterministic finality), so no reorg risk for externalised ledgers [I]. Objects could be rewritten (HEAD shows `Last-Modified`). | Low / low | Record `ETag`s of replayed objects in provenance optionally (HAL-029). |
| HAL-R11 | **Contracts that hold for others** (Soroswap pairs, Blend pools, vaults) appear as one `contract` holder; entitlement consumers may mis-assume end-holders. | High / medium | Documented non-goal (SPEC 12); `holderType` makes it visible; v2 brief. |
| HAL-R12 | **Hash disagreement risk across languages** (canonicalisation subtleties). | Low / high | Two implementations, vectors (HAL-003), SPEC 4 deliberately small. |
| HAL-R13 | **Memory/volume** for `native` or very large assets (millions of holders). | Medium / low | Streaming output (HAL-035); per-class counts in `coverage`. |

### Added 2026-11-03 (A1: state at any past ledger)

| ID | Risk | Likelihood / impact [E] | Mitigation / what we do |
|---|---|---|---|
| HAL-R14 | **SDF absorbs the fork half.** rs-soroban-sdk PR #1657 (draft, leighmcculloch, last push 2026-09-16) reads any key at any past ledger from the same AWS lake; if it merges, HAL's `fork` duplicates it [S: PRIOR-ART re-check 2026-11-03]. | Medium / medium | Fork export kept thin (writes the existing snapshot JSON). HAL-047: read #1657 and offer the index as a backend; draft in `drafts/`, the user decides (G-OUTREACH). |
| HAL-R15 | **Change log is not full state.** Keys never changed in the window cannot be enumerated or answered without an upstream; an upstream (RPC) answer is only valid if the entry is older than the window. | High / medium | SPEC 14.3 rules; `absent` vs `unresolved` never conflated; provenance per key; HAL-046 for a full-state baseline. |
| HAL-R16 | **Apply-order bugs in the decoder** would silently corrupt states at past ledgers. | Medium / high | Every STATE pre-image is compared with the reconstructed running state (`preimage_mismatches` must be 0); tip comparison with live RPC (HAL-042). |
| HAL-R17 | **Bandwidth and disk.** A ledger object is ~150-170 KB compressed; on this machine the lake downloaded at ~16-40 KB/s aggregate on 2026-11-03 (shared link, several agents) [P: curl timings]. A 7-day window is ~120,960 ledgers (~19 GB of objects [E: 120,960 x 160 KB]). | High / medium | Bounded windows, a local cache, prefetch script; scale numbers in README are measured on the window built here and extrapolated only with [E]. |
| HAL-R18 | **Evicted (archived) entries.** How RPC reports evicted persistent entries vs. what the index records (tag `archived`) is compared in HAL-042 only for sampled keys. | Medium / low | `archived: true` marker; fork export leaves archived entries out. |
| HAL-R19 | **Trust equals trust in the lake.** There are no ledger-entry proofs; the index verifies the header hash chain within its window but not against a validator-signed checkpoint. | Medium / medium | Pair with `datalake-verifier` (project #7) when it lands (cross-project request). |
| HAL-R20 | **Dependency advisories.** `cargo audit --no-fetch` on 2026-11-08: the workspace had RUSTSEC-2026-0391 on `zstd` 0.13.3 (stream-reuse data leak in archive decompression); fixed by pinning `zstd` =0.13.4, all 49 snapshot hashes re-verified after the bump. `fork-test/` (test harness, not shipped, signs nothing) still reports RUSTSEC-2026-0387 on `crypto-bigint` 0.5.5, which soroban-sdk 29.0.1 pins; waits for an upstream release. `paste` is flagged unmaintained (warning only). npm dependencies of `web/` and `site/` were not audited (registry unreachable from the build machine); they are exact-pinned with lockfiles. **2026-12-07:** `serde_json` (RUSTSEC-2026-0649, -0650) and `url` (RUSTSEC-2026-0592) updated to patched releases. Still reported in all three Rust workspaces: RUSTSEC-2026-0387 (`crypto-bigint` 0.5.5) and RUSTSEC-2026-0620 (`curve25519-dalek` 4.1.3 and 5.0.0), both reached through the pinned Soroban libraries and, for `curve25519-dalek` 4.1.3, `ed25519-dalek` 2. | Low / low | Re-run `cargo audit` and `pnpm audit` before any publish (DEPLOY.md). |

## Open questions for the user

1. Is a Google Cloud project available for HAL-010/011 (read-only BigQuery on `crypto-stellar`)? If not, the first real-data validation is limited to recently issued assets (no-baseline mode).
2. Which first consumer: dtc-kit/reconciliation, Concord export parity, or an issuer (BENJI-class assets need a baseline)? This sets the order of M3/M5.
3. Should claimable balances be mandatory for `exact` (current design) or may the user accept an `unreconciled` snapshot with the class excluded for older assets?
4. Appetite for a draft note to SDF about a lake-hosted checkpoint/ledger-time index (HAL-012 outcome). The user would send it.

## What would make us stop

* HAL-012 finds no feasible baseline route and HAL-011 shows Hubble data is not ledger-alignable: the product becomes "recent-window only", which Concord already covers; stop after M4.
* stellar-rpc#375 ships historical `getLedgerEntries` with a published retention far beyond 7 days **and** a verifiable-artefact consumer does not exist: stop.
* A dtc-kit owner or other consumer states the hash/coverage contract is not wanted: stop after the schema ships.
* Counsel (via the user) objects to publishing holder lists: stop hosting; keep the local CLI.
