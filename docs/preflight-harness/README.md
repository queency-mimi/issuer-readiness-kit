# preflight-harness (`@sik/preflight-harness`, ticket prefix PFH)

> Part of the [Issuer Readiness Kit](../../README.md). Written for the standalone project: see [how to read paths](../README.md#reading-the-per-tool-documents).

## Commands in this repository

Run from the repository root. Further down, the commands are as written for the standalone project; read their paths as the [docs index](../README.md#reading-the-per-tool-documents) explains.

```sh
pnpm pfh adapters             # the receive-check libraries compared side by side
pnpm pfh run --out out/pfh    # replay the 33 recorded testnet cases through each library
pnpm pfh dtc run              # DTC registered-wallet scenarios on the same cases
```

Read-only: nothing is signed or submitted. Stellar-Preflight is compared only after you clone it yourself with `packages/preflight-harness/scripts/fetch-competitors.sh`.

**MVP (2026-11-08). Read-only on mainnet. Never signs or submits on mainnet. Not a new receive-check library.**

A differential test harness for the Stellar libraries that answer "can this destination receive this asset?", plus a DTC registered-wallet readiness scenario pack. Demo: [Demo walkthrough](#demo-walkthrough). Later-phase hosting/publishing: [Deploy and publish checklist](#deploy-and-publish-checklist-later-phase). First findings: `docs/FINDINGS-2026-11-08.md`.

- Replays recorded Stellar testnet states through **stellagate-core** and **stellar-check** (npm, pinned) and, with the owner's opt-in, **salkimos/Stellar-Preflight** (pinned git clone), each through its own injection point, offline.
- Normalises every answer to a `ReceiveVerdict` with typed reason codes from a superset taxonomy (70 codes) and reports three kinds of finding: libraries disagree, a library is silent or abstains, a verdict differs from the case author's trust-tagged expectation, or a verdict contradicts a recorded ledger or simulation result (0 in the 2026-11-08 run).
- Exports 12 DTC readiness scenarios in dtc-kit's ScenarioPack format (validates against dtc-kit's published schema with 0 errors as of 2026-11-08), tagged by the weakest requirement row. Nothing here is DTC-compatible (G-DTCC).

## Status (2026-11-08, verified by running the commands in "Verified on")

| Area | Status | Evidence |
|---|---|---|
| Taxonomy, library inventories and code maps | Working | `pnpm check-inventory`: all three inventories match source (Stellar-Preflight read as text) |
| Fixture loader, schemas, provenance, secret guard | Working | `node src/cli.ts fixtures validate` |
| Testnet seeding + read-only capture + ground truth | Working (ran once) | 29 cases, ledgers 5,622,268 to 5,622,359, `fixtures/seed-runs/2026-11-08.json`; 18 Horizon payment results, 7 recorded simulations, 4 without ledger-derivable truth |
| stellagate-core adapter | Working | replays all 29 cases offline |
| stellar-check adapter | Working | replays all 29 (classic scope; muxed/contract cases reported as not applicable) |
| Stellar-Preflight adapter, `Chain` feeder, mapper | Written and unit-tested, **not executed** | clone present at `4599d9c77c66`; its dependency install did not complete (registry timeout, then the retry was refused by the agent permission system); needs the owner to run `scripts/fetch-competitors.sh` and set `PFH_ALLOW_COMPETITOR_CODE=1` |
| Diff engine, markdown/JSON reports, `pfh run`, `pfh report --check` | Working | `pnpm report`: 5 disagreements, 14 gaps, 2 differ from authored expectation, 0 contradict recorded results, 1 note; deterministic |
| DTC readiness evaluator, `pfh dtc run`, `pfh export-pack` | Working | all 12 scenarios evaluated (2026-12-03); contract tokens judged from recorded permission reads |
| Web report (`web/`) | Working, static | `pnpm demo:data && cd web && pnpm build` |
| Live mode (`pfh run --live`) | Not implemented | PFH-014 (throws `NotImplemented`) |
| SEP-57 cases | Captured 2026-12-03 from the kit demo token | 4 cases (ready, frozen #302, unverified #304, paused #1000), `pnpm --filter @sik/preflight-harness run capture:demo-token`. No installed library covers custom contract tokens, so they are shown as not compared; Stellar-Preflight claims to and is still not executed |
| SEP-8 discovery (`pfh sep8`) | Working, GET only | never calls an approval server; no genuine live regulated asset found to capture (see `NOT_CAPTURED_REASON`) |
| SEP-41 and allowlist cases | Not captured | PFH-021 (remaining) |
| Drift check, minimiser, upstream issue drafts | Not started | PFH-025, PFH-035, PFH-036 |

Simulation facts the cases rest on are in [Specification](#specification-normative) section 8 with trust tags; the testnet run settled the maintain-liabilities-only result (`op_not_authorized`). Re-verification spikes: PFH-030 to PFH-034.

Not verified: `pnpm audit` (root and web) timed out against registry.npmjs.org in the audit and in this session (IPv6 route). Lockfiles pin versions and have no install-script packages; run `NODE_OPTIONS=--dns-result-order=ipv4first pnpm audit --prod` before any publish step.

## Read order

[`docs/GATES.md`](../GATES.md), then [Specification](#specification-normative) (normative), [Architecture](#architecture), [Tasks](#tasks), [Testing](#testing), [Risks](#risks), [Prior art](#prior-art), [Sources](#sources).

## Layout

```
SPEC.md ARCHITECTURE.md TASKS.md TESTING.md RISKS.md PRIOR-ART.md SOURCES.md
DEMO.md DEPLOY.md docs/FINDINGS-2026-11-08.md
src/taxonomy/    codes.ts (70 codes), library-maps.ts (inventories + mappings), inventory-check.ts
src/adapters/    three adapters, feeders (Horizon-shaped JSON, Stellar-Preflight Chain), mappers, probe, registry
src/fixtures/    catalogue.ts (34 cases), load.ts, validate.ts, capture.ts, seed.ts
src/verdict/     derive.ts        src/report/  diff.ts, render.ts, facts.ts      src/run.ts  src/cli.ts (pfh)
src/dtc/         scenarios.ts (12), readiness.ts, run.ts                src/export/  scenario-pack.ts
schemas/         case, state-snapshot, ground-truth, receive-verdict, provenance
fixtures/        cases/ (29 recorded testnet cases), synthetic/ (2), packs/ (golden ScenarioPack), seed-runs/
scripts/         lint, check-inventory, seed-testnet, capture, demo-data, make-synthetic-fixtures, fetch-competitors.sh
test/            15 test files, golden/report.md
web/             Vite + React + TS strict + Tailwind v4 static report (own package.json and lockfile)
out/             last `pnpm report` output (verdicts.json, report.json, report.md)
```

## Commands

```
pnpm install              # Node >=22.18 (24 tested), pnpm 10.22.0, own pnpm-lock.yaml
pnpm typecheck            # tsc --noEmit (strict, noUncheckedIndexedAccess, erasableSyntaxOnly, verbatimModuleSyntax)
pnpm test                 # node --test test/*.test.ts  (no build step)
pnpm lint                 # SPDX headers, TODO needs a ticket id, no secret-seed-shaped strings, JSON parses
pnpm check                # all three
node src/cli.ts adapters  # which libraries are installed/available and how to install the rest
node src/cli.ts taxonomy  # the 70 reason codes     node src/cli.ts catalogue   # the 34 cases
node src/cli.ts fixtures validate                   # schema + provenance + secret checks
pnpm report                                         # pfh run over fixtures/cases -> out/
node src/cli.ts dtc run                             # DTC readiness scenarios -> out/dtc-readiness.json
pnpm export-pack                                    # golden ScenarioPack
pnpm demo:data && (cd web && pnpm install && pnpm build)   # web report -> web/dist
pnpm seed:testnet                                   # network, TESTNET writes with throwaway keys; not needed for the demo
node scripts/make-synthetic-fixtures.ts             # regenerate fixtures/synthetic/
scripts/fetch-competitors.sh                        # YOU run this to get Stellar-Preflight (network, third-party code)
```

## Verified on

2026-11-08, Linux, Node v24.18.0, pnpm 10.22.0: `pnpm check` (typecheck ok; 86 tests, 85 pass, 0 fail, 1 skipped = the Stellar-Preflight opt-in test; `lint ok`; inventory check ok for all three libraries), `pnpm demo:data` (29 captured cases, 22 findings, 11/12 DTC scenarios), `cd web && pnpm build` (tsc + vite, ok), `node src/cli.ts report --in out/verdicts.json --check out/report.json` (matches). `scripts/fetch-competitors.sh` was attempted: the clone is at the pinned commit, but the SDK dependency install timed out on the npm registry (IPv6 unreachable), and the IPv4 retry was refused by the agent permission system, so Stellar-Preflight was not executed.

2026-10-31 (scaffold): `pnpm install --frozen-lockfile` ok; both npm libraries install and load.

## Licence

Apache-2.0 (repo root `LICENSE`). Libraries under test keep their own licences (MIT, Apache-2.0); none is copied.

## Contents of this file

The project documents that were once separate files (SPEC, TASKS and the others) are the sections below: [Demo walkthrough](#demo-walkthrough) · [Specification (normative)](#specification-normative) · [Architecture](#architecture) · [Tasks](#tasks) · [Testing](#testing) · [Risks](#risks) · [Prior art](#prior-art) · [Sources](#sources) · [Deploy and publish checklist (later phase)](#deploy-and-publish-checklist-later-phase)


## Demo walkthrough

Written 2026-11-08. Everything below runs offline from committed fixtures, except the optional steps marked "network".

### 1. Run it from a clean checkout

Needs Node >= 22.18 (24.18.0 tested) and pnpm 10.22.0. No keys, no accounts and no network after install.

```bash
cd projects/preflight-harness
pnpm install --frozen-lockfile        # harness + the two npm libraries under test (stellagate-core 0.1.1, stellar-check 0.1.1)
pnpm check                            # typecheck + 86 tests (85 pass, 1 skipped: the Stellar-Preflight opt-in test) + lint + inventory check

# The engine, on the 29 recorded testnet cases
node src/cli.ts adapters              # which libraries are present; Stellar-Preflight shows MISSING/not opted in, with the reason
node src/cli.ts fixtures validate     # schema + provenance + secret checks over fixtures/cases
pnpm report                           # pfh run -> out/verdicts.json, out/report.json, out/report.md
node src/cli.ts report --in out/verdicts.json --check out/report.json   # determinism: rebuilt report equals the stored one
node src/cli.ts dtc run               # 12 DTC readiness scenarios against the fixtures -> out/dtc-readiness.json
pnpm export-pack                      # regenerate the golden ScenarioPack (byte-identical if nothing changed)

# The web report
pnpm demo:data                        # fixtures -> web/src/data/report.json + web/public/dtc-wallet-readiness.pack.json
cd web
pnpm install --frozen-lockfile
pnpm build                            # tsc --noEmit + vite build -> web/dist (static, no runtime fetch)
pnpm preview                          # http://localhost:4173
```

`web/dist/` is a plain static folder (`base: './'`); `python3 -m http.server -d web/dist 4173` serves it as well.

#### Optional: add the third library (your decision, network)

Stellar-Preflight is not on npm. Executing it means running downloaded third-party code, which the project's rules (`docs/GATES.md`, G-THIRD-PARTY-CODE) leave to you. On 2026-11-08 an agent session ran the fetch script, but the dependency install timed out (the npm registry was unreachable over IPv6). The retry was then refused by the permission system, so the column still reads "Not run".

```bash
NODE_OPTIONS=--dns-result-order=ipv4first scripts/fetch-competitors.sh   # pinned commit 4599d9c77c66, pnpm install --ignore-scripts
PFH_ALLOW_COMPETITOR_CODE=1 pnpm test                                     # runs the skipped adapter test too
PFH_ALLOW_COMPETITOR_CODE=1 pnpm report
PFH_ALLOW_COMPETITOR_CODE=1 pnpm demo:data && (cd web && pnpm build)
```

The adapter, the snapshot-to-`Chain` feeder and the result mapper are already written. Until this has run, nothing on the page or in the reports claims a Stellar-Preflight result.

#### Optional: re-seed testnet (network, testnet writes)

`pnpm seed:testnet` creates fresh accounts on **testnet only** with `Keypair.random()` keys held in memory, captures read-only snapshots, submits one payment per classic case for ground truth, and writes new fixtures plus a public record in `fixtures/seed-runs/`. It refuses any non-testnet passphrase. You don't need it for the demo. Re-run it after a testnet reset if you want the explorer links to resolve again.

### 2. Investor demo script (about 4 minutes)

Open the built report (`pnpm preview`). The theme toggle is at the top right. Dark mode suits a projector.

**0:00 Overview: the question.** "Wallets and custodians ask one question before every transfer: can this address actually receive this asset? Three small open-source libraries answer it. We ran them all against the same recorded Stellar testnet states and compared their answers to what the ledger really did."
- Point at the three gate badges in the header: testnet only, not DTC-certified, unaudited. They stay on every page.
- Point at the "Stellar-Preflight: not run" notice. "There are three libraries; two ran today. The third needs an explicit opt-in to execute downloaded code, so the page says so instead of showing a column of guesses."
- The headline figure: **3 of 29 cases** where the libraries that ran give different verdicts. The chip under it reads "Testnet run, 2026-11-08, ledgers 5,622,268 to 5,622,359".

**0:45 "Where the libraries split".** Three cards, each with the real testnet result beside the two verdicts:
- Destination is the issuer: the payment succeeded on testnet (`success`). stellagate-core says "can receive", stellar-check says "unknown".
- XLM to a non-existent account: the ledger says `op_no_destination`. One library warns, the other blocks.

**1:30 Diff matrix.** Click "Open the matrix".
- Each row is a recorded case. The "Testnet evidence" column has the real Horizon result code and a transaction hash that links to stellar.expert. That link only resolves until the next testnet reset; the fixture keeps the hash either way.
- Dashed boxes mark a "left out" code: a reason the ledger state requires that the library did not report. Show `classic.trustline-maintain-liabilities-only`: both libraries block correctly but report a plain "not authorised", which loses the more specific state.
- Filters (the family row and the rows filter combine, they are ANDed): click "SAC", then "Not compared". Four SAC cases remain, all "Not compared": neither npm library claims SAC transfers to G addresses. That's a scope difference, not a defect, and the page labels it that way. "With findings" plus "SAC" is empty by design (those four rows have no findings); the empty state has a "Clear both filters" button.
- Point at the amber "differs from expected [I]" marker on the two XLM-to-new-account rows. "This is not the ledger contradicting a library. It is the case author's expectation, with its trust tag, differing from the answer. Read the evidence line before concluding anything."
- Point at `sac.c-address-undeployed`: the recorded simulation passed, and the cell says it is not decisive, because a simulation cannot see that no contract is deployed there.

**2:30 Case drill-down.** Click `classic.destination-is-issuer`. You see the recorded snapshot facts (ledger, flags, trustlines), each library's verbatim status and reasons, and the ground-truth transaction.

**3:00 Findings.** 22 findings, all generated by `pfh run`: 5 disagreements, 14 gaps (13 omitted reasons plus 1 abstention), 2 where a verdict differs from the case author's expectation (trust-tagged, not recorded evidence), 0 that contradict a recorded ledger or simulation result, and 1 informational note. "None of these is a judgement about code quality. They are the places where an integrator would get a different answer depending on the library they picked."

**3:30 DTC scenario pack.** The amber notice is the verbatim dtc-kit disclaimer: DTC-shaped, not DTC-certified. The 12 readiness scenarios each carry the weakest trust tag of the requirement rows they rest on. 11 were evaluated against the recorded cases and 1 is not evaluated, with the reason (it needs a SEP-57 token on testnet). "Download pack" gives the ScenarioPack JSON that validates against dtc-kit's published schema.

**4:00 Method and limits.** End here. "Every number came from the fixtures through one script. Here is what we did not test." That list is the roadmap.

### 3. What not to say in the demo

- Don't say "three libraries were compared". Two ran; the third is wired but not executed.
- Don't call the DTC pack "DTC-compatible" or "DTCC-approved" (gate G-DTCC).
- Don't call the harness the first of its kind. [Prior art](#prior-art) found no other differential harness among the repos it searched, and that search was bounded.
- Don't present the findings as bugs filed upstream. Nothing was posted anywhere (G-OUTREACH).

## Specification (normative)

Status: scaffold, 2026-10-31. Package `@sik/preflight-harness`, ticket prefix `PFH`.
Trust tags: [P] primary source read (URL/path and date), [S] secondary (discovery notes, other agents' runs), [V] vendor, [I] inference, [E] estimate, [U] unverified (spike exists). RFC 2119 key words apply.

### 0. Scope

A **differential test harness** for libraries that answer "can this destination receive this asset?". It runs the same fixture set through several libraries, normalises each answer to one verdict type with typed reason codes, and reports where they disagree, where they miss something, and where they contradict ledger or simulation evidence. It also exports a **DTC registered-wallet readiness scenario pack** for dtc-kit's runner.

It is read-only. It never signs, never submits a payment, never calls a SEP-8 approval server, never holds keys. The single exception is the **testnet seeding** step of fixture capture (SPEC 2.3.3), which uses throwaway keys generated at runtime on testnet only.

Not a sixth receive-check library (the discovery note's explicit advice: "Do not ship a sixth library"). Not a batch/payout tool. Not a replacement for SDF's `preflightPayment` (js-stellar-sdk issue #1601, open as of the note [S]). Nothing here may be described as DTC-compatible (G-DTCC).

#### 0.1 Libraries under test (verified 2026-10-31)

| Adapter id | Package / repo | Install method | Version / commit read | Licence | Notes |
|---|---|---|---|---|---|
| `stellar-preflight` | `salkimos/Stellar-Preflight` | **git clone only.** `@stellar-preflight/sdk` and `stellar-preflight` are 404 on npm [P: `npm view`, 2026-10-31]. `packages/sdk` is `private`, version `0.0.0`, exports `./src/index.ts` (TypeScript source), which Node will not type-strip inside `node_modules` [I]. Use `scripts/fetch-competitors.sh` -> `.competitors/` | commit `4599d9c77c66` (2026-10-08, 9 commits) [P] | MIT [P: LICENSE] | injectable `Chain` |
| `stellagate-core` | npm `stellagate-core` 0.1.1; repo `StellaGate/stellagate` | `pnpm add -D stellagate-core@0.1.1` (installed here, loads: exports `check`, `requiresMemo`, ...) [P] | npm 0.1.1 (modified 2026-10-12); git HEAD read `5cdd7cd6ce95` (2026-10-19) differs from the tarball date | Apache-2.0 [P] | injectable `AccountSource`, `ContractSource`, `DirectorySource`, `FederationResolver` |
| `stellar-check` | npm `stellar-check` 0.1.1; repo `GautamBytes/stellar-check` | `pnpm add -D stellar-check@0.1.1` (installed, loads: `checkPayment`, `assessPayment`, `HorizonProvider`, `importPaymentXdr`) [P] | npm 0.1.1; git `f29a88998378` (2026-09-06) | Apache-2.0 [P] | injectable `PaymentProvider`; pins `@stellar/stellar-sdk` 17.0.1 |

Other receive-side libraries named in the discovery note and **not** in v1: `Eldren-cmd/stellar-send-guard` (G-address only, thin, not on npm), `Boxkit-Labs/stellar-address-kit` (routing, not receivability), `rail402.dev/stellar` (x402-specific). Adding an adapter needs only the interface in section 5 and a mapping in `src/taxonomy/library-maps.ts`.

### 1. Data flow

```
 fixtures/cases/<id>/{case.json, state.json, truth.json + *.provenance.json}     <- captured by script (section 2)
        |
        v   StateSnapshot (library-neutral)                        ground truth (Horizon result / simulation)
 adapter.replay(case, snapshot)  --- feeds each library's injection point --->  library output (raw)
        |  map codes through library-maps -> ReasonCode; derive verdict (section 4)
        v
 ReceiveVerdict[]  --->  buildDiffReport(cases, truth, verdicts)  --->  out/report.json + out/report.md
                                                              (matrix, agreements, findings)
 DtcScenarioDef[] + cases ---> evaluateDtcReadiness ---> buildScenarioPack ---> out/dtc-wallet-readiness.pack.json
```

### 2. Fixtures

#### 2.1 Layout

```
fixtures/cases/<caseId>/case.json              CaseFile (schemas/case.schema.json)
fixtures/cases/<caseId>/state.json             StateSnapshot (schemas/state-snapshot.schema.json)
fixtures/cases/<caseId>/state.provenance.json  (schemas/provenance.schema.json)
fixtures/cases/<caseId>/truth.json             GroundTruth (schemas/ground-truth.schema.json), when obtainable
fixtures/cases/<caseId>/truth.provenance.json
fixtures/synthetic/<caseId>/...                hand-specified states for unit tests only (provenance kind "synthetic")
```
`caseId` matches `^[a-z0-9]+(\.[a-z0-9-]+)+$`. A case is **catalogued** (an entry in `src/fixtures/catalogue.ts`) before it is **captured** (`captured: true` and files present). At scaffold time 0 of 32 cases are captured; 2 synthetic fixtures exist (generated by `scripts/make-synthetic-fixtures.ts`).

#### 2.2 StateSnapshot

Library-neutral facts: accounts (or `null` for non-existent) with flags, data entries (base64), trustlines (balance, limit, buying/selling liabilities, `authorized`, `authorizedToMaintainLiabilities`, `clawbackEnabled`); contracts (`exists`, `kind` sac/wasm, `wraps`, recorded read results); SAC balances keyed `sacId:holder`; **recorded simulations** (`call` string, `source`, result ok or `{error, contractErrorCode}`); optional directory and federation answers; `networkParams` (base reserve and fee); `ledger` and `capturedAt`. Amounts are stroops as decimal strings. Horizon and RPC reads are **not atomic with each other**; `provenance.readsAreAtomic` is always `false` (stellar-check's report carries `atomic: false` for the same reason [P: `src/types.ts`]). The snapshot `ledger` is the RPC `getLatestLedger` at capture.

#### 2.3 Capture (PFH-020..023)

1. **Read-only capture** (mainnet or testnet): Horizon `GET /accounts/{id}` (balances incl. `is_authorized`, `is_authorized_to_maintain_liabilities`, `is_clawback_enabled`, `limit`, `buying_liabilities`, `selling_liabilities`, `flags`, `data`, `subentry_count`, `num_sponsoring`, `num_sponsored`, `home_domain`); Soroban RPC `getLatestLedger`, `getLedgerEntries` (contract instance keys, SAC balance keys); `simulateTransaction` with an **unsigned** envelope for SAC/SEP-41 transfers (`call`, `source` recorded); `stellar.toml` GETs (SEP-1) for SEP-8 discovery only. Third-party directory (StellarExpert) is queried only if its rate limit allows and is recorded under `directory`; if blocked, record it in [Sources](#sources) and move on (no bypass).
2. **Rules**: no login, no signup, no WAF/CAPTCHA bypass, no calls to SEP-8 approval servers (a POST may have side effects, `action_required`, per discovery note row 21 [S]); mainnet is GET and unsigned simulation only.
3. **Testnet seeding** (PFH-021/022): the only writing code. Generates throwaway keypairs with `Keypair.random()` per run, funds with Friendbot, creates issuers/trustlines/offers/contracts for a catalogue case, captures the snapshot, optionally submits one payment to record the Horizon operation result as ground truth (PFH-022). Keys are never written to disk, logged, or put in a fixture (G-SECRETS); the loader and `pnpm lint` reject seed-shaped strings; the code refuses any network except testnet (`PFH_E_CAPTURE_WRITE_ATTEMPT`). Account addresses in testnet fixtures are public and become dead once the network resets [I]; fixtures are snapshots, not live dependencies.
4. **Provenance**: every captured file has `<name>.provenance.json` with script path and commit, URLs queried, RPC/Horizon versions, ledger, capture time, `containsSecrets:false`, notes. Missing provenance is `PFH_E_FIXTURE_PROVENANCE_MISSING`.
5. **Drift**: a fixture is dated evidence. PFH-025 re-captures and diffs; a changed verdict on unchanged inputs is a finding, not a silent update.

#### 2.4 Ground truth

`horizon-result` (operation result of a real testnet payment: `success`, `op_no_destination`, `op_no_trust`, `op_not_authorized`, `op_line_full`, `op_underfunded`, `other`, plus `txHash`), `simulation` (`ok` or `contract-error` with code), `out-of-band` (explicitly not derivable), `none`. Evidence tags: Horizon codes -6/-8/-7/-5 = no_trust/line_full/not_authorized/no_destination were decoded from StellaGate's published testnet tx hashes by the discovery agent [S]; re-verified by PFH-022.

### 3. Reason taxonomy (superset)

`src/taxonomy/codes.ts` (`REASON_CODES`, 70 codes at v1, `TAXONOMY_VERSION = 1`) is normative; `pfh taxonomy` prints it. Each code has `group`, `scope` (`receive`, `sender`, `meta`), `defaultSeverity`, `derivation` (`local`, `public-read`, `simulation`, `out-of-band`) and a summary.

#### 3.1 How it was derived

(a) Union of the three libraries' code inventories, read from source at the pinned commits: Stellar-Preflight 32 codes (`packages/sdk/src/codes.ts`, `docs/codes.md`; the discovery note says "about 31", the source has 32), stellagate-core 25 codes (22 literals in `check.ts`/`holdability.ts` plus the three dynamic `destination_${ParseError}` values `empty`, `secret_key`, `invalid` from `address.ts`), stellar-check 18 (`DiagnosticCode`, `docs/diagnostics.md`) [P]. (b) Reasons the discovery table lists that no library implements, kept so the taxonomy does not shrink to the libraries' blind spots [S: `screen_H_P054.md` reason table rows 15, 19, 21 to 24]: `MUXED_ID_DROPPED_BY_RECEIVER`, `SAC_SENDER_DEAUTHORIZED` / `SAC_RECIPIENT_DEAUTHORIZED` / `SAC_DEAUTHORIZED_PARTY_UNKNOWN`, `REGULATED_ASSET_APPROVAL_REQUIRED`, `TOKEN_ADDRESS_FROZEN`, `TOKEN_PAUSED`, `TOKEN_IDENTITY_UNVERIFIED`, `TOKEN_ALLOWLIST_EXCLUDED`, `TOKEN_BLOCKLISTED`, `TOKEN_COMPLIANCE_REJECTED`, `NATIVE_BALANCE_CAP` (stellar-check handles it under the capacity code), `RESERVE_INSUFFICIENT_FOR_TRUSTLINE`, `SIM_ACCOUNT_OR_TRUSTLINE_MISSING`. (c) Sender-scope codes keep libraries' sender-side output (`SENDER_*`, `FEE_BUDGET_TOO_LOW`) so nothing a library says is dropped.

#### 3.2 Per-library mapping

`src/taxonomy/library-maps.ts` holds `LIBRARY_INVENTORY` (the code lists, with install method and commit) and `LIBRARY_CODE_MAP`. Every library code maps to one or more canonical codes. One library code can cover several situations; the mapping lists all candidates and the adapter chooses by evidence:

| Library code | Canonical candidates | Disambiguation |
|---|---|---|
| stellagate `sac_balance_not_authorized` | `SAC_BALANCE_NOT_AUTHORIZED`, `SAC_BALANCE_NEEDS_AUTHORIZATION` | emitted at two sites in `holdability.ts`; split on message text "has not been approved" |
| stellagate `trustline_not_authorized` | `TRUSTLINE_NOT_AUTHORIZED`, `TRUSTLINE_MAINTAIN_LIABILITIES_ONLY` | its `Trustline` type has one `authorized` boolean, so it cannot tell them apart; the adapter reports the parent code and the report notes the gap |
| stellagate `memo_required` | `MEMO_REQUIRED`, `MEMO_REQUIRED_DIRECTORY` | message contains "(public directory)" |
| stellar-check `DESTINATION_NOT_AUTHORIZED` | `TRUSTLINE_NOT_AUTHORIZED`, `TRUSTLINE_MAINTAIN_LIABILITIES_ONLY` | `assess.ts` message says maintain-liabilities authorisation is insufficient; the code does not split |
| stellar-check `DESTINATION_CAPACITY_EXCEEDED` | `TRUSTLINE_LIMIT_EXCEEDED`, `NATIVE_BALANCE_CAP` | by asset (native vs credit) |
| stellar-preflight `TRANSFER_SIMULATION_FAILED` | `SIMULATION_TRANSFER_FAILED` or a refinement | the library puts the contract error name in the reason text (`simReason`); the adapter refines from the recorded contract error code |
| stellagate `destination_unfunded` | `ACCOUNT_UNFUNDED` | severity is `warn` for native, `block` for other assets |

Known cross-library severity disagreement (from source): `MEMO_REQUIRED` is `warning` in stellar-preflight and `block` in stellagate-core; stellar-check reports it as an issue (status `issues_found`). The report surfaces such cases as `severity_differs`.

#### 3.3 Refinement and same-fact relations

`REFINES` (child -> parent) and `SAME_FACT` (groups of codes that name one fact differently) are exported from `codes.ts` and drive agreement levels (section 6.2).

#### 3.4 Versioning

Adding, removing or renaming a code bumps `TAXONOMY_VERSION`, updates this section and `pfh taxonomy`, and is recorded in `docs/CHANGELOG.md` (repo root) because the scenario pack and reports quote codes. Codes are never reused with a different meaning.

### 4. ReceiveVerdict

TypeScript: `src/types.ts`; schema: `schemas/receive-verdict.schema.json`.

```ts
interface ReceiveVerdict {
  schema: "sik.receive-verdict/1"; adapterId; adapterVersion; caseId;
  verdict: "can_receive" | "can_receive_with_warnings" | "cannot_receive" | "unknown";
  reasons: ReasonEntry[];      // receive and meta scope
  senderSide: ReasonEntry[];   // sender scope, never affects `verdict`
  unmapped: string[];          // library codes with no mapping
  libraryStatus: string;       // READY/WARNING/BLOCKED | ok/warn/block | no_known_issues/issues_found/incomplete (verbatim)
  raw: unknown;                // library output verbatim (JSON-safe), timestamps stripped
  error?: { kind: "adapter_unavailable" | "threw" | "timeout"; message: string };
}
interface ReasonEntry { code: ReasonCode; severity: "info"|"warning"|"blocking"; party; libraryCode: string; message?: string }
```

#### 4.1 Derivation (the harness decides the class, from mapped reasons, not from the library's status string)

In priority order: (1) `error` present -> `unknown`. (2) any receive-scope reason with severity `blocking` -> `cannot_receive`. (3) any meta-scope reason with severity `warning` or `blocking` (provider failure, invalid asset/amount, unsupported scenario, network mismatch) -> `unknown`. (4) any receive-scope reason with severity `warning` -> `can_receive_with_warnings`. (5) otherwise `can_receive`. `info` never changes the class. Sender-scope reasons are ignored by all steps. The library's own status is stored in `libraryStatus`; a mismatch between the derived class and a simple status mapping (READY<->can_receive, WARNING<->warnings, BLOCKED<->cannot_receive, ok/warn/block likewise, `no_known_issues`<->can_receive, `issues_found`<->cannot_receive, `incomplete`<->unknown) is reported as an informational finding, not an error: it exposes libraries whose severities are inconsistent.

#### 4.2 Unmapped codes

An unmapped library code makes the run fail with `PFH_E_UNMAPPED_LIBRARY_CODE` unless `--allow-unmapped`, in which case it is listed in `unmapped` and as a finding. This is how a library upgrade that adds a code is noticed.

### 5. Library adapter interface

`src/adapters/types.ts`: `LibraryAdapter { id; info(); capabilities(); replay(case, snapshot); live?(case, options) }`. `replay` MUST be deterministic and offline: all reads are served from the snapshot. It MUST NOT throw for library failures (return a verdict with `error`). Adapters strip nondeterministic fields (timestamps, durations) from `raw`.

#### 5.1 Injection points (read from source, [P] 2026-10-31)

| Library | Entry | Injection | Feeding from a snapshot |
|---|---|---|---|
| stellar-preflight | `preflight(input, {chain})` | `Chain {account, trustline, contract, sacBalance, call, errorName?}` (`packages/sdk/src/chain.ts`) | `account` from `accounts[id]` flags + `config.memo_required`; `trustline` from `accounts[id].trustlines`; `contract`/`sacBalance` from `contracts`/`sacBalances`; `call` matches a recorded simulation by canonical call string, and returns an error "no recorded simulation" otherwise (then the verdict is `unknown` for that check); `errorName` from recorded reads |
| stellagate-core | `check({to, from?, memo?, asset?, amount?, network, accounts, contracts, federation, directory})` | `AccountSource.loadAccount`, `ContractSource {contractExists, sacBalance}`, `FederationResolver`, `DirectorySource` (null to skip) (`src/sources.ts`) | `loadAccount` from `accounts` (trustlines reduced to its single `authorized` boolean, data base64); `contractExists` from `contracts`; `directory: null` unless `snapshot.directory` present |
| stellar-check | `checkPayment(intent, provider)` | `PaymentProvider {url, getNetwork(), getAccount(address), checkMemo(payment)}` (`src/types.ts`) | `getAccount` returns Horizon-shaped account JSON rebuilt from the snapshot (balances with `asset_type`, `is_authorized`, limits and liabilities, `subentry_count`, `num_sponsoring/ed`); `getNetwork` from `networkParams` and `ledger`; `checkMemo` from the data entry. `PaymentIntent.source` is required, so cases without a sender use the case's `referenceSender` (a funded account in the snapshot); sender-side output is kept in `senderSide` |

#### 5.2 Capabilities

`AdapterCapabilities` (classic/native/muxed/contract destination, SAC transfer, SEP-41, memo, federation, distinguishes maintain-liabilities, accepts injected state, requires sender, uses sender for simulation) are stated per adapter in `src/adapters/*.ts` from the source reading; PFH-013 verifies each against behaviour. A case a library does not claim to cover is `applicable: false` for it (shown "n/a", never a gap). Current claims: stellar-check does not claim muxed, contract, SAC or SEP-41 destinations (its own tests treat M/federation/Soroban as out of scope [P: `docs/fixtures.md` group 27]); stellagate-core claims no SAC transfer simulation and no SEP-41; stellar-preflight claims all but federation.

#### 5.3 Live mode

`pfh run --live` calls the library against the network read-only (`live()`), for spot checks and fixture refresh. Live results are never mixed into the fixture-based headline numbers.

### 6. Comparison and report

#### 6.1 Matrix

One row per case, one cell per adapter: derived class, receive codes, sender codes, worst receive severity, applicability, error. Row agreement: `unanimous`, `split`, or `unanimous-unknown`.

#### 6.2 Agreement levels (per pair of applicable adapters)

L0 exact (same class and same receive-code set); L1 refinement (same class, equal after replacing each code by its `REFINES` ancestors and merging `SAME_FACT`); L2 class-only (same class, different facts); L3 differ (classes differ). A row is `unanimous` when every pair is L0 or L1.

#### 6.3 Findings

`verdict_class_differs`, `reason_set_differs`, `severity_differs`, `coverage_gap` (an applicable adapter omits a code the catalogue says a correct complete library should report, closure applied), `differs_from_expected` (class differs from the catalogue expectation when that is not `undetermined` and the answer is not `unknown`; carries the expectation's trust tag and a plain-text relation to the recorded result; an authored judgement, never counted as an error), `abstained` (the library answered `unknown` where the catalogue expects a verdict; a scope/coverage fact, grouped with gaps), `contradicts_ground_truth` (class implies success but the Horizon result/simulation is a failure, or the reverse; not evaluated for cases tagged `@not-derivable`), `scope_leak` (a sender-scope condition changed the receive class), `adapter_error`, `unmapped_code`. Each finding has case, adapters, codes and a one-line detail. The report separates **disagreements** (libraries disagree), **gaps** (a library is silent), **expectation differences** (a verdict differs from a trust-tagged authored expectation), and **errors** (a verdict contradicts a recorded ledger or simulation result, or a library failed). Only errors are claims about evidence.

#### 6.4 Outputs

`out/report.json` (`DiffReport`, keys in stable order so two runs diff cleanly) and `out/report.md`: header (taxonomy version, adapter versions and commits, fixture ledger range, counts of captured vs catalogued vs synthetic cases), the matrix table, findings grouped by kind with the case and code, a per-case appendix with each library's verbatim status and reasons, and a "not evaluated" section listing uncaptured cases. Numbers in the headline count captured, non-synthetic cases only.

#### 6.5 Determinism

Same fixtures + same library versions -> byte-identical report. Report generation reads no clock except the `generatedAt` header, which is excluded from the comparison used by `pfh report --check`.

### 7. Case catalogue (32 cases)

Source of truth: `src/fixtures/catalogue.ts`; `pfh catalogue` lists it. Each entry carries the capture recipe (strategy `seed-testnet` or `discover-mainnet`), `mustReport` (canonical codes a correct, complete library should report), `mustNotReport`, expected class (or `undetermined`), the ground-truth kind and value to confirm at capture, and a tagged rationale. Expected values marked [U] in the rationale are hypotheses until PFH-022/031 captures them.

| Case | Title | Net | Must report | Expected class | Ground truth to capture |
|---|---|---|---|---|---|
| `classic.ready` | Classic asset, authorised trustline with room | testnet | none | can_receive | horizon-result success |
| `classic.trustline-missing` | Funded account without a trustline | testnet | `TRUSTLINE_MISSING` | cannot_receive | horizon-result op_no_trust |
| `classic.trustline-unauthorized` | Trustline exists, issuer AUTH_REQUIRED, not authorised | testnet | `TRUSTLINE_NOT_AUTHORIZED` | cannot_receive | horizon-result op_not_authorized |
| `classic.trustline-maintain-liabilities-only` | Trustline authorised to maintain liabilities only | testnet | `TRUSTLINE_MAINTAIN_LIABILITIES_ONLY` | cannot_receive | horizon-result op_not_authorized |
| `classic.line-full` | Amount exceeds trustline room | testnet | `TRUSTLINE_LIMIT_EXCEEDED` | cannot_receive | horizon-result op_line_full |
| `classic.line-exact-fit` | Amount exactly fills the trustline | testnet | none | can_receive | horizon-result success |
| `classic.line-full-by-buying-liabilities` | Room consumed by buying liabilities | testnet | `TRUSTLINE_LIMIT_EXCEEDED` | cannot_receive | horizon-result op_line_full |
| `classic.unfunded-credit-asset` | Credit asset to a non-existent account | testnet | `ACCOUNT_UNFUNDED` | cannot_receive | horizon-result op_no_destination |
| `native.unfunded-create-required` | XLM to a non-existent account, amount at least 1 XLM | testnet | `ACCOUNT_UNFUNDED` | can_receive_with_warnings | horizon-result op_no_destination |
| `native.unfunded-below-minimum` | XLM below the createAccount minimum | testnet | `AMOUNT_BELOW_ACCOUNT_MINIMUM` | cannot_receive | horizon-result op_no_destination |
| `memo.required-no-memo` | SEP-29 memo required, none supplied | testnet | `MEMO_REQUIRED` | undetermined | none |
| `memo.required-memo-supplied` | SEP-29 memo required, memo supplied | testnet | none | can_receive | none |
| `memo.contract-sender-with-memo` | Contract sender, memo supplied | testnet | `MEMO_UNSUPPORTED_FOR_CONTRACT_SENDER` | cannot_receive | none |
| `muxed.classic-ready` | Muxed address over a ready account | testnet | none | can_receive | horizon-result success |
| `muxed.base-unfunded` | Muxed address over a non-existent account | testnet | `ACCOUNT_UNFUNDED` | cannot_receive | horizon-result op_no_destination |
| `classic.clawback-enabled` | Asset with clawback enabled | testnet | `ASSET_CLAWBACK_ENABLED` | can_receive | horizon-result success |
| `classic.auth-revocable` | Asset whose issuer can revoke authorisation | testnet | `ASSET_AUTH_REVOCABLE` | can_receive | horizon-result success |
| `classic.destination-is-issuer` | Destination is the issuer | testnet | `DESTINATION_IS_ISSUER` | can_receive | horizon-result success |
| `sac.recipient-g-no-trustline` | SAC transfer to a G without a trustline | testnet | `TRUSTLINE_MISSING` | cannot_receive | simulation 13 |
| `sac.recipient-g-unfunded` | SAC transfer to a non-existent G | testnet | `ACCOUNT_UNFUNDED` | cannot_receive | simulation 13 |
| `sac.recipient-deauthorised` | SAC transfer to a deauthorised recipient | testnet | `SAC_RECIPIENT_DEAUTHORIZED` | cannot_receive | simulation 11 |
| `sac.sender-deauthorised` | SAC transfer from a deauthorised sender | testnet | `SAC_SENDER_DEAUTHORIZED` | can_receive | simulation 11 |
| `sac.c-address-ready` | C address with an authorised SAC balance | testnet | none | can_receive | simulation ok |
| `sac.c-address-undeployed` | C address with no contract deployed | testnet | `CONTRACT_DESTINATION_MISSING` | cannot_receive | simulation ok |
| `sac.asset-sac-not-deployed` | Classic asset whose SAC is not deployed, C destination | testnet | `SAC_NOT_DEPLOYED` | cannot_receive | simulation none |
| `sac.c-address-needs-auth` | C address without a balance, issuer AUTH_REQUIRED | testnet | `SAC_BALANCE_NEEDS_AUTHORIZATION` | cannot_receive | simulation 11 |
| `sep41.ready` | Custom SEP-41 token, destination allowed | testnet | none | can_receive | simulation ok |
| `sep41.allowlist-excluded` | Token with OZ allowlist, destination not allowed | testnet | `TOKEN_ALLOWLIST_EXCLUDED` | cannot_receive | simulation contract-error |
| `sep57.address-frozen` | SEP-57 token, destination frozen | testnet | `TOKEN_ADDRESS_FROZEN` | cannot_receive | simulation contract-error |
| `sep57.paused` | SEP-57 token paused | testnet | `TOKEN_PAUSED` | cannot_receive | simulation contract-error |
| `sep8.regulated-asset` | SEP-8 regulated asset | mainnet | `REGULATED_ASSET_APPROVAL_REQUIRED` | undetermined | out-of-band approval server decides |
| `sender.insufficient-balance` | Sender cannot afford the amount | testnet | `SENDER_INSUFFICIENT_ASSET` | can_receive | horizon-result op_underfunded |

Required scenarios from the brief and their cases: missing trustline (`classic.trustline-missing`), unauthorised trustline (`classic.trustline-unauthorized`), maintain-liabilities-only (`classic.trustline-maintain-liabilities-only`), line full (`classic.line-full`, `classic.line-exact-fit`, `classic.line-full-by-buying-liabilities`), memo-required SEP-29 (`memo.required-no-memo`, `memo.required-memo-supplied`), muxed (`muxed.classic-ready`, `muxed.base-unfunded`), unfunded (`classic.unfunded-credit-asset`, `native.unfunded-*`), clawback-enabled (`classic.clawback-enabled`), SAC deauthorised sender vs recipient (`sac.recipient-deauthorised`, `sac.sender-deauthorised`), undeployed C-address (`sac.c-address-undeployed`), contract token with allowlist (`sep41.allowlist-excluded`).

### 8. Simulation and ledger facts (with trust level; re-verification tickets)

These are facts the case expectations and the SAC-related reason codes rest on. **Only SIM-1 (testnet), SIM-9 and SIM-14 were checked by the scaffold agent.** The rest are the discovery agent's own read-only runs on mainnet RPC `mainnet.sorobanrpc.com` v29.0.1 on 2026-10-31 (scripts in its scratchpad, not preserved) [S]. A mainnet re-run by the scaffold agent failed on a network error (`fetch failed`), so mainnet behaviour is untested here.

| ID | Fact | Trust | Evidence | Re-verify |
|---|---|---|---|---|
| SIM-1 | Classic `payment` operations cannot be simulated: RPC rejects them. There is no dry-run for classic payments in RPC or Horizon. | [P] testnet 2026-10-31 (scaffold agent: unsigned envelope with a payment op to `https://soroban-testnet.stellar.org` simulateTransaction returned `{"error":"transaction contains unsupported operation type: OperationTypePayment","latestLedger":0}`); [S] mainnet (discovery agent, same message) | own run; `screen_H_P054.md` section D | PFH-030 (mainnet read-only) |
| SIM-2 | SAC `transfer(from, to, 1)` to a funded G account **without a trustline** returns `Error(Contract, #13)` with data "trustline entry is missing for account". | [S] | `screen_H_P054.md` D | PFH-030 |
| SIM-3 | The same call to a **non-existent (unfunded) G account** also returns `Error(Contract, #13)`, same message. Simulation cannot tell "unfunded" from "missing trustline"; classic Horizon can (`op_no_destination` vs `op_no_trust`). | [S] | same | PFH-030 |
| SIM-4 | An `auth_required` asset (the note used BENJI, Franklin Templeton, SAC deployed) transferred to an **unauthorised recipient** returns `Error(Contract, #11)` "balance is deauthorized". | [S] | same | PFH-030, PFH-032 |
| SIM-5 | The same token with an **unauthorised sender** returns the identical `#11`: the code does not say whether sender or recipient is deauthorised. Attribution needs a per-party read (`authorized(addr)` or the trustline flags). | [S] | same | PFH-032 |
| SIM-6 | A **C address with nothing deployed** simulates OK (a real contract-data write; tokens would be stranded). Only a ledger-entry read of the contract instance detects it. | [S] | same | PFH-030 |
| SIM-7 | Muxed M destination simulates OK (the SAC accepts `MuxedAddress`); issuer-as-destination, the SAC itself, and `from == to` simulate OK; amount over the sender balance returns `#10` "resulting balance is not within the allowed range". | [S] | same | PFH-030 |
| SIM-8 | SAC read functions: `authorized(addr)` returns true/false for a G with a trustline, errors `#13` for an account with no trustline, and returns true for a random C; `balance(G without trustline)` errors `#13`. | [S] | same | PFH-030 |
| SIM-9 | SEP-57 v0.3.0 **removed** `can_transfer`/`can_create` ("Merge the compliance validation and state-update hooks... each token operation has a single hook... enforces policy by panicking... running after the operation's balance changes"), so the standard offers no read-only pre-check; readable pieces that remain: `is_frozen(user)`, `get_frozen_tokens(user)`, `identity_verifier()`, `compliance()`, `verify_identity(user)` (panics if unverified). | [P] SEP-57 v0.4.0 changelog and interface, read 2026-10-31 (`ecosystem/sep-0057.md`) | own read | PFH-033 |
| SIM-10 | SAC error enum (rs-soroban-env `contract_error.rs`): 2 OperationNotSupported, 3 AlreadyInitialized, 4 Unauthorized, 5 Authentication, 6 AccountMissing, 7 AccountIsNotClassic, 8 NegativeAmount, 9 Allowance, 10 Balance, 11 BalanceDeauthorized, 12 Overflow, 13 TrustlineMissing, 14 InsufficientAccountReserve, 15 TooManyAccountSubentries. Only about 4 to 5 apply to "can the destination receive". | [S] repo updated 2026-10-14 per note | `screen_H_P054.md` D | PFH-030 (re-read source at a pinned commit) |
| SIM-11 | SEP-41 v0.5.2 (Draft) defines no `can_transfer`, `can_receive`, `is_authorized` or error codes; a failed transfer fails with an arbitrary contract error. | [S] | `screen_H_P054.md` E | PFH-033 |
| SIM-12 | OpenZeppelin fungible extensions expose `allowed(account)` (allowlist) and `blocked(account)` (blocklist) as non-standard reads; no SEP covers them; `can_transfer` has 0 code-search hits in OZ stellar-contracts. | [S] | `screen_H_P054.md` E | PFH-033 |
| SIM-13 | Horizon operation result codes for classic payments: `op_no_destination` (-5), `op_no_trust` (-6), `op_not_authorized` (-7), `op_line_full` (-8). Four of StellaGate's testnet tx hashes were decoded to these by the discovery agent. | [S] | `screen_H_P054.md` A, D | PFH-022 |
| SIM-14 | SEP-29 memo requirement is the account data entry `config.memo_required`. | [P] `MEMO_REQUIRED_KEY` in stellagate `src/memo.ts` and stellar-preflight `src/chain.ts`; SEP-29 v0.5.0 Active (header read 2026-10-31) | own read | none |
| SIM-15 | A maintain-liabilities-only trustline cannot receive a payment; the resulting Horizon code is unconfirmed. | [U] | catalogue case `classic.trustline-maintain-liabilities-only` | PFH-031 |
| SIM-16 | Buying liabilities reduce trustline room (limit - balance - buying liabilities); all three libraries implement this (read from source) but the ledger behaviour at the boundary is unconfirmed. | [P] library source; [U] ledger | catalogue cases `classic.line-exact-fit`, `classic.line-full-by-buying-liabilities` | PFH-031 |

**Decision rules for the spikes**: PFH-030: if a SIM fact is reproduced on mainnet read-only, upgrade its tag to [P] with date and ledger; if it differs, correct the fact here, the case expectations and the affected mapping, and note the discovery note as superseded. PFH-031: whichever Horizon code testnet returns becomes the case's ground truth; if a "boundary" library behaviour disagrees with the ledger, it is a `contradicts_ground_truth` finding for that library. PFH-032: if per-party reads (`authorized(addr)` on both parties) attribute `#11` reliably, `SAC_SENDER_DEAUTHORIZED`/`SAC_RECIPIENT_DEAUTHORIZED` are derivable by the harness's own oracle and become expectations; otherwise they stay `SAC_DEAUTHORIZED_PARTY_UNKNOWN`.

### 9. DTC registered-wallet readiness scenario pack

#### 9.1 Principle

Requirements are data (docs/ARCHITECTURE.md principle 3). dtc-kit owns the requirement rows; this project **references** rows by id and never redefines them. At scaffold time dtc-kit's profile files exist (`projects/dtc-kit/packages/profile-spec/profiles/dtc-generic.json` and `dtc-stellar.json`, both version `2026-10-31`, read 2026-10-31 [P]); every Stellar row is `inferred` or `unknown`, and the profile disclaimer is: "DTC-shaped, not DTC-certified. Every Stellar row in this profile is inferred or unknown: DTCC has published no Stellar wallet, token or API requirements. Do not describe any output built on these rows as DTC-compatible." Every output of this section MUST carry that disclaimer (copied at export time, PFH-027).

#### 9.2 Scenarios

Definitions: `src/dtc/scenarios.ts` (`DTC_SCENARIOS`, 12; each has an append-only `sc` number used as `SC-NNN` in the pack). A scenario's status tag is the **weakest** status among its referenced rows (`scenarioStatusTag`), so a scenario resting on an `unknown` row is `@unknown` and is never presented as fact (G-DTCC).

| Scenario | Title | Tag | Rows (status) | Expected readiness |
|---|---|---|---|---|
| `dtc.ready-classic-wallet` | Participant G wallet with an authorised trustline is ready to receive | @inferred | token.transfer-only-to-registered-wallets (published); distribution_control.registration-two-step (inferred) | ready |
| `dtc.trustline-pending-authorisation` | Step 1 done (trustline), step 2 pending (DTC authorisation): not ready | @inferred | distribution_control.registration-two-step (inferred) | not-ready |
| `dtc.no-trustline` | Wallet has not created the trustline: not ready | @inferred | distribution_control.registration-two-step (inferred) | not-ready |
| `dtc.typed-address-does-not-exist` | DTC does not validate wallet addresses; a mistyped or unfunded address is caught here | @published | wallet.address-not-validated-by-dtc (published) | not-ready |
| `dtc.wallet-control-state-active` | Trustline deauthorised or maintain-liabilities-only (possible chill/lock mapping) | @unknown | wallet.control-state-semantics (inferred); authorities.chill-freeze-mechanism (unknown) | not-ready |
| `dtc.asset-without-auth-required` | Asset has no AUTH_REQUIRED: nothing enforces 'transferable only to Registered Wallets' | @unknown | token.transfer-only-to-registered-wallets (published); distribution_control.mechanism (unknown) | not-ready |
| `dtc.asset-without-clawback` | Asset has no clawback flag: cannot support the root override on the classic form | @unknown | authorities.dtc-override-root-wallet (published); authorities.force-transfer-mechanism (unknown) | not-ready |
| `dtc.fractional-amount` | Amount is not a whole number of tokens | @inferred | token.whole-tokens-only (inferred); token.whole-token-enforcement-stellar (inferred) | not-ready |
| `dtc.contract-address-wallet` | C address as Registered Wallet: whether DTC accepts it is unknown | @unknown | wallet.contract-address-registrable (unknown) | unknown |
| `dtc.muxed-subledger-wallet` | Muxed M address for a client sub-ledger wallet: registry fit is unknown | @unknown | wallet.account-model (published); wallet.stellar-address-binding (unknown) | unknown |
| `dtc.sep57-identity-unverified` | Contract-token form: identity verifier rejects the wallet | @unknown | token.form (unknown) | not-ready |
| `dtc.reserve-short` | Wallet lacks XLM reserve to add the trustline | @unknown | network.fee-payer (unknown) | not-ready |

The two-step registration (trustline, then DTC authorisation) is the profile's inference `distribution_control.registration-two-step`, tied to the classic-with-SAC token form, which DTCC has not chosen (`token.form` unknown).

#### 9.3 Evaluator

`evaluateDtcReadiness(input, snapshot, receiveVerdicts)` (PFH-026) returns `readiness` (`ready | not-ready | unknown`), `dtcReasons` and the receive verdicts it used. DTC-specific checks use the snapshot only: asset flags (`AUTH_REQUIRED`, `AUTH_CLAWBACK_ENABLED`), wallet address kind (G / M / C), whole-token amount (units divisible by 10^7 stroops for a 7-decimal classic asset), reserve headroom for a trustline, SEP-57 identity read where recorded. Readiness is `unknown` when the decisive row is `unknown` (wallet kind, chill mapping). `ready` requires: no blocking receive reasons from any applicable library that the scenario designates as reference, no DTC reasons, and no `unknown` decisive row.

#### 9.4 Scenario-pack export (the shared ScenarioPack format)

The format is owned by `packages/scenario-pack` (JSON Schema 2020-12, types and the id registry). The exporter (`src/export/scenario-pack.ts`) imports its types, and the exported pack must pass its checks with no exceptions.

Mapping (all tested): pack `packFormat "2"`, `packId "preflight-harness-dtc-wallet-readiness"`, `idPrefix "WR"`, `profile "dtc-stellar"`, `version` = date, disclaimer carried verbatim; scenario `id` `WR-NNN` from the append-only `sc` number in `DTC_SCENARIOS`; `area` from the shared enum; `tags` = exactly one trust tag equal to the weakest status among `requiresRows` (dtc-kit's own rule) plus the adapter/run tags (`@stellar-sac @stellar-sep57 @testnet @slow`); `requiresRows` = row ids; `onUnknown` = `run-and-label` when any row is `unknown`, else `skip`; `given`/`when`/`then` are human-readable strings (the contract's shape), with the machine-checkable expectations living in `DtcScenarioDef.expect` and in our evaluator; `status` = `catalogue` until dtc-kit's runner can call our evaluator, `ticket` = the implementing ticket (`PFH-NNN`).

**We do not define or run dtc-kit's runner.** Whether dtc-kit's `runPack` can execute a scenario that needs a different project's evaluator is dtc-kit's decision; until it can, our scenarios stay `catalogue`.

### 10. CLI

`pfh` (`node src/cli.ts`); table in `src/cli.ts` (`COMMANDS`) is normative for names and flags. Real today: `adapters`, `taxonomy`, `catalogue`. Exit codes: 0 ok; 1 findings (with `--fail-on-findings`) or failed validation; 2 usage; 3 network; 70 not implemented.

### 11. Error codes

`PFH_E_FIXTURE_INVALID`, `PFH_E_FIXTURE_PROVENANCE_MISSING`, `PFH_E_FIXTURE_SECRET`, `PFH_E_ADAPTER_UNAVAILABLE`, `PFH_E_ADAPTER_THREW`, `PFH_E_UNMAPPED_LIBRARY_CODE`, `PFH_E_CAPTURE_NETWORK`, `PFH_E_CAPTURE_WRITE_ATTEMPT`, `PFH_E_USAGE` (`src/errors.ts`).

### 12. Out of scope

A new receive-check library; batch/payout mode; remedy routing (SEP-61 Authline); calling SEP-8 approval servers; sender-side correctness (kept only for scope-separation tests); exchange knowledge bases for memo/muxed behaviour (not derivable from public state, `MUXED_ID_DROPPED_BY_RECEIVER` stays an out-of-band code); running dtc-kit's scenario runner; asserting any DTCC requirement as fact beyond `published` rows; mainnet writes; contacting library authors or SDF (G-OUTREACH): upstream issue texts go to `drafts/` (PFH-036).

## Architecture

Normative interfaces: [Specification](#specification-normative). Status 2026-10-31: scaffold; taxonomy, library mappings, catalogue, DTC scenario definitions, schemas and the `adapters`/`taxonomy`/`catalogue` commands are real; everything else is a typed stub that throws `NotImplemented("PFH-NNN")`.

### Position

`docs/ARCHITECTURE.md` places this project as a producer of DTC registered-wallet readiness scenarios for dtc-kit's conformance runner and as a consumer of the requirements profile (by row id) and the ScenarioPack format. It depends on no project's source; it references dtc-kit data by row id and (once published) by schema (ADR-0002).

### Modules

```
src/taxonomy/      codes.ts (70 ReasonCodes, REFINES, SAME_FACT), library-maps.ts (inventories + mappings)      real
src/types.ts       CaseInput, StateSnapshot, GroundTruth, ReceiveVerdict                                          real (types)
src/verdict/       derive.ts   reasons -> class                                                                  PFH-002
src/adapters/      types.ts, probe.ts, registry.ts                                                               real
                   stellar-preflight.ts, stellagate-core.ts, stellar-check.ts   (replay)                         PFH-010/011/012
                   map-*.ts    raw library output -> ReceiveVerdict (pure)                                       PFH-004/005/009
                   feed-*.ts   StateSnapshot -> the library's injection point                                   PFH-010/011/012
src/fixtures/      catalogue.ts (32 cases, real data), load.ts (PFH-003), capture.ts + seed/ (PFH-020/021)
src/report/        diff.ts (PFH-006), render.ts (PFH-007)
src/dtc/           scenarios.ts (12, real), readiness.ts (PFH-026)
src/export/        scenario-pack.ts (builder real; CLI export-pack PFH-027)
src/cli.ts         pfh
```

### Decisions

**D1. Replay over live.** The three libraries all accept injected state (read from source: `Chain`, `AccountSource`/`ContractSource`, `PaymentProvider`). The harness feeds identical recorded state to each, so differences are the libraries' logic, not network timing, and runs are offline and deterministic. Live mode exists for spot checks and is never mixed into headline numbers.

**D2. One neutral snapshot, three feeders.** `StateSnapshot` is not shaped like any library's input; each feeder translates it. Loss is explicit: stellagate-core's trustline type has one `authorized` boolean, so the feeder collapses maintain-liabilities into it and the report attributes the resulting gap to the library, not the harness.

**D3. The harness derives the verdict class; the library's own status is recorded.** Libraries disagree on severity vocabulary (READY/WARNING/BLOCKED, ok/warn/block, no_known_issues/issues_found/incomplete). Deriving from mapped reasons gives one comparable scale (SPEC 4.1). The informational mismatch finding exposes inconsistent libraries.

**D4. Superset taxonomy with refinement relations.** Libraries name facts at different granularity (maintain-liabilities vs not-authorised; party known vs unknown). `REFINES` and `SAME_FACT` let the comparison say "agree at fact level, one is more specific" instead of counting every naming difference as a disagreement.

**D5. Three kinds of finding: disagreement, gap, error.** Reporting that merges them hides what matters to a consumer: "libraries disagree" (investigate), "one is silent" (coverage), "one contradicts the ledger" (bug).

**D6. Evidence tiers.** Ground truth is Horizon operation results (classic) or recorded simulation outcomes (contract); where neither exists the case is `undetermined` or `@not-derivable`, and the report says so instead of picking a winner. The "undeployed C address" case shows why: simulation succeeds while funds would be stranded, so a library that reads the contract instance is right and simulation is not the oracle.

**D7. Scope separation.** Sender-side reasons are kept (they are part of what libraries say) but cannot change the receive class. A dedicated case (`sender.insufficient-balance`) and a `scope_leak` finding test this.

**D8. Unsafe code stays out of the install.** Two libraries are npm packages (devDependencies, pinned exact). Stellar-Preflight is not on npm and its package exports TypeScript source; it is fetched by a user-run script into a gitignored `.competitors/` directory with `--ignore-scripts`; `pfh adapters` and the inventory check read it as text; the adapter imports it only when explicitly selected. No agent executes it unprompted.

**D9. Requirements are data.** DTC scenarios reference dtc-kit profile rows by id and carry the weakest row status as their tag; nothing here states a DTCC requirement.

**D10. Pack contract mirrored, not imported.** dtc-kit published its ScenarioPack schema while this scaffold was being written; the exporter mirrors the shape in one module and the test validates against the owner's schema file when present. A contract change touches one module.

### Data flow

See SPEC section 1. Everything before the report is a pure function of (fixtures, library versions): `replay` -> `map` -> `derive` -> `buildDiffReport` -> `render`.

### Security and safety

No keys exist except throwaway testnet keys in memory during seeding. Network access is confined to `src/fixtures/capture.ts` and `live()` methods; tests stub `fetch` and assert on methods and URLs. The loader rejects secret-seed-shaped strings; lint does too.

### Extending

New library: add an inventory and a code map in `library-maps.ts`, a mapper, a feeder and an adapter class, a line in `registry.ts`, capabilities, and a PFH-001-style inventory check. No other file changes.

## Tasks

Rules: `docs/AGENT_GUIDE.md` (repo root `docs/`). Pick the lowest-numbered `TODO` whose dependencies are `DONE`; mark `IN-PROGRESS (date)`; finish with `DONE (date): note`. One task at a time. Gate blocks are recorded as `BLOCKED(<gate or reason>)`.
Estimates [E] are not measured. Commands run in this directory. `pnpm test` = `node --test test/*.test.ts`; `pnpm check` = typecheck + test + lint.

**The first five (PFH-001..PFH-005) have no dependencies and can start in parallel.** They are pure code over data that already exists in the scaffold (inventories, taxonomy, raw output types) and, once done, the mapping layer for two of the three libraries and the verdict derivation are real.

Safety reminders: read-only on mainnet; testnet writes only in PFH-021/022 with runtime-generated throwaway keys; never run code from `.competitors/` without the user having run `scripts/fetch-competitors.sh` themselves; no secrets in fixtures (G-SECRETS); no contact with library authors (G-OUTREACH).

---

### Wave 1: pure mapping and derivation (no network)

#### PFH-001: Library inventory completeness check
- Status: DONE (2026-11-08): scripts/check-inventory.ts + src/taxonomy/inventory-check.ts; all three inventories match (Stellar-Preflight read as text from the clone, 32 codes); mutation test fails as required. Deps: none. Size [E]: 0.5 day.
- Files: `scripts/check-inventory.ts`, `test/inventory.test.ts`.
- Question: does each recorded `LIBRARY_INVENTORY[...].codes` equal the codes actually present in the library at the pinned version?
- Method: for the two npm libraries, read the installed package (`node_modules/stellagate-core/dist/*.js` string literals for `code: "..."`; `node_modules/stellar-check/dist/types.d.ts` `DiagnosticCode`); for stellar-preflight, read `.competitors/Stellar-Preflight/packages/sdk/src/codes.ts` as **text** (do not import it); exit 1 with a diff if anything differs.
- Acceptance: `node scripts/check-inventory.ts` exits 0 for the two npm libraries today; with `.competitors/` absent it prints "stellar-preflight: skipped (not fetched)" and exits 0; a test mutates a copy of the inventory and expects exit 1.
- Test: `pnpm test`.

#### PFH-002: Verdict derivation and scope separation
- Status: DONE (2026-11-08): src/verdict/derive.ts; precedence, sender scope, info and statusAgreement tested (test/derive.test.ts). Deps: none. Size [E]: 0.5 day.
- Files: `src/verdict/derive.ts` (new), `test/derive.test.ts`.
- Acceptance: `deriveVerdict(reasons, error?)` implements SPEC 4.1 exactly; table test with every precedence combination (error > blocking > meta warning/blocking > warning > none); sender-scope reasons never change the class (including a sender-side `SENDER_INSUFFICIENT_ASSET` blocking beside a clean receive side); `info` never changes it; `statusAgreement(libraryStatus, class)` implements the informational mapping in SPEC 4.1.
- Test: `pnpm test`.

#### PFH-003: Fixture loader and validators
- Status: DONE (2026-11-08): loader, ajv validation, provenance and secret checks, `pfh fixtures validate`; negative cases are built in temp dirs inside test/load.test.ts rather than a committed test/fixtures-bad/. Deps: none. Size [E]: 1 day.
- Files: `src/fixtures/load.ts`, `test/load.test.ts`.
- Acceptance: `loadCaseDir`/`loadAllCases` implemented; JSON Schema validation (ajv, already a dev dependency) for case, state, ground truth, provenance; provenance required beside every state/truth file; `assertNoSecrets` on every file; the two synthetic fixtures load; negative fixtures under `test/fixtures-bad/` (missing provenance, seed-shaped string, wrong schema version, case id mismatch with directory name) each fail with the right `PFH_E_*` code; `node src/cli.ts fixtures validate --root fixtures/synthetic` exits 0.
- Test: `pnpm test`.

#### PFH-004: stellar-check output mapper
- Status: DONE (2026-11-08): src/adapters/map-stellar-check.ts, 7 tests. Deps: none. Size [E]: 1 day.
- Files: `src/adapters/map-stellar-check.ts` (new), `test/map-stellar-check.test.ts`.
- Acceptance: `mapStellarCheckReport(report, caseFile)` -> `ReceiveVerdict` (without calling the library): all 18 `DiagnosticCode`s map per `LIBRARY_CODE_MAP`; party `sender` diagnostics go to `senderSide`; `incomplete` status -> `unknown`; `coverage` entries with `unresolved` become `CHECK_SKIPPED` info; native vs credit decides `NATIVE_BALANCE_CAP` vs `TRUSTLINE_LIMIT_EXCEEDED`; timestamps (`observedAt`, `startedAt`, `finishedAt`) stripped from `raw`; unknown code -> `unmapped`. Tests use reports produced by calling `assessPayment` (exported by the installed library) on hand-built snapshots, so no network.
- Test: `pnpm test`.

#### PFH-005: stellagate-core output mapper
- Status: DONE (2026-11-08): src/adapters/map-stellagate.ts, 7 tests including both message-text disambiguations. Deps: none. Size [E]: 1 day.
- Files: `src/adapters/map-stellagate.ts` (new), `test/map-stellagate.test.ts`.
- Acceptance: `mapStellagateVerdict(verdict, caseFile)` -> `ReceiveVerdict`: the 25 codes map; the two disambiguations in SPEC 3.2 (`sac_balance_not_authorized`, `memo_required` directory vs on-chain) are driven by message text and tested with both messages; `destination_unfunded` severity warn vs block preserved; `Verdict.status` ok/warn/block recorded in `libraryStatus`; `contract_checks_skipped` -> `CHECK_SKIPPED`. Tests call the installed `check()` with injected in-memory `AccountSource`/`ContractSource` and `directory: null` (no network).
- Test: `pnpm test`.

### Wave 2: engine and adapters

#### PFH-009: stellar-preflight output mapper
- Status: DONE (2026-11-08): src/adapters/map-stellar-preflight.ts, tested on hand-built results (clone not imported). Deps: none. Size [E]: 1 day.
- Files: `src/adapters/map-stellar-preflight.ts` (new), `test/map-stellar-preflight.test.ts`.
- Acceptance: `mapPreflightResult(result, caseFile)` for all 32 codes; `TRANSFER_SIMULATION_FAILED` refined using a supplied recorded contract error code (11 -> `SAC_DEAUTHORIZED_PARTY_UNKNOWN`, 13 -> `SIM_ACCOUNT_OR_TRUSTLINE_MISSING`, 10 -> sender-side `SENDER_INSUFFICIENT_ASSET`, other -> `SIMULATION_TRANSFER_FAILED`); `READY/WARNING/BLOCKED` recorded in `libraryStatus`. Tests use hand-built `PreflightResult` objects typed locally (do not import the clone).
- Test: `pnpm test`.

#### PFH-006: Diff engine
- Status: DONE (2026-11-08): src/report/diff.ts; every finding kind, agreement levels, ground-truth handling, determinism tested. Deps: PFH-002. Size [E]: 2 days.
- Files: `src/report/diff.ts`, `test/diff.test.ts`.
- Acceptance: `isApplicable` and `buildDiffReport` per SPEC 6: agreement levels L0 to L3 using `REFINES` and `SAME_FACT`; all finding kinds; coverage-gap closure; applicability from capabilities; ground-truth contradiction not evaluated for `@not-derivable`; fixture-driven tests with hand-built verdict sets covering each finding kind at least once; output is deterministic (same input twice -> `JSON.stringify` equal) and independent of adapter order.
- Test: `pnpm test`.

#### PFH-007: Report renderers (markdown and JSON)
- Status: DONE (2026-11-08): src/report/render.ts, golden test/golden/report.md. Deps: PFH-006. Size [E]: 1 day.
- Files: `src/report/render.ts`, `test/render.test.ts`, `test/golden/report.md`.
- Acceptance: `renderMarkdown`/`renderJson` per SPEC 6.4; golden-file test on a fixed `DiffReport`; the markdown has the matrix, findings grouped by kind, per-case appendix, and a "not evaluated" section; synthetic cases are excluded from headline counts; `node src/cli.ts report --in <verdicts.json> --format both --out out/` writes both files; output has no emojis and no timestamps other than `generatedAt`.
- Test: `pnpm test`.

#### PFH-010: stellar-preflight adapter (replay)
- Status: IN-PROGRESS (2026-11-08): adapter, Chain feeder (src/adapters/feed-preflight.ts) and mapper written and unit-tested; opt-in gate PFH_ALLOW_COMPETITOR_CODE=1. NOT EXECUTED: clone present at the pinned commit, but `scripts/fetch-competitors.sh` failed in the agent session (npm registry ETIMEDOUT over IPv6) and the IPv4 retry was refused by the permission system. Owner runs `NODE_OPTIONS=--dns-result-order=ipv4first scripts/fetch-competitors.sh`, then `PFH_ALLOW_COMPETITOR_CODE=1 pnpm test` (the skipped test) to close this. Deps: PFH-009, PFH-003. Size [E]: 1.5 days. Note: needs `.competitors/Stellar-Preflight` — the **user** runs `scripts/fetch-competitors.sh` (it clones third-party code and installs with `--ignore-scripts`); an agent must not execute downloaded code on its own initiative.
- Files: `src/adapters/stellar-preflight.ts`, `src/adapters/feed-preflight.ts` (snapshot -> `Chain`), `test/preflight-adapter.test.ts` (skips with a clear message when `.competitors/` is absent).
- Acceptance: with the clone present, replay of both synthetic fixtures returns the expected codes; `Chain.call` serves recorded simulations and returns a clear error for unrecorded ones; the adapter never reaches the network (test replaces `fetch` with a function that throws); `pnpm test` stays green without the clone (skipped test reported, not failed).
- Test: `pnpm test`.

#### PFH-011: stellagate-core adapter (replay)
- Status: DONE (2026-11-08): src/adapters/stellagate-core.ts with in-memory sources from the snapshot; replays all 29 captured cases offline. Deps: PFH-005, PFH-003. Size [E]: 1.5 days.
- Files: `src/adapters/stellagate-core.ts`, `src/adapters/feed-stellagate.ts`.
- Acceptance: `AccountSource`/`ContractSource`/`FederationResolver` built from a snapshot; `directory: null` unless the snapshot has one; both synthetic fixtures replay to the expected codes; network blocked in the test (fetch stub throws); `check` is called with `network` matching the case (`public` for mainnet).
- Test: `pnpm test`.

#### PFH-012: stellar-check adapter (replay)
- Status: DONE (2026-11-08): src/adapters/stellar-check.ts with a Horizon-shaped fetch built from the snapshot (src/adapters/feed-horizon.ts); no network. Deps: PFH-004, PFH-003. Size [E]: 1.5 days.
- Files: `src/adapters/stellar-check.ts`, `src/adapters/feed-stellar-check.ts`.
- Acceptance: `PaymentProvider` built from a snapshot (Horizon-shaped account JSON including `is_authorized`, limits, liabilities, `subentry_count`, sponsorship counters, `data`); `getNetwork` from `networkParams`; muxed/contract/federation cases are `applicable:false` (not run); `referenceSender` used when the case has no sender; both synthetic fixtures replay to the expected codes; no network.
- Test: `pnpm test`.

#### PFH-013: Capability verification
- Status: IN-PROGRESS (2026-11-08): applicability per capability flag is tested (diff.test.ts isApplicable); per-flag demonstration fixtures for Stellar-Preflight wait on PFH-010 execution. Deps: PFH-010, PFH-011, PFH-012. Size [E]: 1 day.
- Files: `test/capabilities.test.ts`.
- Acceptance: for each adapter and each capability flag in `CAPS`, a synthetic fixture demonstrates the claim true or false (for example: stellagate cannot distinguish maintain-liabilities-only; preflight can; stellar-check refuses a C destination with `UNSUPPORTED_PAYMENT`); any flag found wrong is corrected in the adapter and in SPEC 5.2 in the same change.
- Test: `pnpm test`.

#### PFH-008: `pfh run`
- Status: DONE (2026-11-08): src/run.ts, `pfh run`, `pfh report [--check]`, --fail-on-findings, --allow-unmapped; test/render-run.test.ts. Deps: PFH-003, PFH-006, PFH-011 (any one adapter suffices to start; others register as they land). Size [E]: 1.5 days.
- Files: `src/run.ts` (new), `src/cli.ts`, `test/run.test.ts`.
- Acceptance: `node src/cli.ts run --adapters stellagate-core,stellar-check --cases synthetic.ready,synthetic.trustline-missing --fixtures fixtures/synthetic --out out/` writes `out/verdicts.json` (array of `ReceiveVerdict`, schema-valid) and `out/report.json`/`out/report.md`; unavailable adapter -> verdict with `error.kind: "adapter_unavailable"`, run continues; unmapped code fails the run unless `--allow-unmapped`; exit 1 with `--fail-on-findings` when any finding exists.
- Test: `pnpm test`.

#### PFH-014: Live mode
- Status: TODO (out of MVP: headline numbers must come from fixtures, SPEC 5.3; `pfh run --live` throws NotImplemented("PFH-014")). Deps: PFH-010, PFH-011, PFH-012. Size [E]: 1 day.
- Acceptance: `pfh run --live --network testnet` runs each adapter's `live()` read-only against public Horizon/RPC for a single case given as input; results are written under `out/live/` and never mixed into the replay report; rate-limit and timeout errors map to `PROVIDER_*` reasons; a test with a stubbed `fetch` proves no POST except RPC JSON-RPC `simulateTransaction`/`getLedgerEntries` (which are POST by design) and that nothing is signed.
- Test: `pnpm test`.

### Wave 3: capture (network)

#### PFH-020: Read-only snapshot capture
- Status: DONE (2026-11-08): src/fixtures/capture.ts with a Horizon GET + RPC read allow-list (guard test); used for all 29 recorded cases. Deps: PFH-003. Size [E]: 2 days.
- Files: `src/fixtures/capture.ts`, `scripts/capture.ts`, `test/capture.test.ts` (stubbed `fetch`).
- Acceptance: `captureSnapshot` produces a schema-valid `StateSnapshot` from Horizon and RPC for a list of accounts, contracts, SAC holders and simulation requests; simulation uses an **unsigned** envelope; `provenance.json` records URLs, versions, ledger; the function refuses non-GET Horizon calls and any RPC method outside `getLatestLedger`, `getLedgerEntries`, `simulateTransaction`, `getHealth` (`PFH_E_CAPTURE_NETWORK`); `node scripts/capture.ts --network testnet --accounts <G...>` writes a snapshot for an existing public testnet account (manual check, network).
- Test: `pnpm test` (stubbed); manual run noted in the DONE line.

#### PFH-021: Seed testnet cases
- Status: IN-PROGRESS (2026-11-08): src/fixtures/seed.ts + scripts/seed-testnet.ts seeded 29 cases on testnet with Keypair.random() keys (record: fixtures/seed-runs/2026-11-08.json). Remaining: sep41.ready, sep41.allowlist-excluded, sep57.address-frozen, sep57.paused (need a licence-checked token WASM, G-LICENCE). Deps: PFH-020. Size [E]: 3 days.
- Files: `src/fixtures/seed/*.ts` (one module per recipe family), `scripts/capture.ts --seed-testnet`.
- Acceptance: for each of the 31 `seed-testnet` catalogue entries the recipe creates the state on **testnet only** with `Keypair.random()` keys (never written to disk or logged; test greps the output directory for seed-shaped strings), funds via Friendbot, then captures state and writes `fixtures/cases/<id>/{case.json,state.json,*.provenance.json}`; `seedTestnetCase` throws `PFH_E_CAPTURE_WRITE_ATTEMPT` for any non-testnet passphrase (test); idempotent for a given run directory; token contracts for the SEP-41, allowlist and SEP-57 cases come from a pinned, licence-checked source (OZ stellar-contracts examples are MIT; copying needs `docs/THIRD_PARTY.md` and `NOTICE` entries first, G-LICENCE) or are built from `soroban-examples` (record licence).
- Test: `pnpm test`; `node scripts/capture.ts --seed-testnet --case classic.trustline-missing` (network, writes testnet).

#### PFH-022: Ground truth on testnet
- Status: DONE (2026-11-08) for captured cases: 18 Horizon payment results with tx hashes, 7 recorded simulations, 4 without ledger-derivable truth; maintain-liabilities-only settled as op_not_authorized. Deps: PFH-021. Size [E]: 2 days.
- Acceptance: for classic cases a single payment is submitted from the seeded sender and the operation result code recorded in `truth.json` with `txHash`; for SAC/SEP-41 cases the recorded `simulateTransaction` outcome is the truth; results that differ from the catalogue's `truth.expectedValue` are listed in the DONE line and the catalogue updated; resolves SIM-13.
- Test: `pnpm test` (fixtures load and validate).

#### PFH-023: Mainnet read-only cases
- Status: TODO (out of MVP; mainnet read-only cases incl. sep8.regulated-asset). Deps: PFH-020. Size [E]: 1.5 days.
- Acceptance: for `sep8.regulated-asset` (discover a regulated asset by reading `stellar.toml`, no approval-server call), `memo.required-*` equivalents on mainnet (accounts with `config.memo_required` found by a bounded Horizon data-entry search or a known exchange list) and `sac.*` cases on real mainnet assets with `@mainnet-readonly`, fixtures captured with GET and unsigned simulation only; no mainnet write path exists in the code (test asserts the HTTP method allow-list); addresses used are public institutional accounts, not individuals' (check before committing; no private data).
- Test: `pnpm test`.

#### PFH-024: First differential run and findings document
- Status: IN-PROGRESS (2026-11-08): docs/FINDINGS-2026-11-08.md generated by `pnpm report` over 29 testnet cases with two of three libraries; complete once PFH-010 executes and PFH-023 lands. Deps: PFH-008, PFH-010, PFH-011, PFH-012, PFH-021, PFH-022, PFH-023. Size [E]: 1.5 days.
- Output: `docs/FINDINGS-<date>.md` generated by `pfh report`, plus a hand-written summary of the three biggest disagreements with evidence tags; also the first real answer to the discovery note's cheapest-first-deliverable claim ("publish a disagreement table").
- Acceptance: report covers all captured cases; each finding links case id, libraries, versions/commits; no claim of library quality beyond the evidence; numbers are produced by the tool.
- Test: `node src/cli.ts run --out out/ && node src/cli.ts report --check out/verdicts.json`.

#### PFH-025: Drift check
- Status: TODO (post-MVP). Deps: PFH-020. Size [E]: 1 day.
- Acceptance: `pfh fixtures recapture --case <id> --diff` re-captures read-only state and prints a structural diff against the stored snapshot; testnet resets are detected (accounts vanished) and reported as "fixture stale", not as a library finding.
- Test: `pnpm test` (stubbed).

### Wave 4: DTC readiness pack

#### PFH-026: DTC readiness evaluator
- Status: DONE (2026-11-08): src/dtc/readiness.ts + src/dtc/run.ts, `pfh dtc run`; 11 of 12 scenarios evaluated on recorded fixtures (SC-011 needs sep57.address-frozen). Deps: PFH-003, PFH-002. Size [E]: 2 days. Update 2026-12-03: all 12 evaluated; WR-011 now rests on the sep57.identity-unverified capture.
- Files: `src/dtc/readiness.ts`, `test/readiness.test.ts`.
- Acceptance: `evaluateDtcReadiness` implements SPEC 9.3; all 12 `DTC_SCENARIOS` produce their expected `readiness` and `dtcReasons` on synthetic snapshots built for them (a helper builds them; real captures replace them when available); `unknown` is returned whenever the decisive requirement row is `unknown`; output always carries the dtc-stellar disclaimer text; `node src/cli.ts dtc run --out out/` writes a JSON result.
- Test: `pnpm test`.

#### PFH-027: Scenario-pack exporter (CLI, drift guard, golden pack)
- Status: DONE (2026-11-08): `pfh export-pack`, golden fixtures/packs/preflight-harness-dtc-wallet-readiness.pack.json with staleness test; validates against dtc-kit schema. Deps: PFH-026. Size [E]: 0.5 day.
- Files: `src/export/scenario-pack.ts`, `src/cli.ts`, `test/scenario-pack.test.ts`, `fixtures/packs/preflight-harness-dtc-wallet-readiness.pack.json` (golden).
- Acceptance: `node src/cli.ts export-pack --out out/x.pack.json` writes the pack; a test fails if the golden file is stale (`pnpm export-pack` regenerates, like dtc-kit's); the pack validates against dtc-kit's schema (`DTC_KIT_SCENARIO_PACK_SCHEMA` or the sibling path) except the known `ticket` pattern, which the test asserts is the only error; the disclaimer is verbatim from the profile (PFH-029 checks); no runner code in this repository.
- Test: `pnpm test`.

#### PFH-028: Align `ticket` with the ScenarioPack contract
- Status: DONE (2026-11-08): dtc-kit widened the pattern to ^[A-Z]{3}-[0-9]{3}$; the pack validates with 0 errors (scripts/demo-data.ts records the check). RISKS R9 updated. Deps: PFH-027. Size [E]: 0.25 day.
- Unblock: dtc-kit widens the pattern (user decision or dtc-kit agent via a cross-project request); then change the `ticket` value emitted by the exporter if needed and flip the known-mismatch assertion in the test to "no errors". Fallback if dtc-kit refuses: map to a DTC ticket id assigned by dtc-kit for each scenario.

#### PFH-029: Validate scenario requirement refs against dtc-kit profiles
- Status: TODO (`pfh dtc check-refs` not implemented; scenario rows are checked against the dtc-kit profile only by the weakest-status test). Deps: PFH-026. Size [E]: 0.5 day.
- Acceptance: `pfh dtc check-refs --profile-dir <dir containing dtc-generic.json and dtc-stellar.json>` (path passed in, no hard-coded relative path into another project) verifies every `requirementRefs` row id exists and the recorded `status` equals the profile's; prints mismatches; exit 1 on any. A unit test uses a copied fixture of the two profile files (public data, copied with their version string) — or skips with a message if absent.
- Test: `pnpm test`.

### Wave 5: spikes

#### PFH-030: SPIKE: re-verify the simulation facts (SIM-1 to SIM-8, SIM-10)
- Status: TODO. Deps: PFH-020. Size [E]: 1.5 days.
- Question: are the discovery agent's mainnet simulation results reproducible, and do they hold on testnet?
- Method: read-only. Mainnet RPC (a provider URL the user supplies if the public one is unreachable): build unsigned SAC `transfer` envelopes for the nine destination cases; read-only `getLedgerEntries` and SAC `authorized`/`balance` calls via simulation; record JSON responses under `fixtures/spikes/sim/` with provenance. Re-read `contract_error.rs` at a pinned `rs-soroban-env` commit.
- Decision rule: each SIM row gets its tag upgraded to [P] with date and ledger if reproduced; if not, correct SPEC 8, case expectations and mappings; if mainnet and testnet differ, record both.
- Acceptance: SPEC 8 table updated with the new tags and dates; fixtures validate.
- Test: `pnpm test`.

#### PFH-031: SPIKE: classic ledger result codes (maintain-liabilities, buying liabilities, native minimum)
- Status: IN-PROGRESS (2026-11-08): testnet payments settled two of three: maintain-liabilities-only -> op_not_authorized (tx 43c115011dcc..., ledger 5,622,290), line full by buying liabilities -> op_line_full (tx d886ad08ab..., ledger 5,622,281) [P]. Remaining: createAccount below the minimum balance was not submitted. Until it is, the expectations of `native.unfunded-create-required` ([I]) and `native.unfunded-below-minimum` ([U]) are unverified, and the report shows them as `differs_from_expected` findings with those tags, never as library errors (post-audit fix). Deps: PFH-021. Size [E]: 1 day.
- Question: SIM-15, SIM-16 and the native createAccount minimum (`native.unfunded-below-minimum`): what does the ledger return?
- Method: testnet, throwaway keys: submit the payments; record Horizon operation results and the base reserve at the time.
- Decision rule: observed codes become ground truth; any library that disagrees gets a `contradicts_ground_truth` finding; if the minimum is not a fixed 1 XLM, the Preflight mapping `AMOUNT_BELOW_ACCOUNT_MINIMUM` notes the source of its constant.
- Acceptance: SPEC 8 rows SIM-15/16 updated; catalogue `truth.expectedValue` corrected.

#### PFH-032: SPIKE: attributing SAC error #11 to sender or recipient
- Status: TODO. Deps: PFH-030. Size [E]: 1 day.
- Question: can a harness oracle tell which party is deauthorised from per-party reads (`authorized(addr)` and trustline flags) taken at the same ledger as the failed simulation?
- Decision rule: if yes for classic-backed SACs, add an oracle function `attributeDeauthorization(snapshot, call)` used by `evaluateDtcReadiness` and by the case expectations; if reads can race the simulation (non-atomic), document the window and leave `SAC_DEAUTHORIZED_PARTY_UNKNOWN`.
- Acceptance: results in SPEC 8 SIM-5; test fixtures for both directions.

#### PFH-033: SPIKE: SEP-57 and OZ allowlist reads versus simulation outcome
- Status: DONE for SEP-57 (2026-12-03, kit M13): on the OZ rwa demo token `paused()`, `is_frozen(dest)` and `verify_identity(dest)` predict the recorded simulation (#1000, #302, #304). The OZ allowlist half is TODO. Deps: PFH-021. Size [E]: 1.5 days.
- Question (SIM-9, SIM-11, SIM-12): for an OZ rwa token (deployed on testnet) and an OZ allowlist token, which of `is_frozen`, `allowed`, `blocked`, `verify_identity`, pause state predicts the simulation result, and which contract error codes appear?
- Decision rule: reads that predict the outcome become derivation rules for `TOKEN_ADDRESS_FROZEN`, `TOKEN_ALLOWLIST_EXCLUDED`, `TOKEN_PAUSED`, `TOKEN_IDENTITY_UNVERIFIED`; anything only visible by simulation stays `SIMULATION_TRANSFER_FAILED` with the error code recorded.
- Acceptance: SPEC 8 and `REASON_CODES[...].derivation` updated.

#### PFH-034: SPIKE: SEP-8 regulated-asset discovery without calling the approval server
- Status: PARTLY DONE (2026-12-03): `src/sep8/discover.ts` and `pfh sep8` report what the issuer account and `stellar.toml` say (GET only). No fixture: a scan of the 1200 top-rated mainnet assets found `regulated = true` only on domains imitating well-known firm names, and SDF's test server no longer resolves. Deps: PFH-020. Size [E]: 0.5 day.
- Question: what can be reported about a SEP-8 asset from `stellar.toml` and the issuer account flags alone?
- Decision rule: if only "this asset is regulated and has an approval server" can be said, `REGULATED_ASSET_APPROVAL_REQUIRED` stays `out-of-band` and cases are `undetermined`.
- Acceptance: `sep8.regulated-asset` fixture captured read-only; SPEC 9/8 updated; no POST made.

### Wave 6: finishing

#### PFH-035: Disagreement minimiser
- Status: TODO. Deps: PFH-006, PFH-008. Size [E]: 1.5 days.
- Acceptance: given a finding, `pfh minimise --case <id> --finding <n>` removes snapshot entries (unrelated accounts, trustlines, reads) while the finding persists and writes the smallest snapshot to `out/min/`; property: the minimised snapshot still reproduces the finding when replayed (test).

#### PFH-036: Drafts of upstream issue texts
- Status: TODO. Deps: PFH-024. Size [E]: 0.5 day.
- Output: `drafts/<library>-<finding>.md` for each finding that is a probable bug, with reproduction (minimised snapshot), versions/commits and evidence tags. **Drafts only; nothing is posted** (G-OUTREACH); the user decides.
- Acceptance: files exist; each contains a runnable reproduction command.

---

### Cross-project requests

- dtc-kit's ScenarioPack schema (`projects/dtc-kit/packages/conformance/schema/scenario-pack.schema.json`) requires `ticket` to match `^DTC-[0-9]{3}$`. Request: widen to `^[A-Z]{3}-[0-9]{3}$` (or document how other projects obtain DTC ticket ids) so packs from preflight-harness and token-invariants validate (SPEC 9.4, PFH-028).
- Also for dtc-kit: confirm that `SC-NNN` ids need only be unique within a pack (ours use SC-001..SC-012 in a different pack), and whether the runner can execute scenarios whose evaluator lives in another project or should keep them `catalogue`.
- `docs/SOURCES.md` says the receive-check libraries' licence is "check each": MIT (Stellar-Preflight), Apache-2.0 (stellagate-core, stellar-check), verified 2026-10-31.
- `docs/ROADMAP.md` Phase 0 says "install and run the three existing libraries against a shared fixture set": Stellar-Preflight is not installable from npm; see SPEC 0.1.
- `docs/ARCHITECTURE.md` dependency graph lists `requirements-profile.schema.json` as consumed by preflight-harness; this project references profile rows by id only (SPEC 9.1).

## Testing

Runner: `node --test test/*.test.ts` (Node 24 type stripping). Commands: `pnpm typecheck`, `pnpm test`, `pnpm lint`, `pnpm check`. Network tests need `PFH_NETWORK=1` and are never part of the default run.

### Layers

| Layer | Technique | Ticket |
|---|---|---|
| Taxonomy consistency | every library code mapped; every mapping target is a ReasonCode; inventory sizes (32/25/18) | smoke test today; PFH-001 against the library sources |
| Mappers | call the real library functions on hand-built, in-memory inputs, map the output, assert codes/severities/party | PFH-004/005/009 |
| Verdict derivation | precedence table | PFH-002 |
| Diff engine | hand-built verdict sets for every finding kind; determinism and order independence | PFH-006 |
| Renderers | golden files | PFH-007 |
| Adapters | replay synthetic fixtures with `fetch` replaced by a function that throws | PFH-010..012 |
| Capture | stubbed `fetch`; method/URL allow-list; secret scan of output directories | PFH-020/021/023 |
| Scenario pack | schema validation, tag rules, disclaimer present | PFH-027 |
| Differential run | real fixtures through all adapters | PFH-024 |

### Fixtures

- **Captured** (`fixtures/cases/<caseId>/`): by script only (`scripts/capture.ts`). Each file has `<name>.provenance.json` (script and commit, URLs, versions, ledger, time, `containsSecrets:false`). Mainnet: GET and unsigned `simulateTransaction` only. Testnet: PFH-021/022 may write with throwaway keys generated at runtime.
- **Synthetic** (`fixtures/synthetic/`): generated by `scripts/make-synthetic-fixtures.ts` for unit tests of loader, schemas, mappers and adapters. Provenance kind `synthetic`; they never appear in headline report numbers and never count as ground truth.
- **Spike outputs** (`fixtures/spikes/...`): raw RPC/Horizon responses with provenance for PFH-030..034.
- Addresses in fixtures are public. Synthetic strkeys come from fixed byte patterns: no private key is known. No seed or mnemonic may appear anywhere; the loader and `pnpm lint` reject seed-shaped strings.

### How to capture a new fixture

1. Add or edit the entry in `src/fixtures/catalogue.ts` (id, tags, recipe, expected codes, truth kind, tagged rationale).
2. Read-only capture of an existing public account: `node scripts/capture.ts --network testnet --accounts G...` (PFH-020).
3. Testnet seeding of a catalogue case: `node scripts/capture.ts --seed-testnet --case <caseId>` (PFH-021). It generates keys in memory, funds with Friendbot, builds the state, captures it. Check `git status` shows only `fixtures/cases/<caseId>/*`.
4. Ground truth: `--truth` submits one testnet payment (classic) and records the operation result (PFH-022). Never on mainnet.
5. `pnpm lint && pnpm test`.

### Determinism rules

Adapters strip timestamps and durations from `raw`; stellar-check's `observedAt/startedAt/finishedAt` are removed before comparison; the report's `generatedAt` is the only clock read and is excluded from `--check`. Tests never depend on library network defaults: they pass explicit sources/providers/chains.

### What the tests must not do

Contact mainnet with anything but GET/simulate; sign or submit on mainnet; call a SEP-8 approval server; execute code from `.competitors/` unless the test is explicitly the Stellar-Preflight adapter test and the directory exists (it skips otherwise).

### Coverage expectation

No numeric target. Required: each `LIBRARY_CODE_MAP` entry has at least one mapper test; each finding kind has a diff test; each catalogue case has a fixture or an explicit "not captured" line in the report.

## Risks

Gates: [`docs/GATES.md`](../GATES.md). Status date 2026-10-31. Likelihood (L) and impact (I) are judgements [I].

### Gates that apply

| Gate | Where it bites here |
|---|---|
| G-SECRETS | Testnet seeding generates throwaway keys in memory only; loader and lint reject seed-shaped strings; no key in any fixture or log. |
| G-VALUE (closed) | No mainnet writes of any kind; mainnet capture is GET + unsigned simulation. |
| G-DTCC | DTC scenarios rest on dtc-kit rows that are `published`, `inferred` or `unknown`; each scenario carries the weakest tag; every output carries the profile disclaimer; never "DTC-compatible". |
| G-LICENCE | Libraries are MIT/Apache-2.0; nothing copied. The demo SEP-41 token in Stellar-Preflight (`contracts/demo-token`) and OZ example contracts needed for PFH-021 are copied only after a `THIRD_PARTY.md` and `NOTICE` entry, or rebuilt from public examples. |
| G-NOVELTY | PRIOR-ART records the search and its gaps; no "first" claims. |
| G-OUTREACH | No contact with the three library authors, SDF or dtc-kit's owners; issue texts are drafts only. |
| G-LEGAL | Sanctions screening, custody and relayers are not touched; the harness checks no person. Public institutional accounts only in mainnet fixtures. |
| G-CRYPTO, G-ZK | Not touched. |

### Risk register

| ID | Risk | L | I | Mitigation |
|---|---|---|---|---|
| R1 | The libraries are 3 to 8 weeks old, 0 stars, one-shot pushes; they may change, break or vanish, invalidating the baseline. | high | med | Pin versions/commits; inventory check (PFH-001); fixtures and taxonomy stay valid as a conformance set. |
| R2 | Stellar-Preflight is not installable from npm; the harness runs with two of three libraries until the user fetches it. | certain | low | Documented install script with `--ignore-scripts`; adapters report unavailable instead of failing the run. |
| R3 | Running third-party code (supply chain). | low | high | User-run fetch; `.competitors/` gitignored; `--ignore-scripts`; adapters import only when selected; mappers and inventory checks read text. |
| R4 | The harness's mapping decisions [I] bias results (for example collapsing codes). | med | med | Mapping table is data with notes and tests; reports show library codes verbatim beside canonical codes; `REFINES` is explicit; a reviewer can change one line. |
| R5 | Discovery-note simulation facts (SIM-2 to SIM-8, SIM-10) are first-hand by another agent and unpreserved; case expectations rest on them. | med | med | Tagged [S]; spikes PFH-030..032; expectations marked and corrected on evidence. SIM-1 was reproduced on testnet; mainnet reproduction failed on the network. |
| R6 | Ground truth is thin: many cases have no Horizon result or are `undetermined`/out-of-band. | high | med | Report says so; `@not-derivable` cases excluded from contradiction checks; PFH-022 captures what is capturable. |
| R7 | Testnet fixtures go stale on network reset; Friendbot/RPC rate limits. | med | low | Fixtures are dated snapshots; PFH-025 detects staleness; seeding is scripted and repeatable. |
| R8 | Non-atomic reads (Horizon vs RPC) produce racy snapshots. | med | low | `readsAreAtomic:false` in provenance; seeded testnet states are quiescent; mainnet cases use accounts whose state is stable (institutional, rarely changing). |
| R9 | dtc-kit's `ScenarioPack` contract may change or constrain us (the `ticket` mismatch of 2026-10-31 was resolved when dtc-kit widened the pattern to `^[A-Z]{3}-[0-9]{3}$`; the pack validates with 0 errors as of 2026-11-08 [P]). | med | med | Exporter mirrors the shape in one module; test validates against the owner's schema; PFH-028 done; no runner defined here. |
| R10 | Readers treat the DTC pack as DTCC conformance. | med | high | Weakest-status tags, disclaimer in every output, README banner, G-DTCC. |
| R11 | SDF ships `preflightPayment` (Q4 milestone) and the libraries' relevance drops. | med | med | Add it as a fourth adapter; the harness gets more useful; fixtures remain. |
| R12 | Demand is unclear: who consumes a differential report? Plausible readers are the library authors, SDF DevRel (the #1601 thread), wallet teams and dtc-kit; none was consulted. | med | med | Cheap first deliverable (the disagreement table) tests interest before M5; outreach is the user's decision (G-OUTREACH). |
| R13 | Mainnet fixtures expose individuals' accounts. | low | med | Institutional/known-exchange/issuer accounts only; review before commit (PFH-023). |
| R14 | Mainnet RPC unreachable or rate-limited (the public mainnet endpoint failed for the scaffold agent). | med | low | Provider URL is a parameter; no bypass attempts; record blocks in SOURCES. |
| R15 | Severity vocabulary mismatch makes derived classes look like findings against libraries that are internally consistent. | med | low | Derived class is the harness's scale (SPEC 4.1); `libraryStatus` is shown beside it; the informational mismatch finding is separate from disagreements. |

### Open questions for the user

1. Run `scripts/fetch-competitors.sh` now (clones third-party code into `.competitors/`), or start with the two npm libraries only?
2. Is a disagreement table useful to you before M5, as the first thing shown to SDF DevRel or the library authors (user outreach), or should it stay internal?
3. dtc-kit: will it widen the `ticket` pattern (PFH-028), or assign DTC ticket ids to scenarios produced by other projects?
4. Mainnet RPC provider URL to use for read-only captures (the public endpoint failed here).
5. Which testnet cases matter most if time is short (suggestion: the cases listed under SPEC section 7, "Required scenarios")?

### What would make us stop

- SDF ships `preflightPayment` with SAC/contract-token support and all three libraries are abandoned: keep the fixtures and taxonomy, stop new adapter work.
- The libraries agree on every captured case (then the harness has nothing to report; keep the pack).
- dtc-kit's ScenarioPack contract cannot express readiness checks (its `given/when/then` are prose strings): negotiate the contract rather than bending ours.
- A request to run the harness against anything that needs a signature on mainnet: that violates G-VALUE; stop.

## Prior art

Searched 2026-10-31 (G-NOVELTY). Method: `npm view` for package names and versions; GitHub API metadata; shallow clones read as text (never executed) for the three libraries; installed the two npm packages here and loaded them; GitHub issue states via `gh api`; GitHub repository search (queries below; the connection dropped after four queries). The discovery note (`screen_H_P054.md`) is the base; where I re-checked something it is marked. **Nothing here supports "first", "novel" or "nobody has built"**; see section 4 for what was not searched.

### 1. Libraries (receive checks)

| Library | Repo / package | Facts re-checked 2026-10-31 [P] | Covers | Misses (from source) |
|---|---|---|---|---|
| Stellar-Preflight | https://github.com/salkimos/Stellar-Preflight | created 2026-10-08, last push 2026-10-08, 9 commits, 0 stars, MIT, commit `4599d9c77c66`. **Not on npm** (`@stellar-preflight/sdk`, `stellar-preflight`: 404). `packages/sdk` private 0.0.0, exports `./src/index.ts`. Monorepo with sdk, CLI, REST API, web demo, a demo SEP-41 token contract. | 32 codes (`packages/sdk/src/codes.ts`): input, unfunded (incl. createAccount minimum), memo, trustline missing / not authorised / maintain-liabilities-only / limit, clawback and revocable flags, issuer-is-destination, muxed, C-address existence, SAC deployed, SAC balance authorisation, SEP-41 token reads and transfer simulation with contract-error naming. Injectable `Chain`. | SEP-8, SEP-57/allowlist typed reads (generic simulation failure), batch, federation, directory memo list |
| stellagate-core | npm `stellagate-core` 0.1.1 (modified 2026-10-12); https://github.com/StellaGate/stellagate | created 2026-10-03, last push 2026-10-19, 30 commits, 0 stars, Apache-2.0, git HEAD `5cdd7cd6ce95`. Installs and loads here. | 25 codes: SEP-29 memo (+ StellarExpert directory), unfunded, trustline missing / not authorised / limit, SAC deployed, SAC balance authorisation, contract missing, contract-sender memo rules, muxed-from-contract, federation (SEP-2), directory flags. Injectable sources. | maintain-liabilities-only (single `authorized` boolean), clawback flags, SEP-41 non-SAC tokens, SAC transfer simulation, SEP-8/57; directory dependency is a closed third-party API |
| stellar-check | npm `stellar-check` 0.1.1 (modified 2026-09-06); https://github.com/GautamBytes/stellar-check | created 2026-09-06, last push 2026-09-07, 7 commits, 0 stars, Apache-2.0, git `f29a88998378`. Installs and loads here. | 18 codes, per-check `coverage`, `observation.atomic: false`, exact seven-decimal arithmetic, reserve and liabilities math, 121 tests (its docs), four live testnet scenarios; `PaymentProvider` injectable. Classic payments only. | muxed, C address, SAC, SEP-41, federation, memo identity; maintain-liabilities not distinguished |
| stellar-send-guard | https://github.com/Eldren-cmd/stellar-send-guard | created and last pushed 2026-08-27, MIT, 0 stars (metadata re-checked) | G-address only (per note [S]) | not read by me |
| stellar-address-kit | https://github.com/Boxkit-Labs/stellar-address-kit (npm 1.0.1) | created 2026-02-17, pushed 2026-10-23, MIT, 13 stars (metadata re-checked) | address parsing and deposit routing (per note [S]) | not a receivability check |
| rail402 `@rail402.dev/stellar` 0.5.1, portcullis-client | | per note [S], not re-checked | x402 diagnosis; SEP-8 client | out of scope |

Corrections to the discovery note, from source: the note says Stellar-Preflight has "about 31" codes; source has 32. It says StellaGate has "~21 codes read from the published dist"; source has 22 literals plus three dynamic `destination_*` values (25). The note's StellaGate "closed directory dependency" is confirmed (`stellarExpertDirectory` in `src/sources.ts`).

### 2. SDF and upstream (absorb risk)

- js-stellar-sdk #1624 "Money Movement Epic", #1601 "Payment preflight and reserve math", #1607 "Destination resolver for muxed, memo, and federated addresses": **all open, milestone Q4, last updated 2026-10-05, 1 comment each** [P: `gh api repos/stellar/js-stellar-sdk/issues/N`, 2026-10-31]. The installed `@stellar/stellar-sdk` 17.4.0 declarations contain no `preflightPayment` or `minimumBalance` [P: grep over `*.d.ts`, 2026-10-31]. The note's reading that #1601's v1 is classic-only with SAC/Soroban as a follow-up [S] was not re-fetched.
- SEP-41 and SEP-57 have no read-only receive hook: SEP-57 v0.3.0 removed `can_transfer`/`can_create` [P: `sep-0057.md` changelog, read 2026-10-31]; SEP-41 [S].
- SEP-61 Authline (remedy for missing/unauthorised trustlines), SEP-8, SEP-29 (Active 0.5.0 [P: header]) as context [S].
- Wallets (Freighter, SDP) do ad-hoc checks, closed to reuse [S from note; not re-checked].

### 3. Searches run

GitHub repository search, `created:>=2026-01-01`: "stellar preflight payment" 0; "stellar trustline check" 1 (`mpprouter/stellar-agent-wallet-skill`, an agent wallet skill, not read); "stellar destination check memo" 1 (StellaGate); the next three queries ("stellar can receive asset", "stellar payment readiness", "soroban sac holdability") failed with a network error and were **not** completed. The discovery note recorded wider search coverage (repo search with six formulations, readme-scoped search, nine npm queries, crates.io) as of the same day [S].

### 4. Not searched / not verified

Closed-source wallet send flows; Blockaid and custody vendors' destination validation; npm and crates.io beyond the names above; non-GitHub hosts; whether any of the three libraries has dependents; the quality or authorship of the repos (one-week-old, 0 stars, possibly AI-assisted one-shots per the note [S]); StellaGate's 107/14 SEP-29 survey; the SEP-8 portcullis server; behaviour of any library on mainnet (I ran none of them; the harness's job).

### 5. Verdict

The discovery note's verdict stands: **receive-check libraries are COVERED at v0 level (three compared here, two more in the note) and SDF has the feature queued**; the unoccupied slices are contract-token readiness as typed reasons, a real-network differential suite and DTC registered-wallet readiness [S]. This project is only the differential suite and the DTC pack; it adds no seventh library. I found no differential harness among the repos named above [I, bounded by section 4]. The harness's value is perishable: if SDF ships `preflightPayment` it should be added as an adapter, which makes the harness more useful, and if the three libraries converge or die, the fixtures and the taxonomy remain useful as a conformance set.

### 6. Re-check before relying

Re-run npm/GitHub name checks for Stellar-Preflight (an npm release would change the install method), re-read issue states #1601/#1607/#1624, and re-run the library searches; date each re-run below.

## Sources

Trust tags: [P] primary read by an agent (URL/path and date), [S] secondary, [V] vendor, [I] inference, [E] estimate, [U] unverified.

### Discovery notes (`/home/ezedikeevan/Desktop/blockchain/stellar/zero-to-one-discovery/notes/`)

| Note | Used for |
|---|---|
| `screen_H_P054.md` (primary) | library table, reason-code table (26 reasons), SAC/simulation behaviour (section D), SEP-41/SEP-57/OZ allowlist (E), absorb risk, cheapest first deliverable |
| `screen_I5_anchors_rwa.md` | SEP-29/SEP-8 context (grep) |
| `dtc_participant_package_and_requirements.md` | DTC registered-wallet rows W1..W10, T1..T3; two-step registration; wallet binding choices |
| `canton_vs_stellar_gap_map.md`, `canton_playbook.md` | Canton wallet-requirements checklist as a template for readiness checks (grep) |
| `institutional_tooling_gaps.md` | SEP-8 production kit, travel rule, other adjacent rows (grep) |
| `sdf_adopt_vs_build.md` | "do not ship a sixth library" reasoning, adopt/absorb patterns |

### Sibling project data (read-only; referenced by id, not imported)

`projects/dtc-kit/packages/profile-spec/profiles/dtc-generic.json` and `dtc-stellar.json` (both `version` 2026-10-31, read 2026-10-31) [P]: requirement row ids and statuses used by `src/dtc/scenarios.ts`; the profile disclaimer text.

### External, read by the scaffolding agent on 2026-10-31

| Source | Tag | What was taken |
|---|---|---|
| https://github.com/salkimos/Stellar-Preflight (commit 4599d9c77c66) | P | codes, `Chain` interface, install facts, licence MIT |
| https://github.com/StellaGate/stellagate (HEAD 5cdd7cd6ce95) and npm `stellagate-core` 0.1.1 | P | codes, `check()` inputs, sources interfaces, licence Apache-2.0, installs and loads |
| https://github.com/GautamBytes/stellar-check (HEAD f29a88998378) and npm `stellar-check` 0.1.1 | P | `DiagnosticCode`, `PaymentProvider`, `Report`, docs/diagnostics.md, docs/fixtures.md |
| npm registry (`npm view`) | P | existence/versions/licences; `@stellar-preflight/sdk` and `stellar-preflight` 404 |
| https://github.com/stellar/stellar-protocol `ecosystem/sep-0057.md` v0.4.0 | P | `is_frozen`, `pause`, changelog removing `can_transfer` |
| `sep-0029.md` (Active 0.5.0), `sep-0008.md` (Active 1.7.4) | P | statuses (headers) |
| https://github.com/stellar/js-stellar-sdk issues 1601, 1607, 1624 | P | states: open, milestone Q4, updated 2026-10-05 |
| https://soroban-testnet.stellar.org `simulateTransaction` with an unsigned payment op | P | SIM-1 (testnet) |
| Installed `@stellar/stellar-sdk` 17.4.0 | P | no `preflightPayment`/`minimumBalance` |
| Mainnet RPC `mainnet.sorobanrpc.com` | blocked | scaffold agent's request failed (`fetch failed`); recorded, not bypassed |

### To be read by tickets

`rs-soroban-env` `contract_error.rs` at a pinned commit (PFH-030); OZ stellar-contracts `fungible/extensions/{allowlist,blocklist}` and `rwa` (PFH-033); SEP-8 text and a real `stellar.toml` (PFH-034); SEP-41 text (SIM-11).

## Deploy and publish checklist (later phase)

Checklist for when the owner decides to host or publish. As of 2026-11-08 nothing has been hosted, published or pushed. There is no git repository for the kit yet.

### 1. What gets shipped

| Artifact | Where | Build | Notes |
|---|---|---|---|
| Web report | Any static host (GitHub Pages, Cloudflare Pages, Netlify, S3) | `pnpm install --frozen-lockfile && pnpm demo:data && cd web && pnpm install --frozen-lockfile && pnpm build` -> `web/dist/` | Fully static, `base: './'`, no runtime network calls, no env vars. Hash routing (`#/matrix`), so no rewrite rules are needed. |
| ScenarioPack JSON | Served inside the web report (`dtc-wallet-readiness.pack.json`) and committed at `fixtures/packs/` | `pnpm export-pack` | dtc-kit consumes it. Keep the disclaimer verbatim. Never label it DTC-compatible (G-DTCC). |
| Harness CLI (optional) | npm, for example `@sik/preflight-harness` | none: Node >= 22.18 runs the TypeScript directly (type stripping) | Before publishing: remove `"private": true`, choose the final name, add `files` (src/, schemas/, fixtures/cases/, README, LICENSE), and decide whether `stellagate-core`/`stellar-check` become peer dependencies. Node refuses to strip types inside `node_modules`, so a published package must ship compiled JS (`tsc` emit). That build step is not written yet. |
| GitHub Action (optional) | A composite action that runs `pfh run --fail-on-findings` in a library's CI | `node src/cli.ts run --adapters <id> --fail-on-findings` | Not written. It would need the fixtures shipped with it, and it must not need secrets. |

No crates, no contracts and no testnet contract IDs belong to this project's MVP. The SAC contracts in the fixtures are testnet Stellar Asset Contracts created during seeding. They are recorded in `fixtures/seed-runs/2026-11-08.json` and expire on the next testnet reset.

### 2. Pre-publish checks

```bash
pnpm install --frozen-lockfile
pnpm check                                    # typecheck, tests, lint, inventory
node src/cli.ts fixtures validate             # schemas, provenance, no seed-shaped strings
node src/cli.ts report --in out/verdicts.json --check out/report.json
pnpm demo:data && git diff --exit-code web/src/data/report.json   # once a repo exists: data is current
cd web && pnpm build
```

Manual checks before going live:
- The page shows "Stellar-Preflight: not run" unless the report really includes its verdicts.
- Gate badges are visible at phone width.
- `grep -rEw 'S[A-D][A-Z2-7]{54}' fixtures web/dist` finds nothing (same pattern as `scripts/lint.ts`). Use the word-boundary form: without `-w`, the pattern also matches inside 69-character muxed `M...` addresses. The lint script checks fixtures; check the dist too.
- The explorer links resolve only until the testnet reset after 2026-11-08. If one has happened, say so on the page, or re-seed (`pnpm seed:testnet`) and regenerate.

### 3. Environment variables

| Variable | Used by | Default | Purpose |
|---|---|---|---|
| `PFH_ALLOW_COMPETITOR_CODE` | `src/adapters/probe.ts` | unset | `1` lets the harness import the cloned Stellar-Preflight SDK. Leave it unset in CI unless the owner has reviewed the pinned commit. |
| `DTC_KIT_SCENARIO_PACK_SCHEMA` | `scripts/demo-data.ts` | `../dtc-kit/packages/conformance/schema/scenario-pack.schema.json` | Path to dtc-kit's schema for pack validation, when the sibling project is not next door. |
| `NODE_OPTIONS=--dns-result-order=ipv4first` | `scripts/fetch-competitors.sh` | unset | Only on networks where IPv6 to the npm registry fails. |

The web build takes no environment variables. Nothing needs a secret.

### 4. Must never go to mainnet

- No signing or submission on mainnet, ever (G-VALUE). The capture code allow-lists Horizon GET and the RPC methods `getLatestLedger`, `getLedgerEntries`, `simulateTransaction` (unsigned), `getHealth`, `getVersionInfo` and `getNetwork` (`src/fixtures/capture.ts`). `seedTestnetCase` throws `PFH_E_CAPTURE_WRITE_ATTEMPT` for any non-testnet passphrase. Keep both guards.
- No keys in the repo or the dist (G-SECRETS). Seeding uses `Keypair.random()` in memory only.
- Never call a SEP-8 approval server (`docs/GATES.md`, G-SEP8).
- Nothing posted to library authors' repos (G-OUTREACH). Findings become `drafts/` for the owner.

### 5. Licences to carry

Apache-2.0 for this project. The libraries under test keep their own licences (Stellar-Preflight MIT; stellagate-core and stellar-check Apache-2.0). None is vendored or copied. The Geist and Geist Mono fonts are bundled from `@fontsource-variable` (SIL OFL 1.1). The OFL text must ship with any distribution of `web/dist`.
