# dtc-kit: DTC Participant Kit

> Part of the [Issuer Readiness Kit](../../README.md). Written for the standalone project: see [how to read paths](../README.md#reading-the-per-tool-documents).

## Commands in this repository

Run from the repository root. Further down, the commands are as written for the standalone project; read their paths as the [docs index](../README.md#reading-the-per-tool-documents) explains.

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

Lets a DTC participant, a wallet vendor or a Stellar issuer test readiness **before DTCC publishes its Stellar requirements**. Gate G-DTCC: the DTCC Stellar spec is unpublished, so every dependency on it is a row in a requirements profile with a status `published | inferred | unknown`, a source URL, a date and a confidence. When DTCC publishes, the data changes, not the code.

> **DTC-shaped, not DTC-certified.** This kit models public DTCC and SEC material (no-action letter, FAQ, Learning Center help pages, product page). It does not implement DTCC's API, does not use login-gated documents, and its outputs must never be described as "DTC-compatible". Fictional institutions only. Not legal advice.

## Status (2026-11-08)

Working MVP, not deployed or published. Demo: [DEMO.md](#demo-walkthrough). Later phase: [DEPLOY.md](#deploy-and-publish-checklist-later-phase).

| Area | State | Evidence |
|---|---|---|
| Requirement profiles + CLI | Working; **generic `published` rows not yet re-verified** | `pnpm profiles check`: dtc-generic 28 rows (25 published, 3 inferred), dtc-stellar 18 rows (0 published, 6 inferred, 12 unknown). The 25 were read 2026-10-29 via discovery notes (5 re-read 2026-10-31; SEC letter not re-fetched). Shown on the Overview tile. DTC-006 TODO |
| Core state machines (wallet, controls, precheck, conversion, override, capture, cash allocation) | Working | table tests over every (state, event) pair; DST tests |
| Mock DTC registry + HTTP API | Working (in-memory) | all routes implemented; five scripted scenarios pass in-process and over HTTP |
| SAC adapter | Working, testnet-proven | plans with unsigned envelopes; 15 testnet transactions recorded (ledgers 5,621,465-5,621,491); atomic override shown at 5,621,476 / 5,621,480 |
| SEP-57 adapter | Plans only | **not yet run on testnet** (DTC-024, DTC-026) |
| Conformance runner + pack | Working | sandbox: 25 pass, 0 fail, 11 skipped of 36; with recorded testnet + SAC: 27 pass, 1 observed, 0 fail, 8 skipped |
| Reconciliation (allocation, breaks, HoldersSnapshot mapping) | Working | 10,000-case property test; one test per break code; golden mainnet snapshot mapped |
| Web console (`web/`) | Builds, static | `cd web && pnpm build`; runs the registry and runner in the browser |
| docker-compose | **Not run** | no docker on the build machine (DTC-017) |
| Watcher, readiness-pack generator, vendor pack, event decoders, C-address spike, SEP-8 spike | Not built | TASKS.md DTC-027..031, 036..040 |
| DTC certification or compatibility | **Never claimed** | gate G-DTCC |

Nothing here has been run against a real DTC environment. No mainnet reads or writes.

## Packages

| Package | What it is |
|---|---|
| `packages/profile-spec` | JSON Schema 2020-12 for requirements profiles; `profiles/dtc-generic.json` (28 rows: 25 published, 3 inferred) and `profiles/dtc-stellar.json` (18 rows: 6 inferred, 12 unknown); loader/validator |
| `packages/core` | Chain-neutral DTC state machines: wallet registration, transfer pre-check, conversion to book entry, chill/freeze, force-transfer, record-date capture, cash allocation; trust labels; the `ChainAdapter` port |
| `packages/sandbox` | Mock DTC registry and participant simulator: fake institutions, own HTTP API shape (pure handler shared with the browser), simulated clock, corporate actions, CSV, five scripted scenarios; docker-compose scaffold (not run) |
| `packages/adapter-stellar-sac` | Classic asset / SAC: AUTH_REQUIRED + authorised trustlines as allowlist, clawback as burn, why a force transfer needs clawback and an issuer payment in one transaction; capability matrix |
| `packages/adapter-stellar-sep57` | T-REX style token: `forced_transfer`, freeze, pause; capability matrix |
| `packages/conformance` | ScenarioPack format (+ JSON Schema), runner + CLI (JSON, JUnit), 36 tagged scenarios (29 executable) |
| `packages/reconciliation` | Participant-side allocation of DTC's consolidated cash credit to client sub-ledgers, break detection, and the `HoldersSnapshot` mapping (validated against holders-at-ledger's schema, not redefined here) |
| `web/` | Participant Sandbox console (Vite + React + TS + Tailwind v4, static build from `web/src/data/demo.json`) |
| `fixtures/` | Recorded Stellar testnet run with provenance |
| `readiness-pack/` | Requirement-to-Stellar matrix, wallet-vendor matrix, participant checklist, SEP-8 and contract-address note |

## Read order (for agents)

1. [`docs/GATES.md`](../GATES.md) and the [documentation index](../README.md)
2. This README, [SPEC.md](#specification-normative) (normative), [ARCHITECTURE.md](#architecture), [TASKS.md](#tasks), [RISKS.md](#risks), [PRIOR-ART.md](#prior-art), [TESTING.md](#testing), [SOURCES.md](#sources)
3. Take the lowest-numbered `TODO` ticket whose dependencies are `DONE`. Open next (2026-11-08): DTC-006 (re-verify published rows), DTC-024/026 (SEP-57 on testnet), DTC-029, DTC-038, DTC-041/042 (publication).

## Commands

Toolchain: Node 24 (v24.18.0), pnpm 10.22.0, TypeScript 7.0.2 (type stripping, no build step for the packages).

```
pnpm install
pnpm check            # lint + typecheck + test
pnpm lint             # SPDX headers, ticket references, ticket-less TODOs (no ESLint configured)
pnpm typecheck        # tsc --noEmit over all packages
pnpm test             # node --test "packages/*/test/*.test.ts"
pnpm profiles check   # validate profiles; `pnpm profiles table dtc-stellar` lists rows
pnpm conformance run  # pack against the sandbox; --adapter stellar-sac --target testnet-recorded for the recorded testnet run
pnpm export-pack      # regenerate packages/conformance/packs/dtc-kit-readiness.pack.json
pnpm sandbox          # HTTP sandbox on 127.0.0.1:8080 (HOST=0.0.0.0 to expose)
pnpm demo:data        # regenerate web/src/data/demo.json (no network)
pnpm testnet:spike    # LIVE Stellar testnet run with throwaway keys (network; writes fixtures/)
cd web && pnpm install --ignore-workspace && pnpm build   # the console
```

## Verified on

2026-11-08, Node v24.18.0, pnpm 10.22.0, TypeScript 7.0.2, Linux, from `projects/dtc-kit`:

| Command | Outcome |
|---|---|
| `pnpm check` | OK: lint ok (43 tickets), typecheck clean, 260 tests, 260 pass, 0 fail |
| `pnpm demo:data` | OK: 5/5 scripted over HTTP; sandbox 25 pass / 0 fail / 11 skipped; testnet-recorded 27 pass / 1 observed / 0 fail / 8 skipped |
| `pnpm testnet:spike` | OK once, 2026-11-08 09:44 UTC: 15 transactions on Stellar testnet (11 succeeded, 4 rejected as each step expected) |
| `cd web && pnpm build` | OK: tsc clean, vite build (676 kB JS, 178 kB gzip). No automated UI tests; checked by hand and by an independent Playwright pass (2026-11-08) |
| `docker compose ... up` | **NOT RUN**: docker is not installed (DTC-017) |

Network use this session: Stellar testnet (Friendbot, Horizon) for the spike only; npm registry/store for installs. Nothing written to mainnet; no account created anywhere.

## Layout notes

This project is its own pnpm workspace (`packages/*`); there is no root workspace across projects (ADR-0002). Source files carry `// SPDX-License-Identifier: Apache-2.0`. No keys, no mainnet, no custody (G-SECRETS, G-VALUE).

## Contents of this file

The project documents that were once separate files (SPEC, TASKS and the others) are the sections below: [Demo walkthrough](#demo-walkthrough) · [Specification (normative)](#specification-normative) · [Architecture](#architecture) · [Tasks](#tasks) · [Testing](#testing) · [Risks](#risks) · [Prior art](#prior-art) · [Sources](#sources) · [Deploy and publish checklist (later phase)](#deploy-and-publish-checklist-later-phase)


## Demo walkthrough

Date: 2026-11-08. **DTC-shaped, not DTC-certified.** Fictional institutions. Stellar testnet only. Not legal advice.

### 1. Run it from a clean checkout

Needs Node 24 (checked with v24.18.0) and pnpm 10.22.0. No docker, no keys, no account anywhere.

```sh
cd projects/dtc-kit

# 1. Kit packages (one pnpm workspace: packages/*)
pnpm install

# 2. Checks: SPDX/ticket lint, typecheck, 260 tests (needs no network)
pnpm check

# 3. Demo data: runs the sandbox over HTTP, the conformance runner, the corporate action,
#    and replays the recorded testnet fixture into web/src/data/demo.json (no network)
pnpm demo:data

# 4. The console (its own package and lockfile; not part of the kit workspace)
cd web
pnpm install --ignore-workspace
pnpm build              # tsc --noEmit + vite build -> web/dist (static, works offline)
pnpm preview            # http://localhost:4173
```

`web/src/data/demo.json` is committed, so step 3 is only needed to refresh it. `pnpm dev` in `web/` serves the same app with hot reload.

Other entry points:

```sh
pnpm sandbox                                   # HTTP sandbox on 127.0.0.1:8080 (curl -i localhost:8080/v1/health; HOST=0.0.0.0 to expose)
pnpm profiles check                            # 28 = 25 published + 3 inferred; 18 = 6 inferred + 12 unknown
pnpm profiles table dtc-stellar                # every resolved row with status, confidence, source count
pnpm conformance run                           # pack against the in-memory sandbox; exit 0 if no fail
pnpm conformance run --adapter stellar-sac --target testnet-recorded --include @testnet --json out.json --junit out.xml
pnpm testnet:spike                             # LIVE: re-runs the Stellar testnet spike (network; ~2 min; throwaway keys)
```

`pnpm testnet:spike` writes a new `fixtures/sac-force-transfer/testnet-run.json` (and its provenance). Run `pnpm demo:data` afterwards so the console shows the new ledgers. Do not run it during a pitch: Friendbot or testnet may be slow, and the recorded run is what the console is built from.

### 2. Investor demo script (4 minutes)

Open the console (`pnpm preview`). Dark or light theme both work (toggle top right).

**0:00 Overview.** "DTCC's tokenization service lists Stellar as anticipated for 2027. A bank or broker that wants to hold DTC tokens on Stellar has to register wallets, pass screening, convert, survive chills and overrides, and reconcile cash, and DTCC has not published the Stellar rules." Point at the hero figure: **0 of 18** Stellar requirement rows published, with the fixture chip (profile `dtc-stellar` v2026-10-31). "The kit says that out loud. Every rule is a row with a status, a source and a date; when DTCC publishes, the data changes, not the code." Point at the G-DTCC notice and the badges: DTC-shaped, not DTC-certified; testnet only; unaudited.

**0:40 Requirements.** Click *Requirements*. Filter **Unknown (12)**, open `token.form`: no value, no source, "unblocked by" and the open candidates (classic asset with SAC, SEP-57, bespoke). Then filter **Published (25)**, open any row: the DTCC or SEC URL and the date it was read. Say plainly that these 25 are generic DTC rows inherited by the Stellar profile (Stellar-specific: 0 published), and that they were read on 2026-10-29 and are not yet re-verified (DTC-006). "Nothing here is asserted without a label."

**1:10 Sandbox scenarios.** Click *Sandbox scenarios*, then **Run in browser**. "This is the mock DTC registry, the same TypeScript the Node server runs, compiled into the page: fictional participants SBX-9001 to 9004, a simulated clock." All five scenarios pass (26 steps). Open the chill scenario: the refusal is `SOURCE_RESTRICTED` and the scenario is labelled **Inferred**, because what a chill blocks is our reading, not DTCC's text. Open the force transfer: a participant gets 403, DTC moves 10 tokens without the holder, an unregistered destination is refused, the use is counted for the quarterly SEC report.

**2:00 Readiness report.** Click *Readiness report*. Default report: recorded testnet run with the SAC adapter: **27 pass, 0 fail, 1 observed, 8 skipped**. "Observed means the kit ran it but refuses to call it pass or fail, because the rule it would judge against is unknown." Scroll to *What DTCC publication would change*: the unpublished rows and the scenarios that rest on each. Optionally press **Run in browser** (sandbox: 25 pass, 0 fail, 11 skipped) and download the JUnit file a CI system can read.

**2:50 Stellar testnet.** Click *Stellar testnet*. "On a classic Stellar asset no operation moves tokens between two holders without the sender's signature, and clawback only burns. The adapter plans a DTC override as clawback plus issuer payment in one transaction." Scroll the recorded transactions: the force transfer succeeded (ledger 5,621,476); with the destination deauthorised the same transaction was **rejected as a whole**, `op_success, op_not_authorized`, and the holder kept 10 tokens (ledger 5,621,480). Each line links to the testnet explorer. Point at SEP-57: plans only, **not yet run on testnet**.

**3:30 Reconciliation.** Click *Reconciliation*. "DTC pays one consolidated cash credit per participant. Birch Prime Brokerage (fictional) gets $37.81 for 121 tokens and must split it across three clients." The allocation sums to the cent; the checksum matches the recorded run. Press **One cent short**: a `CREDIT_MISMATCH` break, nothing allocated. "It reports breaks; it never fixes them."

**4:00 Close.** "What is real today: the requirement model, the state machines, the sandbox, the runner, the reconciliation, and a recorded testnet proof of the override mechanism. What is not: anything DTCC has certified, SEP-57 on testnet, a hosted service. Next: DTCC publication or a design partner (a wallet or custody vendor)."

### 3. Where each number on screen comes from

| On screen | Source | How to regenerate |
|---|---|---|
| 0 of 18, 25 of 28, row statuses | `packages/profile-spec/profiles/*.json` (committed, each row with its own source date) | `pnpm profiles check` |
| Scenario steps and pass counts | `pnpm demo:data` run (HTTP against the Node server; runner) on the build machine | `pnpm demo:data` |
| "Run in browser" results | computed in the page by the compiled packages | press the button |
| Testnet transactions, ledgers, hashes | `fixtures/sac-force-transfer/testnet-run.json` + `.provenance.json` (SHA-256 checked by `pnpm demo:data` and by the replay test) | `pnpm testnet:spike` then `pnpm demo:data` |
| Corporate action, credits, allocation | sandbox run inside `pnpm demo:data`; fictional CUSIP `SBX000AA0` and rate 31.25 cents per token | `pnpm demo:data` |
| SC-035 timing | measured at run time; budget 1,000 ms set from five measured runs (91-134 ms, 2026-11-08) | `pnpm conformance run --include @slow --exclude @testnet` |

### 4. Known rough edges

- The sandbox clock starts at a fixed instant (2027-01-13 10:00 ET) so runs are reproducible; dates on sandbox events are simulated, not real.
- Address text in the sandbox is fake on purpose (`SBX-ADDR-...`); the registry does not validate address text, as DTC does not.
- The console's in-browser runs do not touch any network. The only network the kit ever writes to is Stellar testnet, and only through `pnpm testnet:spike`.

## Specification (normative)

Status: implemented for the MVP, 2026-11-08 (scaffold 2026-10-31). Where this file and code disagree, this file wins until it is changed here first (docs/AGENT_GUIDE.md). Tags: [P] primary, [S] secondary, [V] vendor, [I] inference, [E] estimate, [U] unverified.

Everything in dtc-kit is **DTC-shaped, not DTC-certified**. The DTCC Stellar specification is unpublished (gate **G-DTCC**). Every dependency on it is a row in a requirements profile; code never hard-codes a DTCC requirement.

### 0. Scope

In: requirements-profile schema and two profile files; chain-neutral DTC state machines; a mock DTC registry/participant simulator with an HTTP API; two Stellar adapters and their capability matrices; a tagged scenario catalogue and runner; participant-side reconciliation of DTC's consolidated cash credit; a readiness-pack of documents.

Out (explicitly): any claim of DTC compatibility or certification; DTCC's real API, auth handshake, LedgerScan formats (login-gated, unread); an issuer payout planner for DTC tokens (DTC pays a consolidated cash credit); an issuer-config linter for DTC tokens (DTC's tokenization engine configures them); hosted sanctions screening or any real OFAC data (G-LEGAL); custody, key handling, mainnet writes (G-VALUE, G-SECRETS); UI; a token standard; a registered-wallet DvP standard (a later brief: it depends on whether a contract address can be a registered wallet, section 9).

### 1. Requirements profile (`packages/profile-spec`)

Schema: `packages/profile-spec/schema/requirements-profile.schema.json`, JSON Schema draft 2020-12, validated with Ajv in strict mode (`Ajv2020`). Shape in `src/types.ts`.

#### 1.1 Profile document

| Field | Type | Rule |
|---|---|---|
| `profileId` | string | kebab-case, stable. Bundled: `dtc-generic`, `dtc-stellar`. |
| `version` | string | `YYYY-MM-DD` or `YYYY-MM-DD.N`; bump on ANY row change. |
| `title`, `description` | string | |
| `disclaimer` | string | Required. Every tool output must echo it (section 1.5). |
| `extends` | profileId | Child rows replace parent rows with the same `id`; others inherited. Cycles are an error. |
| `createdAt` | date | |
| `supersedes` | string | `profileId@version` |
| `rows` | array, min 1 | Section 1.2. |

`additionalProperties: false` everywhere: an unknown field is a validation error.

#### 1.2 Row

| Field | Type | Rule |
|---|---|---|
| `id` | string | `<area>.<slug>`, lower case, `^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_-]*)+$`; the first segment MUST equal `area`. Stable forever: scenarios and docs reference ids. Unique within a profile. |
| `area` | enum | `wallet token network authorities distribution_control events operations corporate_actions compliance access exports identifiers` |
| `statement` | string | One sentence a human can check against the source. |
| `value` | any | The machine-readable value code reads. `null` iff `unknown`. |
| `status` | enum | `published | inferred | unknown` (table below). |
| `confidence` | enum | `high medium low none` |
| `sources` | array | `{url (https), tag, retrievedAt (date), via?, locator?, title?}`. |
| `basis` | string | Required when `inferred`. |
| `unblockedBy` | string | Required when `unknown`: the event or document that would fill the row. |
| `candidates` | string[] | Options still open. Scenarios must not assume one. |
| `noteRef`, `tags` | | Pointers and free tags. |

Status rules (enforced by the schema's `if/then`, tested in `packages/profile-spec/test/profile-schema.test.ts`):

| status | `value` | `confidence` | `sources` | extra |
|---|---|---|---|---|
| `published` | not null | `high` or `medium` | >= 1 and at least one with `tag: "P"` | Gate G-DTCC: only these may be treated as DTCC fact. |
| `inferred` | not null | `high medium low` | any (may be empty) | `basis` required: why we think it, and why it is not published. |
| `unknown` | `null` | `none` | any (usually empty) | `unblockedBy` required. |

`published` here means "stated by a primary DTCC or SEC document". At scaffold time the notes' reading was NOT independently re-verified for every row (ticket DTC-006); `sources[].via` records which rows were re-read (`scaffold-reread`, 2026-10-31).

#### 1.3 Resolution and trust

`resolveProfile(profile)` returns `ResolvedProfile {profileId, version, lineage[], disclaimers[], rows: Map}`. `weakestStatus(profile, rowIds)` returns the weakest of `unknown < inferred < published`; a row id absent from the profile counts as `unknown`; an empty list yields `unknown`.

#### 1.4 Bundled profiles at scaffold (2026-10-31)

`dtc-generic`: 28 rows, 25 `published`, 3 `inferred` (`wallet.control-state-semantics`, `token.whole-tokens-only`, `corporate_actions.position-capture-8pm-et`). `dtc-stellar` (extends generic): 18 rows, 6 `inferred`, 12 `unknown`, none `published`. The last point is a test (gate G-DTCC): a Stellar row may not be `published` until DTCC publishes Stellar requirements.

Why the two named inferred rows are not `published` although a help page states them: the page states them for the live networks; carry-over to Stellar, and the exact treatment around the 8:00 pm cutoff (the text was truncated in the capture), are not established. Re-read by a human in DTC-006 and upgrade only if every clause is supported.

#### 1.5 Labelling rule (G-DTCC)

Every output that depends on rows (a precheck result, an HTTP response, a conformance report line, a generated document table) carries a `TrustLabel {status, rows[], profile, profileVersion, disclaimer}` where `status` is the weakest status among the rows it used. Outputs rendered for humans print the label when `status !== "published"` and ALWAYS print the disclaimer once. Wording is fixed: "DTC-shaped, not DTC-certified."

### 2. Core state machines (`packages/core`)

All machines are pure reducers: `reduceX(state, event, profile) -> {next, effects[], trust}`. They throw `InvalidTransition(from, event)` (DTC-004) for illegal pairs; they never perform I/O. `effects` are `CoreEffect` values (`src/types.ts`) executed by the host (sandbox, a participant system, an adapter). Amounts: whole tokens are `bigint`; cash is `bigint` minor units (USD cents); quantities that may be fractional arrive as strings and are rejected, not rounded.

Implemented 2026-11-08 (DTC-002..DTC-010), with table tests over every (state, event) pair. `trustLabel(profile, rows)` and `label(text, trust)` build and render the label (DTC-002). Wall-clock rules use `Intl` only (`src/time.ts`).

#### 2.1 Wallet registration and control states (DTC-003, DTC-004)

States are the DTCC status list (row `wallet.registration-status-taxonomy`): `Processing`, `Completed`, `Failed Compliance`, `Failed`, `Delivery Order Chill`, `Global Lock`, `Compliance Lock`. Record: `WalletRecord` (`src/wallet-registration.ts`). Initial state: `Processing`, `ofacCleared=false`, `onChainAllowlisted=false`.

| From | Event | To | Effects / notes |
|---|---|---|---|
| Processing | `ofac-passed` | Completed if `onChainAllowlisted`, else Processing with `ofacCleared=true` | `allowlist-add` is emitted once, on the first `ofac-passed` |
| Processing | `onchain-allowlist-confirmed` | Completed if `ofacCleared`, else Processing with flag set | |
| Processing, Completed | `ofac-failed` | Failed Compliance | `allowlist-remove` if it was allowlisted; DTC "may at its discretion" re-screen (row `wallet.participant-kyc-aml-duty`) |
| Processing | `technical-failure` | Failed | |
| Completed | `delivery-order-chill` | Delivery Order Chill | save `statusBeforeControl=Completed`; effect `restrict` per row `wallet.control-state-semantics` |
| Completed, Delivery Order Chill | `global-lock` / `compliance-lock` | Global Lock / Compliance Lock | escalation keeps the original `statusBeforeControl` |
| any control state | `release-control` | `statusBeforeControl` | effect `unrestrict` (or `restrict` for the remaining control) |
| Failed Compliance, Failed | any control event | illegal | |

`validateRegistration(request, profile, directory)`: the host passes a `RegistrationDirectory {isParticipant, clientExists, isRegistered}`. Only a participant may register (error `NOT_A_PARTICIPANT`); `kind: "client"` requires a `clientId` (`VALIDATION` when missing) that exists in the participant's books (`CLIENT_ID_UNKNOWN`); the address text is NOT validated (row `wallet.address-not-validated-by-dtc`); a duplicate (ledger, address) is `ALREADY_REGISTERED`.

Restriction semantics (row `wallet.control-state-semantics`, **inferred**): Delivery Order Chill blocks outbound only; Global Lock and Compliance Lock block both ways; Failed Compliance blocks inbound (cannot receive, barred from orders). Any result derived from these carries `@inferred`. `restrictionFor` reads the effects from the row; a control state missing from the row blocks both ways and is labelled `unknown`. Processing and Failed wallets also block inbound (not allowlisted; published rows). `DTC_DEST_RESTRICTED` fires only for control states, so Failed Compliance yields `DTC_DEST_FAILED_COMPLIANCE` alone.

#### 2.2 Transfer pre-check (DTC-005)

`precheckTransfer(intent, profile, opts?) -> {allowed, reasons[], trust}`; `opts.dtcLedgers` lists the ledgers DTC bridges (without it `DTC_CROSS_NETWORK_NO_BRIDGE` is not evaluated). "1.0" is not fractional. It returns EVERY reason that applies, in this order, and `allowed` is `reasons.length === 0`.

| Reason | Fires when | Rows |
|---|---|---|
| `DTC_DEST_NOT_REGISTERED` | `to` is undefined (address not in registry) | `token.transfer-only-to-registered-wallets` |
| `DTC_DEST_FAILED_COMPLIANCE` | destination status Failed Compliance | `wallet.registration-status-taxonomy` |
| `DTC_DEST_STATUS_NOT_COMPLETED` | destination Processing or Failed | same |
| `DTC_SOURCE_RESTRICTED` | source status blocks outbound | `wallet.control-state-semantics` |
| `DTC_DEST_RESTRICTED` | destination status blocks inbound | same |
| `DTC_AMOUNT_NOT_WHOLE_TOKENS` | `rawQuantity` has a fractional part | `token.whole-tokens-only` |
| `DTC_CROSS_NETWORK_OUTSIDE_HOURS` | `toLedger` differs and `at` is outside 02:00-18:00 America/New_York Mon-Fri | `operations.transfer-and-processing-hours` |
| `DTC_CROSS_NETWORK_NO_BRIDGE` | `toLedger` differs and the pair is not a DTC-supported burn/mint pair | same |

`trust.status` = weakest status over the rows of the reasons that FIRED; if allowed, over all rows consulted.

#### 2.3 Conversion orders (DTC-007)

States (row `operations.conversion-order-status-taxonomy`): `Pending Approval`, `Processing`, `Completed`, `Failed`, `Declined`. Directions: `to-token`, `to-book-entry`.

| From | Event | To | Effects / notes |
|---|---|---|---|
| (new) | `submitConversionOrder(input)` makerChecker=true | Pending Approval | no effect yet |
| (new) | `submitConversionOrder(input)` makerChecker=false | Processing | submit-time checks below; `to-token` debits the classic position (`classic-position`, -n) |
| Pending Approval | `approve` (checker != maker) | Processing | same entry effects as above |
| Pending Approval, Processing | `decline` | Declined | `reasonCode` set |
| Processing | `onchain-confirmed` | Completed | `to-token`: exactly `[mint, audit]`; `to-book-entry`: `[burn, classic-position(+n), audit]` |
| Processing | `onchain-reverted` | Failed, `reasonCode: ONCHAIN_REVERTED` | classic movement reversed (`classic-position`, +n for to-token) (row `authorities.dtc-initiated-mint-burn`) |
| Pending Approval, Processing | `outside-processing-hours` | unchanged | `audit` "held"; **[U]** DTCC behaviour outside the window is not recorded in the notes; the sandbox holds the order and re-checks every 15 min; the result is labelled `unknown` (it rests on the absent row `operations.out-of-hours-hold`) |

In the sandbox, who may propose and approve is decided by maker-checker's policy engine (`evaluate`), with a conversion order evaluated as a `mint` (to-token) or `burn` (to-book-entry) call. The default policy (`SANDBOX_CONVERSION_POLICY`, fictional people) lets `ann` propose and `ben` or `cho` approve. A proposer the policy does not allow gets `POLICY_DENIED` and no order is created; an approver it does not name gets `CHECKER_NOT_PERMITTED`. The state machine's own rule (checker differs from maker) still holds underneath. A policy with cooldowns or rolling limits is refused, because the sandbox does not enforce them. The checker's name is taken on trust (`host-asserted`): the sandbox authenticates the participant, not the person.

Submit-time declines, in this order: `WALLET_FAILED_COMPLIANCE`, `WALLET_NOT_COMPLETED`, fractional quantity (`DTC_AMOUNT_NOT_WHOLE_TOKENS`), not a positive whole number (`INVALID_QUANTITY`), `to-book-entry` with fewer tokens than requested (`INSUFFICIENT_TOKENS`). DTC initiates mint/burn; a participant has no issue operation.

#### 2.4 Force transfer (DTC-008)

States: `Requested -> Planned -> Submitted -> Confirmed | Failed`. Reasons (row `authorities.force-transfer-reasons`): `lost stolen erroneous`. `requestForceTransfer(req, profile)` returns `{ok, transfer}` or `{ok:false, code}`. Rules: destination must be a Registered Wallet able to receive (the same pre-check, destination reasons only: `DTC_DEST_NOT_REGISTERED`, `DTC_DEST_FAILED_COMPLIANCE`, ...; restrictions on the SOURCE do not apply to the override); the reason must be in the row's list (`INVALID_REASON`); no holder signature is part of the request (row `authorities.dtc-override-root-wallet`); `plan` calls `adapter.planForceTransfer`; `confirmed` emits `[force-transfer, root-wallet-use]`; each use is recorded as a `RootWalletUse` and counted per quarter and reason by `summariseRootWalletUses(uses, quarterStart)` (quarters on the America/New_York calendar, an assumption [I]) (row `compliance.quarterly-sec-report-counts`).

#### 2.5 Record-date capture (DTC-009)

`captureInstant(date, kind, profile, {holidays?}) -> {at, recordDate, trust}` = the row's time (20:00) `America/New_York` on the record date for `interest`; for `maturity` the business day before the maturity date (holidays supplied by the caller). Computed with `Intl`/Temporal semantics, so DST is respected; never a fixed UTC offset. Label: `@inferred` while row `corporate_actions.position-capture-8pm-et` is. `PositionCapture` carries optional `ledgerSeq` and `supplyHash` to line up with the `HoldersSnapshot` of the holders-at-ledger project (see section 8.1).

#### 2.6 Cash allocation lifecycle (DTC-010)

States: `Announced -> CaptureTaken -> CreditExpected -> CreditReceived -> Allocated -> Reconciled`, and `Disputed` reachable from any state after `CaptureTaken` with a `disputeCode` (section 8.4). A `maturity` case cannot become `Reconciled` without an audit effect recording that the tokens were burned. Rows: `corporate_actions.cash-credit-consolidated-classic`, `corporate_actions.phase1-scope`.

### 3. ChainAdapter port and capability matrix (`packages/core/src/chain-adapter.ts`)

A `ChainAdapter` PLANS; it never signs, never holds keys, never talks to mainnet (G-SECRETS, G-VALUE). Methods: `capabilityMatrix()`, `planAllowlistAdd/Remove`, `planRestrict`, `planUnrestrict`, `planMint`, `planBurn`, `planForceTransfer`. Each returns a `ChainActionPlan {adapterId, action, atomic, steps[], preconditions[], caveats[], trust, rows[]}`.

Invariants (tested in DTC-021, DTC-025):
1. `atomic === true` iff all `steps` go in one transaction. A SAC force transfer MUST be `atomic: true` with steps `[clawback(from), payment(issuer -> to)]`; otherwise a failure between the steps destroys the holder's tokens (a clawback is a burn).
2. Every plan lists the signers it needs; the adapter has none.
3. `trust` is the weakest status of `rows`.
4. A config naming a network other than `testnet` or `local` is rejected at compile time and at runtime.

`CapabilityMatrix` is a total record over `CAPABILITIES` (15 capabilities). Each cell: `support` (`native composed partial none unknown`), `mechanism`, `caveats[]`, `evidence` (P/S/V/I/U), `profileRows[]`, optional `verifyTicket`. Cells are static data reviewed in PRs. At scaffold the SAC matrix has no `P` evidence (facts taken from notes); the SEP-57 matrix has `P` for function names (read from SEP-57 Draft v0.4.0 on 2026-10-31) and `I`/`U` for behaviour. Upgrading a cell requires a fixture with provenance (docs/CONVENTIONS.md).

2026-11-08: plans may carry `envelopeXdr` (an UNSIGNED transaction envelope built with `@stellar/stellar-sdk` 17.4.0 and a placeholder sequence, only when every address is a valid strkey) and `network`. The SAC adapter's plans were submitted on Stellar testnet with throwaway keys by `packages/adapter-stellar-sac/scripts/testnet-spike.ts` (`operationsFromPlan` turns a plan into operations; signing happens only in the script). The recorded run (`fixtures/sac-force-transfer/testnet-run.json`, ledgers 5,621,465-5,621,491) upgraded six SAC cells to evidence `P`: allowlist, deny-unregistered (classic payment codes `op_not_authorized`, `op_no_trust`), admin-burn, admin-mint, force-transfer (atomic; the failing variant left the holder's balance unchanged) and whole-token-enforcement (`none`: a 0.5-token payment succeeded). SEP-57 plans have not been run on testnet (DTC-024, DTC-026).

Stellar facts this relies on, with status:
- SAC / classic: `AUTH_REQUIRED` + `SetTrustLineFlags` authorised trustlines are the allowlist; `AUTH_CLAWBACK_ENABLED` (and `AUTH_REVOCABLE`) must be set before trustlines exist; clawback burns [S via notes; re-verified by DTC-020/DTC-023]. Why a force transfer needs clawback plus an issuer payment in ONE transaction: no classic operation moves tokens between two holders without the source holder's signature, and a clawback alone only burns.
- SEP-57 functions `forced_transfer`, `mint`, `burn`, `recover_balance`, `set_address_frozen`, `freeze_partial_tokens`, `unfreeze_partial_tokens`, `pause`, `unpause`, `set_compliance`, `set_identity_verifier` exist with an `operator` argument [P: sep-0057.md v0.4.0 Draft, read 2026-10-31]. Their behaviour in combination is unspecified in the SEP.
- SEP-41 v0.5.2 Draft: `transfer(from, to: MuxedAddress, amount)`, `burn`, `allowance`; no allowlist, freeze or forced transfer [P, 2026-10-31].

### 4. Sandbox (`packages/sandbox`)

A mock DTC registry and participant simulator. Its API is the kit's OWN shape, derived from public help-page vocabulary. It is not DTCC's API and must never be described as compatible. Every JSON response carries header `x-dtc-kit-disclaimer: DTC-shaped, not DTC-certified. Fictional institutions. Not the DTCC API.`

#### 4.1 Fake institutions (`src/institutions.ts`)

Participants `SBX-9001` Alder Clearing Bank (bank), `SBX-9002` Birch Prime Brokerage (prime broker, clients `C-BIRCH-001..003`), `SBX-9003` Cedar Custody Trust, `SBX-9004` Dunmore Retail Securities (client `C-DUNMORE-SABLE`, on the SANDBOX sanctions list `SBX-SDN-0001`). Wallet vendors `VND-FJORD` (claims classic trustlines and clawback ops), `VND-GLEN` (also claims Soroban auth entries and control-action display). All names are fictional and say so. Addresses are fake strings (`FAKE_ADDRESSES`); CUSIP `SBX000AA0`. The sandbox "sanctions list" is a hard-coded fictional id; no real OFAC data is used or fetched (G-LEGAL).

#### 4.2 Routes (`src/api.ts` `ROUTES`)

| Method | Path | Role | Purpose | Ticket |
|---|---|---|---|---|
| GET | /v1/health | public | liveness + profile id/version/lineage | done |
| POST | /oauth/token | public | client_credentials for a fake service account | DTC-011 |
| GET | /v1/profile | public | active resolved profile with row statuses | DTC-011 |
| POST | /v1/wallets | participant | register (202, Processing) | DTC-011 |
| GET | /v1/wallets, /v1/wallets/:id | participant | list / one; `Accept: text/csv` | DTC-011, DTC-016 |
| GET | /v1/accounts/:participant/balances, /activity | participant | balances, activity; csv | DTC-011, DTC-016 |
| POST | /v1/conversion-orders | participant | create | DTC-012 |
| GET | /v1/conversion-orders/:id | participant | one | DTC-012 |
| POST | /v1/conversion-orders/:id/approve | participant | checker approves | DTC-012 |
| POST | /v1/transfers/precheck | participant | reasons + trust label | DTC-012 |
| POST | /v1/transfers | participant | sandbox-ledger transfer, enforces registered-wallet rule | DTC-012 |
| POST | /v1/admin/force-transfers | dtc-ops | override | DTC-013 |
| GET | /v1/admin/root-wallet-uses | dtc-ops | quarterly count | DTC-013 |
| POST | /v1/corporate-actions, /:id/capture, /:id/pay | dtc-ops | announce, capture, pay consolidated credit | DTC-015 |
| POST | /v1/sim/wallets/:id/control | sim | chill, global lock, compliance lock, release | DTC-013 |
| POST | /v1/sim/advance | sim | advance simulated time; completes async work | DTC-011 |
| POST | /v1/sim/reset | sim | reset to fixture `empty` or `two-wallets-funded` | DTC-011 |
| GET | /v1/conversion-orders | participant | list own orders; csv | DTC-016 |
| GET | /v1/corporate-actions/:id | participant | own captured positions and credit | DTC-015 |
| GET | /v1/sim/plans | sim | chain action plans recorded for every chain effect | DTC-021 |

All routes are implemented (2026-11-08). The HTTP layer is a pure function `handle(registry, request)` (`src/app.ts`) shared by the Node server and the browser console; unknown paths `404 NOT_FOUND`. Wrong role: `NOT_A_PARTICIPANT` (403) on participant routes, `FORBIDDEN_ROLE` (403) on dtc-ops/sim routes. Request/response bodies: `RegisterWalletRequest`, `CreateConversionOrderRequest` (`tokens` is a STRING), `PrecheckRequest/Response`, `ForceTransferRequest/Response`, `ApiError {code, message, ticket?}` in `src/api.ts`.

#### 4.3 Behaviour

- **Determinism.** No randomness, no wall clock. Ids are sequential (`W-1`, `ORD-1`, `FT-1`, `CA-1`). Time is the simulated clock (`/v1/sim/advance`). Same request sequence gives byte-identical responses.
- **Async work** (sandbox constants, not DTC's): OFAC screen completes 30 s after registration; on-chain allowlist confirmation 30 s after OFAC pass; a conversion order completes 600 s after it enters Processing (DTCC's target is "15 minutes or less" [P: FAQ via notes]).
- **Auth.** `POST /oauth/token` accepts `client_id` = a participant's `serviceAccountId`, role `dtc-ops` or `sim` with fixed sandbox secrets documented in `README`. Tokens are opaque strings. A participant token on a `dtc-ops` or `sim` route is `403 FORBIDDEN_ROLE`; a participant acts only on its own wallets.
- **Status codes.** Created async work `202`; success `200`; validation `422`; a declined order returns `422` with the order body (`status: "Declined"`, `reasonCode`); rule refusals `409` with `{code}` from section 2.2; missing/invalid token `401`.
- **Fixtures.** `reset` with `{fixture:"two-wallets-funded"}` returns `{sourceWalletId:"W-1", destinationWalletId:"W-2"}`: W-1 (client `C-BIRCH-001`, 100 tokens) and W-2 (client `C-BIRCH-002`, 0 tokens), both Completed, participant `SBX-9002`.
- **CSV.** Columns are ours and the header comment says so (the real layouts are not in the notes).
- **Chain mode.** Default is a pure in-memory ledger. With a `ChainAdapter` configured the registry also records the adapter's `ChainActionPlan` for every effect; it submits to testnet only when `DTC_SUBMIT=testnet` (DTC-023, DTC-026).

#### 4.4 Five scripted scenarios (`src/scenarios/`)

Data-driven (`ScriptedScenario`: steps of `{actor, request, expect, capture}`), run by `runScripted(baseUrlOrTransport, scenario, profile?)` (DTC-014), which first resets the sandbox to the `empty` fixture. Built only from the public no-action-letter conditions and public help pages; each lists its `rows` and `nalBasis`.

1. `SBX-1-register-wallet`: register -> Processing; non-participant refused; advance; Completed.
2. `SBX-2-ofac-fail`: sanctioned-test client wallet -> Failed Compliance, not allowlisted; conversion order Declined `WALLET_FAILED_COMPLIANCE`.
3. `SBX-3-convert`: to-token 100 -> Completed with 100 tokens; `"1.5"` refused `DTC_AMOUNT_NOT_WHOLE_TOKENS`; to-book-entry 40.
4. `SBX-4-chill`: transfer ok; Delivery Order Chill; transfer refused `DTC_SOURCE_RESTRICTED`; release; ok. Labelled `@inferred`.
5. `SBX-5-force-transfer`: participant refused (403); DTC force-transfers 10 without holder signature; unregistered destination refused; root-wallet uses total 1.

### 5. Conformance (`packages/conformance`)

#### 5.1 ScenarioPack format

The format is owned by the shared `packages/scenario-pack` (schema `schema/scenario-pack.schema.json`, 2020-12; types and id registry in `src/`). Pack format `"2"`. Exported JSON: `packages/dtc-kit-conformance/packs/dtc-kit-readiness.pack.json` (regenerate with `pnpm dtc:export-pack`; a test fails if stale).

Each pack declares an `idPrefix` and every scenario id is `<idPrefix>-NNN`, so two packs never share an id (this pack: `SC`). Scenario fields: `id`, `title`, `area`, `tags`, `requiresRows`, `onUnknown`, `given[]`, `when`, `then[]` (expected results), `status` (`catalogue | implemented`), `ticket`, `testFile` (required when implemented).

Tags: exactly one trust tag `@published | @inferred | @unknown`, which MUST equal the weakest status of `requiresRows` (none if `requiresRows` is empty); adapter tags `@stellar-sac`, `@stellar-sep57` (which adapters it runs against); `@testnet` (needs a network); `@slow`. `catalogueProblems()` enforces this; a scenario can never claim more trust than its inputs.

`onUnknown`: `skip` (default) reports `SKIPPED(unknown-field:<row>)`, never pass/fail; `run-and-label` runs anyway and records the observed behaviour as an `observed` result labelled `@unknown` (used to probe adapters where DTCC has not said what it wants).

#### 5.2 Runner (`runPack`, DTC-018)

Targets: `sandbox` (in-memory registry) and `testnet-recorded` (as sandbox, plus `@testnet` scenarios replay the recorded testnet fixture; nothing is re-submitted). Live testnet submission is the spike script, not the runner. Order of gates: tag selection (`not-selected`, `excluded-tag:<tag>`; default excludes `@slow`, plus `@testnet` for `sandbox`), catalogue-only (`not-implemented:<ticket>`), adapter (`other-adapter:<tags>` for adapter-tagged `@testnet` scenarios), unknown row with `onUnknown: skip` (`unknown-field:<row>`). A `run-and-label` scenario with an unknown row is reported `observed`, never pass/fail. A scenario with no required rows is labelled `unknown` (SPEC 1.3). Outcomes: `pass fail skipped observed`. `RunReport` (`src/runner.ts`) carries pack/profile ids and versions, adapter, target, start time, the disclaimer, and per-scenario `{id, outcome, skipReason?, trust, observation?, durationMs}`. Exit code: 0 if no `fail`; 1 if any `fail`; 2 usage error. A skipped or observed scenario is never a failure.

#### 5.3 Catalogue at scaffold

36 scenarios (`SC-000..SC-035`): 29 implemented on 2026-11-08 (executable in `src/implementations.ts`, browser-safe), 7 catalogue (SC-013, SC-020, SC-021, SC-030, SC-032, SC-033, SC-034). At scaffold: 1 implemented. Tags used: all seven. By trust tag: `@published` 16, `@inferred` 13, `@unknown` 6, none 1 (SC-000). Adapter tags: `@stellar-sac` 13, `@stellar-sep57` 10; `@testnet` 10; `@slow` 1 (counted 2026-10-31 from the exported pack; the file wins over this sentence).

### 6. Reconciliation (`packages/reconciliation`)

Participant-side. DTC credits ONE consolidated cash payment to the participant's classic account per event (row `corporate_actions.cash-credit-consolidated-classic`). The participant allocates it to client sub-ledgers using the record-date holders. This is NOT an issuer payout planner. Design in `packages/reconciliation/DESIGN.md`; types in `src/types.ts`.

#### 6.1 Allocation (normative, DTC-033)

Input: `ParticipantBooks` (wallet -> client or house mapping), record-date `CapturedPosition[]`, `ConsolidatedCredit` (bigint cents), trust label. Output `AllocationPlan` with `rounding: "largest-remainder"`.

1. Group tokens by sub-ledger: client wallet -> its `clientId`; internal wallet -> `HOUSE`. A position at an unmapped address -> refuse with `UNMAPPED_WALLET` (never guess).
2. `T` = total tokens. If `T = 0`: credit 0 -> empty plan; credit > 0 -> refuse `CREDIT_WITHOUT_POSITIONS`.
3. For each sub-ledger `i`: `share_i = floor(credit * t_i / T)`, `rem_i = (credit * t_i) mod T`, bigint arithmetic only.
4. `leftover = credit - sum(share_i)` (0 <= leftover < number of sub-ledgers). Give 1 cent to each of the `leftover` sub-ledgers with the largest `rem_i`; ties broken by sub-ledger id ascending (string order, `HOUSE` is just a string).
5. Lines sorted by sub-ledger id; `checksum` = SHA-256 of canonical JSON of `{eventId, credit, lines}` (keys sorted, bigints as decimal strings).

Invariants: `sum(amount) == credit`; all amounts >= 0; output independent of input order; a client with 0 tokens gets 0; identical input gives identical checksum.

#### 6.2 Breaks (DTC-034)

`CREDIT_MISMATCH` (credit differs from `expectedCredit(T, rate)` when a rate is known), `POSITION_MISMATCH` (our positions differ from DTC's Balance export), `UNMAPPED_WALLET`, `SNAPSHOT_SUPPLY_MISMATCH` (supply hash/total differs from an independent supply read), `CLIENT_ID_UNKNOWN`, `CAPTURE_TIME_MISMATCH` (snapshot not at the 20:00 ET instant). The reconciler reports breaks and never fixes them; `clean` is true only with zero breaks and a plan that sums to the credit.

#### 6.3 Interface to holders-at-ledger

The `HoldersSnapshot` JSON shape is defined by the holders-at-ledger project, not here. The contract table in `docs/ARCHITECTURE.md` lists it (owner `holders-at-ledger`, consumers `dtc-kit/reconciliation`, Concord) and points to the holders-at-ledger SPEC (`projects/holders-at-ledger/SPEC.md`), which did not exist at scaffold time. `positionsFromHoldersSnapshot(snapshot: unknown, ...)` takes `unknown`, validates it against that project's published schema read from disk (`DTC_HAL_SCHEMA`, default the sibling `holders-at-ledger/schemas/holders-snapshot.schema.json`), and carries no copy of the shape (DTC-032, done 2026-11-08). Positions are in the asset's base units (lossless); claimable balances and liquidity pools are returned as `excluded`, not dropped silently.

### 7. Readiness pack (`readiness-pack/`)

Documents, not code: requirement-to-Stellar matrix, wallet-vendor matrix (trust-tagged), participant checklist, SEP-8 and contract-address note. Generated tables arrive with DTC-036; until then they are hand-written and dated 2026-10-31.

### 8. Error code registry

Validation/lookup: `NOT_A_PARTICIPANT`, `FORBIDDEN_ROLE`, `UNAUTHENTICATED`, `NOT_FOUND`, `VALIDATION`, `ALREADY_REGISTERED`, `CLIENT_ID_UNKNOWN`, `NOT_IMPLEMENTED`, `INVALID_TRANSITION` (409). Sandbox: `INSUFFICIENT_TOKENS` (transfers, overrides), `CAPTURE_NOT_YET`, `ALREADY_PAID`, `INVALID_REASON`. Precheck: the eight in section 2.2. Orders: `WALLET_NOT_COMPLETED`, `WALLET_FAILED_COMPLIANCE`, `DTC_AMOUNT_NOT_WHOLE_TOKENS`, `INVALID_QUANTITY`, `INSUFFICIENT_TOKENS`, `ONCHAIN_REVERTED`. Reconciliation: `UNMAPPED_WALLET`, `CREDIT_WITHOUT_POSITIONS`, plus the break codes of section 6.2. Core: `InvalidTransition`, `NotImplemented(<ticket>)`.

### 9. Open questions that stay rows (do not resolve in code)

1. **Contract address as Registered Wallet** (`wallet.contract-address-registrable`, unknown). It decides whether a DvP escrow, smart account or any Soroban contract can ever hold DTC tokens. DTC does not validate address text, so a C-address can be typed in; whether DTC's engine can mint to it, and whether the token side accepts it, are separate questions. DTC-028 measures the token side only. The answer from DTCC/SDF is user outreach (G-OUTREACH): the kit drafts the question.
2. **SEP-8 issuer approval server** (`distribution_control.sep-8-approval-fit`, inferred "poor"). See `readiness-pack/sep8-and-contract-wallets.md`. In short: the issuer of a DTC token is DTC's tokenization engine, which configures tokens itself, so a participant-run or third-party approval server has no natural place; SEP-8 is Active v1.7.4 last updated 2022-02-21 [P]; in the SDF repos checked only the demo wallet has client support (path-based check, weak [S]); no custody vendor with a raw-XDR path is evidenced to carry a SEP-8 flow. It could matter only if DTCC picks a classic SEP-8 regulated asset.
3. Token form, compliance mechanism, force-transfer mechanism, root-key holder, finality threshold, fee payer, CUSIP binding, event visibility, vendor certification: the `unknown` rows of `dtc-stellar`.

## Architecture

Principles (from docs/ARCHITECTURE.md): chain-neutral core with Stellar adapters; requirements are data; evidence over claims; conformance as code; no custody; testnet first; upstreamable by construction.

### Layout

```
dtc-kit/
  pnpm-workspace.yaml   packages/*  (this project is its own workspace; docs/decisions/ADR-0002 allows it: no ROOT workspace across projects)
  packages/
    profile-spec/       schema/*.schema.json, profiles/{dtc-generic,dtc-stellar}.json, loader, validator, resolve, weakestStatus
    core/               reducers (wallet, precheck, conversion, control, force-transfer, capture, cash allocation), ChainAdapter port
    sandbox/            mock DTC registry + HTTP shell + fake institutions + five scripted scenarios + docker-compose
    adapter-stellar-sac/    ChainAdapter for classic asset + SAC; capability matrix
    adapter-stellar-sep57/  ChainAdapter for SEP-57; capability matrix
    conformance/        ScenarioPack schema/types, catalogue (36), lint, runner stub, exported pack JSON
    reconciliation/     allocation of DTC's consolidated cash credit; holders-source seam; breaks
  readiness-pack/       documents
  scripts/              lint.ts, capture-fixture.ts (stub)
  fixtures/             captured data + *.provenance.json (none yet)
```

### Dependency graph (packages)

```
profile-spec ──► core ──► sandbox ──┐
     │            ├──► adapter-stellar-sac ──┤
     │            ├──► adapter-stellar-sep57 ┼──► conformance
     │            └──► reconciliation ───────┘ (test only)
     └─────────────────────────────────────────► conformance (lint, runner)
```

Rules: packages depend only on packages to their left; adapters depend on core's `ChainAdapter` port, never on each other or on the sandbox; the sandbox depends on the port, not on an adapter (the adapter is injected). Cross-package imports go through `exports` in `package.json` (`./src/index.ts`), run directly by Node 24 type stripping with no build step. `@sik/dtc-kit-*` names, private, unpublished.

External contracts (docs/ARCHITECTURE.md contract table):

| Artefact | Direction | File |
|---|---|---|
| `requirements-profile.schema.json` | owned here; consumed by core, sandbox, conformance, preflight-harness | `packages/profile-spec/schema/` |
| `ScenarioPack` | owned here; consumed by token-invariants, preflight-harness | `packages/conformance/schema/scenario-pack.schema.json` |
| `HoldersSnapshot` | consumed here, owned by holders-at-ledger; NOT redefined | `positionsFromHoldersSnapshot(unknown)` in reconciliation; shape per the holders-at-ledger SPEC referenced by the docs/ARCHITECTURE.md contract table |
| `NormalizedEvent` (Orbital) | adapt, do not redefine | event decoders (DTC-027) |

### Data flow

```
profile JSON ─► resolveProfile ─► ResolvedProfile ─► reducers read rows ─► Reduction{next, effects, trust}
                                          │                                   │
                                          └─► weakestStatus ─► TrustLabel ◄───┘
effects ─► sandbox registry ─► (optional) ChainAdapter.plan* ─► ChainActionPlan (unsigned)
                                                               └─► testnet submit (DTC-023/026, throwaway keys)
conformance: ScenarioPack + profile ─► gate on rows ─► run on sandbox/testnet ─► RunReport (labelled)
reconciliation: HoldersSnapshot(unknown) ─► positions ─► allocate(credit) ─► plan ─► breaks ─► report
```

### Decisions

1. **Reducers are pure, effects are data.** The sandbox and a real participant system execute the same effects differently; the adapter turns effects into chain plans. Keeps the state machines identical across chains and testable without a network.
2. **Profile rows, not constants.** Hours, statuses, whole-token rule, capture time are read from rows. A scenario's trust tag is computed from its rows, and a unit test enforces it, so a scenario cannot claim more certainty than the profile allows.
3. **Adapters plan, never sign.** `ChainActionPlan` is an unsigned description with signers and an `atomic` flag. Submission (testnet only) lives in a separate, later layer with runtime-generated throwaway keys.
4. **Own HTTP shape for the sandbox.** DTCC's API is login-gated and unread; copying its shape would be a guess presented as fact. The sandbox publishes `ROUTES` and says so in a header on every response.
5. **Two Stellar adapters because the token form is unknown.** `token.form` is a profile row with three candidates; the capability matrices make the trade-offs explicit (whole-token enforcement favours a contract token; Fireblocks custody favours classic).
6. **Reconciliation consumes, never redefines.** It takes `unknown` and validates against the producing project's schema.
7. **Strict schemas.** Ajv strict mode on 2020-12; `additionalProperties: false`; conditional rules for status via `if/then`. Strict mode caught three schema defects during scaffolding (missing `type` beside `minItems`, `required` without a declared property), which is why it stays on.
8. **No ESLint at scaffold.** `scripts/lint.ts` checks SPDX headers, ticket references and ticket-less TODOs; TypeScript strict flags (`noUncheckedIndexedAccess`, `erasableSyntaxOnly`, `verbatimModuleSyntax`) do the rest. A formatter/linter may be added by a ticket if the user wants one.
9. **Time and money.** Instants are ISO strings with offset; business-day logic uses `Intl` with `America/New_York` (never a fixed offset); tokens and cents are `bigint`; fractional quantity input is a string that is rejected.

### Failure model

- Unknown profile row: reported as `unknown`; scenarios gated on it are SKIPPED, never failed.
- Stub reached: `NotImplemented("DTC-NNN")`; the HTTP shell answers 501 with the ticket.
- Illegal transition: `InvalidTransition`, never a silent no-op.
- Allocation that cannot be done safely (unmapped wallet, credit without positions): refuse, do not guess.

## Tasks

Prefix `DTC-NNN`. Pick the lowest-numbered `TODO` whose dependencies are `DONE` (docs/AGENT_GUIDE.md). Estimates are `[E]` (half a day to two days of one agent session unless stated); none was measured. Every command is run from the repo root (`projects/dtc-kit`) after `pnpm install`.

Gate reminders: **G-DTCC** (rows `inferred`/`unknown` are labelled in every output), **G-OUTREACH** (agents draft, the user sends), **G-SECRETS** (testnet throwaway keys only, generated at runtime), **G-VALUE** (no mainnet writes), **G-LEGAL** (no hosted sanctions screening; the sandbox OFAC list is fictional).

### Index

| ID | Title | Deps | Status |
|---|---|---|---|
| DTC-000 | Scaffold (this repo state) | | DONE 2026-10-31 |
| DTC-001 | Profile CLI: validate, status counts, trust table | | DONE 2026-11-08 |
| DTC-002 | `trustLabel()` builder and labelled-output helper in core | | DONE 2026-11-08 |
| DTC-003 | Control-state restrictions read from the profile | 002 | DONE 2026-11-08 |
| DTC-004 | Wallet registration reducer and request validation | 002, 003 | DONE 2026-11-08 |
| DTC-005 | Transfer pre-check | 002, 003, 004 | DONE 2026-11-08 |
| DTC-006 | Re-verify every `published` generic row against its primary source | | TODO |
| DTC-007 | Conversion order reducer | 002, 004 | DONE 2026-11-08 |
| DTC-008 | Force-transfer reducer and root-wallet-use summary | 002, 004, 005 | DONE 2026-11-08 |
| DTC-009 | Record-date capture instant (DST-safe) and capture function | 002 | DONE 2026-11-08 |
| DTC-010 | Cash-allocation lifecycle reducer | 002 | DONE 2026-11-08 |
| DTC-011 | Sandbox registry: wallets, fake OAuth, profile route, sim hooks | 004, 005 | DONE 2026-11-08 |
| DTC-012 | Sandbox: conversion orders, transfers, precheck endpoints | 007, 011 | DONE 2026-11-08 |
| DTC-013 | Sandbox: control hooks, force transfer, root-wallet uses | 008, 011 | DONE 2026-11-08 |
| DTC-014 | Scripted scenario runner and the five scenarios in CI | 011, 012, 013 | DONE 2026-11-08 |
| DTC-015 | Sandbox: corporate actions (create, capture, pay) | 009, 010, 011 | DONE 2026-11-08 |
| DTC-016 | Sandbox: CSV exports | 011, 012 | DONE 2026-11-08 |
| DTC-017 | docker-compose verified and five scenarios via compose | 014 | BLOCKED(no docker on the build machine) |
| DTC-018 | Conformance runner and report (JSON, JUnit) | 001, 002 | DONE 2026-11-08 |
| DTC-019 | Implement sandbox scenarios SC-001..SC-008, SC-010, SC-011 | 014, 018 | DONE 2026-11-08 |
| DTC-020 | Spike: atomic clawback plus issuer payment on testnet | | DONE 2026-11-08 |
| DTC-021 | SAC adapter: offline action plans | 002, 020 | DONE 2026-11-08 |
| DTC-022 | Spike: whole-token enforcement (SAC 7 decimals, SEP-57 decimals 0) | | PARTIAL 2026-11-08 (SAC half done; SEP-57 decimals-0 half TODO) |
| DTC-023 | SAC adapter on testnet end to end | 021 | PARTIAL 2026-11-08 (plans submitted on testnet by the spike; live runner target TODO) |
| DTC-024 | Spike: SEP-57 semantics (forced_transfer vs frozen/paused, deny path) | | DONE 2026-12-03 (OZ 0.7.1 only; `fixtures/testnet/controls/sep57-semantics.json`) |
| DTC-025 | SEP-57 adapter: offline action plans | 002, 024 | DONE 2026-11-08 |
| DTC-026 | SEP-57 adapter on testnet end to end | 025 | DONE 2026-12-03 from a recording (`--target testnet-recorded`: SC-018 pass, SC-020 observed); no live runner target |
| DTC-027 | Event decoders for SEP-41/CAP-67, SAC admin ops and SEP-57 | 021, 025 | TODO |
| DTC-028 | Spike: contract (C) address as a registered wallet, token side | 023, 026 | TODO |
| DTC-029 | Spike: wallet-vendor capability refresh and outreach drafts | | TODO |
| DTC-030 | Implement remaining sandbox-level scenarios | 015, 019, 023, 026 | PARTIAL (12 of 13 done; SC-013 TODO) |
| DTC-031 | Profile diff and the DTCC-publication watcher | 001 | PARTIAL 2026-11-08 (diffProfiles done; watcher script TODO) |
| DTC-032 | Reconciliation: HoldersSnapshot mapping | holders-at-ledger SPEC (written) | DONE 2026-11-08 |
| DTC-033 | Reconciliation: allocation algorithm and property tests | 010 | DONE 2026-11-08 |
| DTC-034 | Reconciliation: break detection and report | 033, 016 | DONE 2026-11-08 |
| DTC-035 | Reconciliation: CLI, end to end with the sandbox, performance spike | 015, 032, 034 | PARTIAL 2026-11-08 (budget measured, e2e in demo:data; CLI TODO) |
| DTC-036 | Readiness-pack generator (matrices from data) | 001, 021, 025 | TODO |
| DTC-037 | Wallet-vendor scenario pack (@testnet) | 018, 023, 026 | TODO |
| DTC-038 | Spike: SEP-8 approval-server fit | | TODO |
| DTC-039 | ScenarioPack contract handover and ADR | 018 | TODO |
| DTC-040 | "DTCC published" runbook and rehearsal | 031 | TODO |
| DTC-041 | Build packages to JS + d.ts for npm publication (DEPLOY.md section 3) | | TODO |
| DTC-042 | Host the console and add the CI workflow (DEPLOY.md sections 2 and 5) | | TODO |

First five that can start immediately and prove the architecture end to end with thin real code: DTC-001, DTC-002, DTC-003, DTC-004, DTC-005 (profile CLI, trust labels, control semantics, wallet machine, transfer pre-check, all driven by the two profile files). DTC-006, DTC-020, DTC-022, DTC-024, DTC-029, DTC-038 are spikes or verifications that need no other ticket.

### Cross-project requests

- `holders-at-ledger`: resolved 2026-11-08. Its SPEC and `schemas/holders-snapshot.schema.json` now exist; dtc-kit reads the schema from the sibling checkout (or `DTC_HAL_SCHEMA`) and does not copy it.
- Programme docs: see "Requests for the programme docs" in the scaffold report (ADR for the ScenarioPack contract, DTC-039).

---

### Tickets

#### DTC-000 Scaffold
Status: DONE 2026-10-31. Packages compile, 25 tests pass, five scenarios exist as data, 36 scenarios catalogued, two profile files validate. Test: `pnpm check`.

#### DTC-001 Profile CLI
Status: DONE 2026-11-08. `pnpm profiles check|table`; counts 28 = 25 + 3 and 18 = 6 + 12; broken copy exits 1 naming `/rows/0`. Tests: `packages/profile-spec/test/cli.test.ts`.
- Deps: none. Files: `packages/profile-spec/src/cli.ts` (new), `package.json` script `profiles`.
- Do: `pnpm profiles check` validates every file in `profiles/`; `pnpm profiles table <profileId>` prints rows with status, confidence, source count; `--json`. Exit 1 on any schema problem.
- Accept: `pnpm profiles check` exits 0 and prints counts that match the files (at scaffold: dtc-generic 28 rows = 25 published + 3 inferred; dtc-stellar 18 rows = 6 inferred + 12 unknown); a broken copy of a profile exits 1 with the violated rule named. Test: `pnpm test` plus `pnpm profiles check`.

#### DTC-002 trustLabel
Status: DONE 2026-11-08. `trustLabel`, `label`, `rowValue` in `packages/core/src/trust.ts`; disclaimers deduplicated and joined.
- Deps: none. Files: `packages/core/src/trust.ts` (new), `types.ts`.
- Do: `trustLabel(profile: ResolvedProfile, rows: string[]): TrustLabel` using `weakestStatus`, profile id/version, joined disclaimers. `label(text, trust)` renders `[inferred] text (rows: ...)`.
- Accept: unit tests: unknown row id yields `unknown`; mix of published and inferred yields `inferred`; disclaimer text contains "not DTC-certified". Test: `node --test packages/core/test/trust.test.ts`.

#### DTC-003 Control-state restrictions
Status: DONE 2026-11-08. Effects read from the row; a missing control state blocks both ways, labelled unknown.
- Deps: 002. Files: `packages/core/src/control-state.ts`.
- Do: implement `restrictionFor` reading row `wallet.control-state-semantics`; Failed Compliance blocks inbound (row `token.transfer-only-to-registered-wallets`); Completed blocks nothing. `isChilled` over windows.
- Accept: table-driven test over all seven `WALLET_STATUSES`; every result carries a `TrustLabel` whose status is `inferred` for chill/lock states and `published` for Completed/Failed Compliance. Test: `node --test packages/core/test/control-state.test.ts`.

#### DTC-004 Wallet registration reducer
Status: DONE 2026-11-08. Every (status, event) pair tested; `validateRegistration` takes a `RegistrationDirectory` (SPEC 2.1 updated).
- Deps: 002, 003. Files: `packages/core/src/wallet-registration.ts`.
- Do: implement `reduceWallet` and `validateRegistration` per the comment: Completed needs `ofacCleared && onChainAllowlisted`; `ofac-failed` -> Failed Compliance with `allowlist-remove`; controls remember `statusBeforeControl`; invalid events throw `InvalidTransition`.
- Accept: tests for every event from every status (illegal ones throw), a property test that `release-control` after any control returns the prior status, client wallet without `clientId` rejected. Test: `node --test packages/core/test/wallet-registration.test.ts`.

#### DTC-005 Transfer pre-check
Status: DONE 2026-11-08. All eight reasons in SPEC order; processing window via Intl; `opts.dtcLedgers` for the bridge rule.
- Deps: 002, 003, 004. Files: `packages/core/src/transfer-precheck.ts`.
- Do: implement `precheckTransfer` producing every applicable reason (not just the first), `rawQuantity` fractional detection, cross-network hours via the processing-window row (use `Intl.DateTimeFormat` with `America/New_York`).
- Accept: tests for all eight reasons in `PRECHECK_REASONS`; result `trust` is the weakest of the rows of the reasons that fired, or of the rows consulted when allowed. Test: `node --test packages/core/test/transfer-precheck.test.ts`.

#### DTC-006 Re-verify the published generic rows
Status: TODO. Audit 2026-11-08 flagged this as the main honesty gap: the Overview tile, README and PITCH.md now say the 25 rows were read 2026-10-29 via discovery notes and are not re-verified. Do this before showing the rows to DTCC or an institution.
- Deps: none. Files: `packages/profile-spec/profiles/dtc-generic.json`, [Sources](#sources), new `fixtures/dtcc-pages/*` with provenance.
- Question: does each `published` row's statement match the primary source text today? Rows were copied from discovery notes dated 2026-10-29; only five were re-read at scaffold time (2026-10-31: product page SEP-41 tile, corp_actions_workflow Position Capture, conversion_orders fractional note, forced-reconversion note, reversion note).
- Method: public pages only via `curl` with a browser UA (no login, no WAF bypass). The SEC PDF returned 403 to curl in discovery and must not be worked around: use the copy the user saved or ask the user. Save page text with provenance through `scripts/capture-fixture.ts` (needs the web-page branch of DTC-020's script, or hand-run curl and record provenance by script).
- Decision rule: a row stays `published` only if a quoted sentence in the source supports every clause of `statement`. Otherwise narrow the statement or downgrade to `inferred` and add `basis`. Bump `version` and `retrievedAt`, set `via: "reread:<date>"`.
- Accept: `pnpm profiles check` passes; a table in [Sources](#sources) lists each row id with the quote and date; the `SEC NAL` rows are marked "not re-read" if the PDF was not obtainable. Test: `pnpm check`.

#### DTC-007 Conversion order reducer
Status: DONE 2026-11-08. Submit is `submitConversionOrder`; new effect `classic-position`; revert replay test nets to zero; out-of-hours hold labelled unknown (SPEC 2.3 updated).
- Deps: 002, 004. Files: `packages/core/src/conversion.ts`.
- Do: implement `reduceConversion` per comment (Pending Approval only with maker/checker; Declined for Failed Compliance wallet or fractional quantity; on-chain revert -> Failed with an effect list that reverses the classic movement; outside processing hours -> held).
- Accept: table tests for each (status, event); effects for a successful to-token are exactly one `mint` then one `audit`; revert yields no net supply change when effects are replayed against an in-memory ledger. Test: `node --test packages/core/test/conversion.test.ts`.

#### DTC-008 Force-transfer reducer
Status: DONE 2026-11-08. `requestForceTransfer` + reducer; new effect `root-wallet-use`; quarter summary on the ET calendar.
- Deps: 002, 004, 005. Files: `packages/core/src/force-transfer.ts`.
- Do: implement states Requested -> Planned -> Submitted -> Confirmed|Failed; refuse unregistered destination (reuse the pre-check); call `adapter.planForceTransfer` on `plan`; `summariseRootWalletUses` by quarter and reason.
- Accept: tests including "destination in Failed Compliance is refused" and "three uses over two quarters summarise correctly". Test: `node --test packages/core/test/force-transfer.test.ts`.

#### DTC-009 Record-date capture
Status: DONE 2026-11-08. DST boundary tests 2027-03-14 and 2027-11-07; maturity skips weekends and caller holidays.
- Deps: 002. Files: `packages/core/src/record-date-capture.ts`.
- Do: `captureInstant` returns 20:00 America/New_York on the record date as an ISO instant with offset (maturity: previous business day; use a US federal holiday list passed in, do not embed one). `capturePositions` calls a `PositionSource`.
- Accept: DST tests (2027-03-14 and 2027-11-07 boundaries and an ordinary summer and winter date); result label is `inferred` while the row is. Test: `node --test packages/core/test/record-date-capture.test.ts`.

#### DTC-010 Cash-allocation lifecycle
Status: DONE 2026-11-08. A received credit unequal to the expected one goes to Disputed CREDIT_MISMATCH.
- Deps: 002. Files: `packages/core/src/cash-allocation.ts`.
- Accept: legal path Announced -> CaptureTaken -> CreditExpected -> CreditReceived -> Allocated -> Reconciled; `dispute` from any state after CaptureTaken; maturity case cannot reach Reconciled without a `tokens-burned` audit effect. Test: `node --test packages/core/test/cash-allocation.test.ts`.

#### DTC-011 Sandbox registry, wallets, OAuth, sim hooks
Status: DONE 2026-11-08. Pure handler `src/app.ts` shared by the Node server and the browser; `MockDtcRegistry` with simulated clock and job queue.
- Deps: 004, 005. Files: `packages/sandbox/src/registry.ts`, `server.ts`, new `store.ts`.
- Do: in-memory registry composing core reducers; routes `/oauth/token`, `/v1/profile`, `/v1/wallets*`, `/v1/accounts/:p/balances|activity`, `/v1/sim/advance`, `/v1/sim/reset`. Fake OAuth issues opaque tokens for the four fake service accounts; wrong role -> 403.
- Accept: scenario `SBX-1-register-wallet` passes when run by hand with `curl`; `GET /v1/profile` returns row statuses. Test: `node --test packages/sandbox/test/wallets.test.ts`.

#### DTC-012 Sandbox conversion, transfers, precheck
- Deps: 007, 011. Accept: scenario `SBX-3-convert` steps pass (including the `1.5` refusal); `POST /v1/transfers/precheck` returns reasons plus trust label. Test: `node --test packages/sandbox/test/conversion.test.ts`.

#### DTC-013 Sandbox controls, force transfer, root-wallet uses
- Deps: 008, 011. Accept: scenarios `SBX-4-chill` and `SBX-5-force-transfer` pass; participant token on admin route -> 403. Test: `node --test packages/sandbox/test/controls.test.ts`.

#### DTC-014 Scripted scenario runner
Status: DONE 2026-11-08. `runScripted(urlOrTransport, scenario, profile?)`; five scenarios pass in-process and over HTTP.
- Deps: 011, 012, 013. Files: `packages/sandbox/src/scenarios/runner.ts`, `packages/sandbox/test/five-scenarios.test.ts`.
- Do: implement `runScripted` (placeholder substitution, fake OAuth per actor, subset body match, capture).
- Accept: `FIVE_SCENARIOS` all pass against an in-process server in CI. Test: `node --test packages/sandbox/test/five-scenarios.test.ts`.

#### DTC-015 Sandbox corporate actions
Status: DONE 2026-11-08. Capture runs as a clock job at 20:00 ET; one `credit-classic` per participant; maturity burns.
- Deps: 009, 010, 011. Do: `/v1/corporate-actions*`: announce interest or maturity, capture at 20:00 ET of the simulated clock, pay ONE consolidated credit per participant to its classic account, maturity burns tokens.
- Accept: a script announces an interest event with five wallets across two participants and each participant receives exactly one `credit-classic`. Test: `node --test packages/sandbox/test/corporate-actions.test.ts`.

#### DTC-016 Sandbox CSV exports
Status: DONE 2026-11-08. Four tables; round-trip test; first line states the columns are ours.
- Deps: 011, 012. Do: `Accept: text/csv` on wallets, balances, activity, conversion orders. Column layouts are OURS (the real ones are not recorded in the notes); record that in the CSV header comment and in [Specification](#specification-normative).
- Accept: round-trip test CSV -> parse -> equals JSON. Test: `node --test packages/sandbox/test/csv.test.ts`.

#### DTC-017 docker-compose verified
Status: BLOCKED(no docker on the build machine), unchanged 2026-11-08.
- Deps: 014. Do: on a machine with docker, `docker compose -f packages/sandbox/docker-compose.yml up --build`, fix the Dockerfile, pin and record the Stellar quickstart image tag and its flags (currently `[U]`), run the five scenarios against the container.
- Accept: `docker compose ... up -d && node packages/sandbox/scripts/run-five.ts http://localhost:8080` exits 0. Status BLOCKED(no docker) on the scaffold machine. Test: that command.

#### DTC-018 Conformance runner
Status: DONE 2026-11-08. Targets `sandbox` and `testnet-recorded` (live testnet is the spike script, not the runner; SPEC 5.2 updated). JSON + JUnit; CLI `pnpm conformance run`.
- Deps: 001, 002. Files: `packages/conformance/src/runner.ts`, new `bin.ts`.
- Do: `runPack` per its comment: filter by tags, gate on profile rows (`SKIPPED(unknown-field:<row>)`), `run-and-label` mode, catalogue-only -> `skipped not-implemented:<ticket>`, JSON report, JUnit. CLI: `pnpm conformance run --profile dtc-stellar --adapter stellar-sac --target sandbox`.
- Accept: running the catalogue reports 1 pass (SC-000), N skipped with reasons, and every line carries `trust`; report starts with the disclaimer. Test: `node --test packages/conformance/test/runner.test.ts`.

#### DTC-019 Implement first sandbox scenarios
Status: DONE 2026-11-08. Executable in `packages/conformance/src/implementations.ts` (browser-safe).
- Deps: 014, 018. Implement SC-001..SC-008, SC-010, SC-011 against the sandbox (chain-neutral, in-memory adapter). Flip `status` to `implemented` with `testFile`, re-run `pnpm export-pack`.
- Accept: `pnpm conformance run --target sandbox` shows 11 pass. Test: `pnpm test`.

#### DTC-020 Spike: atomic clawback plus issuer payment
Status: DONE 2026-11-08. Answer: yes. Ledger 5,621,476: one issuer-signed [clawback, payment] moved 10 A->B. Ledger 5,621,480: with B deauthorised the transaction failed with [op_success, op_not_authorized] and A kept 10. Holder signature played no part. Fixture `fixtures/sac-force-transfer/testnet-run.json`; replay test offline; matrix cells upgraded to P.
- Deps: none. Question: on Stellar testnet, can one transaction contain `clawback(A, n)` then `payment(issuer -> B, n)` signed only by the issuer, and does it fail atomically when B's trustline is deauthorised? Does the holder A's signature play any part?
- Method: `@stellar/stellar-sdk` ^17.3, throwaway keys generated at runtime and discarded, Friendbot on testnet, capture the transactions and results through `scripts/capture-fixture.ts` into `fixtures/sac-force-transfer/`.
- Decision rule: if both hold, the SAC `force-transfer` cell stays `composed` and DTC-021 builds the plan as one atomic transaction. If the transaction cannot be built or is not atomic, set the cell `none`, document the failure mode in `readiness-pack/requirement-to-stellar-matrix.md`, and raise the row `authorities.force-transfer-mechanism` as a blocker for the SAC form.
- Accept: fixtures plus provenance committed; matrix cell updated with evidence tag `P` and the testnet transaction hashes. Test: `node --test packages/adapter-stellar-sac/test/force-transfer.fixture.test.ts` (replays the fixture, no network).

#### DTC-021 SAC adapter: offline action plans
Status: DONE 2026-11-08. Seven plans with unsigned envelopes; `operationsFromPlan`; mainnet is a type error and a runtime throw.
- Deps: 002, 020. Implement the seven `plan*` methods returning unsigned `ChainActionPlan`s (steps, signers, preconditions, atomic flag, trust). Build XDR with `@stellar/stellar-sdk` only to prove well-formedness; never sign.
- Accept: a plan for force transfer has `atomic: true` and steps `[clawback, payment]`; a restrict plan names the flag change; a `network: "mainnet"` config is a type error and a runtime throw. Test: `node --test packages/adapter-stellar-sac/test/plans.test.ts`.

#### DTC-022 Spike: whole-token enforcement
Status: PARTIAL 2026-11-08. SAC half: a 0.5-token payment succeeded on testnet (ledger 5,621,491); SC-031 implemented. SEP-57 decimals-0 half (SC-032) TODO with DTC-024.
- Deps: none. Question: what does a 7-decimal SAC do with a 0.5-token payment, and does a SEP-57 token deployed with decimals 0 behave and display as whole tokens in the wallets and explorers we can reach read-only?
- Decision rule: if the SAC accepts fractions on-chain (expected), the cell `whole-token-enforcement` stays `none` and `token.whole-token-enforcement-stellar` stays `inferred`; if decimals-0 deployment of OZ's token is not possible, mark the SEP-57 cell `none` and record the blocker.
- Accept: fixtures + provenance; SC-031 and SC-032 implemented as testnet scenarios. Test: `node --test packages/conformance/test/whole-token.fixture.test.ts`.

#### DTC-023 SAC adapter on testnet end to end
Status: PARTIAL 2026-11-08. allowlist-add/remove, unrestrict, mint and force-transfer plans were submitted on testnet by the spike; SC-019 (observed) and SC-029 (pass) run from the recording via `--target testnet-recorded`. A live `--target testnet` runner path is not built.
- Deps: 021. Implement allowlist-add/remove, restrict, mint, force-transfer submission against testnet or the local quickstart with throwaway keys; implement SC-019, SC-029.
- Accept: `pnpm conformance run --adapter stellar-sac --target testnet --include @testnet` passes SC-019 and SC-029 and prints `@unknown` labels where rows are unknown. Test: that command (network required; `BLOCKED(network)` otherwise).

#### DTC-024 Spike: SEP-57 semantics
- Deps: none. Questions: (1) which OZ SEP-57 implementation and version deploys on testnet today; (2) `forced_transfer` from a frozen address, from a partially frozen address, while paused: allowed or rejected? (3) does `forced_transfer` run compliance hooks? (4) what does a transfer to an unverified recipient fail with?
- Decision rule: record observed behaviour as fixtures; set the matrix cells accordingly; do NOT choose a "right" answer: DTC's expectation is unknown. Update SC-020 to `observed`.
- Accept: `fixtures/sep57-semantics/*` with provenance; a table in `packages/adapter-stellar-sep57/README.md`. Test: `node --test packages/adapter-stellar-sep57/test/semantics.fixture.test.ts`.

#### DTC-025 SEP-57 adapter: offline plans
Status: DONE 2026-11-08. invoke_contract envelopes for forced_transfer, set_address_frozen, mint, burn; allowlist depends on the identity registry (no envelope, caveat). Since 2026-12-03 (kit M14) the freeze, unfreeze and force-transfer function names and arguments come from maker-checker's `buildControlAction`.
- Deps: 002, 024. Seven `plan*` methods, one `invoke_contract` step each with the SEP function name; `restrict` with `inbound:false, outbound:true` returns a plan with a caveat if inbound-only/outbound-only is inexpressible.
- Accept: plans reference `forced_transfer`, `set_address_frozen`, `mint`, `burn`, `pause`. Test: `node --test packages/adapter-stellar-sep57/test/plans.test.ts`.

#### DTC-026 SEP-57 adapter on testnet
- Deps: 025. Submit plans against a testnet deployment; implement SC-020 (observed), SC-018 for this adapter.
- Accept: `pnpm conformance run --adapter stellar-sep57 --target testnet` passes SC-018 and records SC-020. Test: that command (network required).

#### DTC-027 Event decoders
- Deps: 021, 025. Decode SEP-41/CAP-67 transfer/mint/burn, SAC admin ops (clawback, set_authorized), SEP-57 events into one `DtcEvent` union with a flag `adminAction`. May adapt ideas from the owner's `activity-ledger` decoder (own project; if code is copied, record it in `docs/THIRD_PARTY.md` as an internal reuse and ask the user first). Implement SC-021.
- Accept: decoder tests on captured fixtures; matrix cell `admin-events-distinguishable` updated with evidence. Test: `node --test packages/adapter-stellar-sac/test/events.test.ts`.

#### DTC-028 Spike: contract address as registered wallet (token side)
- Deps: 023, 026. Question: which of SAC `set_authorized` on a C-address, SEP-57 identity registration of a C-address, and a transfer to it, succeed on testnet? This bounds the token side only; DTC's willingness stays `unknown`.
- Decision rule: record outcomes in the matrix; leave `wallet.contract-address-registrable` `unknown`; write a one-page question for DTCC/SDF in `drafts/dtcc-questions.md` (the user sends it, G-OUTREACH).
- Accept: SC-030 produces an `observed` record. Test: `pnpm conformance run --include SC-030`.

#### DTC-029 Spike: wallet-vendor capability refresh and outreach drafts
- Deps: none. Re-read the vendor documents named in `readiness-pack/wallet-vendor-matrix.md` (public pages only), update the trust tags and dates, and draft (do not send) one short question per vendor in `drafts/`.
- Decision rule: a vendor claim without a primary technical document stays `[V]`; only a vendor doc that names the operation counts as supporting it.
- Accept: matrix rows have dated sources; `drafts/` contains one file per vendor. Test: `pnpm check` (docs link check script is part of DTC-036).

#### DTC-030 Implement the remaining sandbox-level scenarios
Status: PARTIAL 2026-11-08. Done: SC-008, SC-009, SC-012, SC-014..SC-017, SC-018 (sandbox), SC-022..SC-024, SC-027. Not done: SC-013 (testnet revert), SC-020, SC-018 with the SEP-57 adapter on testnet.
- Deps: 015, 019, 023, 026. SC-008, SC-009, SC-012..SC-018, SC-022..SC-024, SC-027.
- Accept: `pnpm conformance run --target sandbox` passes all non-`@testnet` implemented scenarios; only SC-020, SC-021, SC-030, SC-033, SC-034 remain observation-only. Test: `pnpm test`.

#### DTC-031 Profile diff and watcher
Status: PARTIAL 2026-11-08. `diffProfiles` done with tests; `scripts/watch.ts` (network) not built.
- Deps: 001. Implement `diffProfiles`; add `scripts/watch.ts` that GETs (read-only, browser UA, once, politely) the DTCC product page, the Learning Center TOC and `welcome.htm` (string "Stellar"), the SEC letter URL is NOT fetched by script (403 in discovery), and the three SEP files' version lines via `gh api`; writes `out/watch-<date>.json`.
- Accept: running twice yields an empty diff; a mocked change of the product-page tile is reported. Test: `node --test packages/profile-spec/test/diff.test.ts packages/conformance/test/watch.test.ts`.

#### DTC-032 Reconciliation: HoldersSnapshot mapping
Status: DONE 2026-11-08 (unblocked: holders-at-ledger published its SPEC and schema). Maps the golden mainnet capture robovac@65,290,900 losslessly; malformed input rejected with the schema error. 2026-12-03 (M16): both hashes are recomputed, the network must match the ledger id, and `holdersSnapshotPositionSource` answers only for the instant the snapshot proves; the testnet record-date run is `packages/dtc-kit-reconciliation/test/record-date.test.ts`.
- Do: read `projects/holders-at-ledger/SPEC.md` and its schema (path from the docs/ARCHITECTURE.md contract table), validate input with that schema, map holders to `CapturedPosition`, copy `ledgerSeq`, `supplyHash`. Do not redefine the shape.
- Accept: a fixture snapshot produced by that project maps with no lossy conversion; a malformed snapshot is rejected with its schema error. Test: `node --test packages/reconciliation/test/holders-source.test.ts`.

#### DTC-033 Allocation algorithm
Status: DONE 2026-11-08. 10,000 seeded cases; SHA-256 checksum via audited @noble/hashes 2.4.0 (G-CRYPTO).
- Deps: 010. Implement `allocateConsolidatedCredit` exactly as specified in its comment, plus `AllocationRefused`. Property tests with a seeded generator (no new dependency: write the 20-line PRNG).
- Accept: SC-025 and SC-026 pass; 10,000 random cases satisfy sum == credit, non-negative, order-independence, determinism of checksum. Test: `node --test packages/reconciliation/test/allocate.test.ts`.

#### DTC-034 Break detection
Status: DONE 2026-11-08. One fixture per break code; clean fixture has none.
- Deps: 033, 016. Implement `expectedCredit`, `diffPositions`, `reconcile`; breaks listed in `BreakCode`; never auto-fix. SC-028.
- Accept: each break code has a fixture that triggers it and none triggers on the clean fixture. Test: `node --test packages/reconciliation/test/breaks.test.ts`.

#### DTC-035 Reconciliation CLI, end to end, performance spike
Status: PARTIAL 2026-11-08. Spike: 91-134 ms for 10,000 wallets / 500 clients (five cold runs); SC-035 budget 1,000 ms. End to end corporate action + reconciliation runs in `pnpm demo:data`. `dtc-reconcile` CLI not built.
- Deps: 015, 032, 034. CLI `dtc-reconcile --books books.json --snapshot snap.json --credit credit.json [--dtc-balances balances.csv]` printing a report; end-to-end test against the sandbox corporate action. Spike: measure allocation time for 10,000 wallets / 500 clients on this machine and set the SC-035 budget from the measurement, not before.
- Accept: report JSON is stable across runs; SC-035 has a measured budget in its `then`. Test: `node --test packages/reconciliation/test/e2e.test.ts`.

#### DTC-036 Readiness-pack generator
- Deps: 001, 021, 025. `scripts/gen-readiness.ts` regenerates the generated tables in `readiness-pack/requirement-to-stellar-matrix.md` between `<!-- generated:start -->` and `<!-- generated:end -->` markers from the two profiles and the two capability matrices, and checks that every `[P]` link in the pack is a URL listed in a profile or in [Sources](#sources).
- Accept: running it twice changes nothing; changing a profile row status changes the matrix. Test: `pnpm gen:readiness && git diff --exit-code readiness-pack` (the user commits; use `diff` against a copy if not in git).

#### DTC-037 Wallet-vendor scenario pack
- Deps: 018, 023, 026. Implement SC-033 and SC-034 as a pack a vendor can run against their own test environment and a CLI that prints supported / not supported / not testable. Share the pack with `preflight-harness`.
- Accept: runs against a mock vendor in tests; output never claims DTC compatibility. Test: `node --test packages/conformance/test/vendor-pack.test.ts`.

#### DTC-038 Spike: SEP-8 approval-server fit
- Deps: none. Question: can a SEP-8 approval flow express "destination must be a registered wallet" for a payment, and which wallet or custody stacks can carry it? Use SDF's `stellar-demo-wallet` (read-only code reading) and the reference server docs; no contact.
- Decision rule: if no custody stack with a raw-XDR path is evidenced to support SEP-8 client flow, keep `distribution_control.sep-8-approval-fit` at "poor" and close; otherwise document the path in `readiness-pack/sep8-and-contract-wallets.md`.
- Accept: the readiness doc section is updated with dated evidence tags. Test: `pnpm check`.

#### DTC-039 ScenarioPack contract handover
- Deps: 018. Draft `docs/decisions/ADR-0005` text (in `drafts/`, since programme docs are not ours to edit) proposing the ScenarioPack format as a cross-project contract, with the schema path and an example pack for `token-invariants` and `preflight-harness`.
- Accept: draft exists; example pack validates. Test: `node --test packages/conformance/test/catalogue.test.ts`.

#### DTC-040 "DTCC published" runbook and rehearsal
- Deps: 031. Write `readiness-pack/publication-runbook.md`: what to do in order when DTCC publishes Stellar guidance (re-read, rewrite rows, bump versions, rerun conformance, diff report, announce what changed). Rehearse with a fake "published" copy of `dtc-stellar.json` in a temp dir.
- Accept: rehearsal transcript in the runbook; conformance reports show `unknown -> published` transitions in the diff. Test: `node --test packages/profile-spec/test/diff.test.ts`.

#### DTC-041 Build packages for npm publication
- Deps: none. Emit JS + `.d.ts` (tsc, `rewriteRelativeImportExtensions`) into `dist/`, point `exports` there, add `files`, `repository`, `publishConfig`; keep `./pure` and `./browser` entries. See DEPLOY.md section 3.
- Accept: `npm pack --dry-run` per package lists only dist, schema, profiles, packs; a scratch consumer imports each package on Node 24 without type stripping.

#### DTC-042 Host the console and add CI
- Deps: 041 for CI publish steps only. Static host for `web/dist`; GitHub Action as in DEPLOY.md section 5.
- Accept: hosted URL serves the build; CI runs `pnpm check`, the conformance run and the web build on every push. The user deploys (agents do not).

## Testing

### Strategy

1. **Schema tests** (`packages/profile-spec/test`): both profile files validate against the schema; negative tests prove each status rule rejects what it should; `dtc-stellar` may contain no `published` row (G-DTCC).
2. **Catalogue tests** (`packages/conformance/test/catalogue.test.ts`): the pack validates against its schema; every required row exists; every trust tag equals the weakest required row; ids contiguous; implemented scenarios point at real files; exported JSON is not stale.
3. **Smoke test** (`packages/conformance/test/smoke.test.ts`, scenario SC-000): the sandbox server boots on an ephemeral port, `/v1/health` returns the profile lineage and the disclaimer header, a protected route without a token answers 401, the package graph links, both adapters' capability matrices are total, every implemented scenario has an executable implementation.
4. **Reducer tests** (DTC-003..010): table-driven over every (state, event) pair; property tests for invariants (release restores prior status; allocation conserves the credit).
5. **Sandbox scenario tests** (DTC-014, 019, 030): the five scripted scenarios, then the catalogue, run in-process against the mock registry.
6. **Adapter fixture tests** (DTC-020..027): transactions and events captured from testnet are replayed offline; no test needs the network unless tagged `@testnet`.
7. **Testnet tests** (`@testnet`): throwaway keys generated at runtime, Friendbot-funded, never written to disk or logs (G-SECRETS). Excluded by default.
8. **Slow tests** (`@slow`): performance of reconciliation on 10,000 wallets.

Runs use Node's built-in test runner (`node --test`) with type stripping; there is no test framework dependency.

### Commands

```
pnpm test                                   # everything non-network
node --test packages/core/test/<file>.test.ts
pnpm export-pack                            # then re-run catalogue.test.ts
```

### Fixtures

Captured by script (`scripts/capture-fixture.ts`: `writeFixture`, `verifyFixture`), never by hand. Each fixture has a sibling `<name>.provenance.json` (format in `fixtures/README.md` and the `FixtureProvenance` type): script, source kind, URL, capture time, ledger numbers, network, sha256. No private data, no keys, no login-gated DTCC content. Page-text fixtures of public DTCC pages (DTC-006) are allowed; the SEC PDF is fetched only if the user supplies it.

### Local Stellar network

`packages/sandbox/docker-compose.yml` has an optional `stellar` service (profile `stellar`) that needs `STELLAR_QUICKSTART_IMAGE`. The image tag and its command-line flags are **[U]**: they were not verified because docker is not installed on the scaffold machine. DTC-017 records the verified tag here:

| Item | Value |
|---|---|
| Quickstart image tag | (unverified, set by DTC-017) |
| Flags | (unverified) |
| Friendbot URL (testnet) | https://friendbot.stellar.org (used 2026-11-08; Node needs IPv4-first on this machine, set in the spike script) |
| Horizon (testnet) | https://horizon-testnet.stellar.org |

### Test files (2026-11-08: 260 tests, all passing)

| Area | Files |
|---|---|
| Profiles | `profile-spec/test/{profile-schema,diff,cli}.test.ts` |
| Core | `core/test/{trust,control-state,wallet-registration,transfer-precheck,conversion,force-transfer,record-date-capture,cash-allocation}.test.ts` |
| Sandbox | `sandbox/test/{five-scenarios,routes,corporate-actions,csv}.test.ts` (five scenarios also over HTTP) |
| Adapters | `adapter-stellar-sac/test/{plans,force-transfer.fixture}.test.ts` (fixture replay, no network), `adapter-stellar-sep57/test/plans.test.ts` |
| Conformance | `conformance/test/{catalogue,smoke,runner,scenarios}.test.ts` |
| Reconciliation | `reconciliation/test/{allocate,breaks,holders-source}.test.ts` (10,000 seeded cases; golden holders-at-ledger snapshot, skipped if that checkout is absent) |

### What is NOT tested (2026-11-08)

Docker build/compose; SEP-57 on any network; a live runner target against testnet (the spike script is run by hand); the web console has no automated UI tests (checked by hand in Chrome at 1440 px and 390 px, both themes).

## Risks

Gates from docs/GATES.md, status 2026-10-31: G-DTCC (Stellar rows `inferred`/`unknown`; generic rows `published`), G-LEGAL (closed for hosted anything; open for libraries and local-first tools), G-VALUE closed, G-SECRETS applies, G-LICENCE (nothing copied), G-OUTREACH (agents draft), G-NOVELTY (see PRIOR-ART), G-ZK/G-CRYPTO (not touched).

### Top risks

| # | Risk | Likelihood / impact [E] | Mitigation | Gate |
|---|---|---|---|---|
| R1 | DTCC publishes Stellar requirements that contradict an `inferred` row (token form, address binding, force-transfer mechanism) | Medium / High | Rows are data with `candidates`; scenarios are gated on rows and tagged by weakest row; two adapters; DTC-040 runbook | G-DTCC |
| R2 | The spec never becomes public (checklists and guides are login-gated): the kit stays "DTC-shaped" forever and cannot certify | Medium / High | Treat the kit as readiness + vendor tooling, not certification; choose a design partner (wallet/custody vendor) early | G-DTCC |
| R3 | Misread as an official or compatible tool; a vendor or participant relies on it as DTCC's | Medium / High | Fixed disclaimer in every output, header on every HTTP response, profile `disclaimer` required by schema; fictional institutions with "(FICTIONAL)" names | G-DTCC, G-LEGAL |
| R4 | Rows copied from discovery notes are stale or wrong; only five clauses were re-read at scaffold | Medium / Medium | DTC-006 re-verify; `via` field records provenance; downgrade rule | G-DTCC |
| R5 | Stellar facts in the SAC matrix were all from notes at scaffold. 2026-11-08: six cells now P from the recorded testnet run (atomic clawback+payment, allowlist, deny codes, mint, burn, fractional payment); freeze direction, global pause and SAC contract-call errors are still I/S/U | Low / Medium | Remaining cells need their spikes (DTC-023 live path, DTC-027, DTC-028) | G-NOVELTY |
| R6 | Absorb risk: SDF, OZ, Concord, Fireblocks/Taurus or DTCC itself build the same thing (SDF adopts audited, live, neutral work; DTCC has the real certification environment) | Medium / Medium | Small, vendor-neutral, upstreamable packages (profile schema, ScenarioPack, matrices); offer pieces upstream rather than a platform | |
| R7 | Demand is unproven: no buyer, price or willingness to pay observed; participants cannot hold Stellar DTC tokens before DTCC opens Stellar to testing (plausibly Q1 2027 [I]) | High / High | Stage-gate (user decision after M1/M2); first customers are vendors, not participants; demand gate before large investment | |
| R8 | Sanctions-screening exposure: the sandbox "OFAC" feature might be mistaken for a screening service | Low / High | Only a fictional hard-coded list id; no real list fetched or shipped; no hosted service | G-LEGAL |
| R9 | Reconciliation depends on `HoldersSnapshot`; its schema can change (minor bump changes the `$id`) | Medium / Low | 2026-11-08: mapping validates against the holders-at-ledger schema read from disk, no copy; a schema change fails validation loudly | |
| R10 | Interpreting chill/lock semantics wrongly (only the names are public) | Medium / Medium | Row `wallet.control-state-semantics` is `inferred`; scenarios SC-015..017 tagged `@inferred` | G-DTCC |
| R11 | SEP-57 and SEP-41 are Draft and moving (v0.4.0 updated 2026-09-08; v0.5.2 updated 2026-08-24) | High / Low | Watcher DTC-031; matrices record the version read | |

### Unverified (2026-11-08)

- docker-compose and the Dockerfile were not run (no docker on the machine). Quickstart image tag and flags unknown.
- SEP-57 behaviour (freeze x forced_transfer x pause, decimals 0) is not observed; the SEP-57 adapter only plans.
- A live `--target testnet` path in the runner does not exist; testnet evidence is one recorded spike run (2026-11-08), replayed.
- `published` generic rows other than the five re-read on 2026-10-31 are as recorded in discovery notes dated 2026-10-29 (DTC-006).
- The SEC no-action letter was not opened by this project (403 to curl in discovery; not worked around).
- The reconciliation maths is tested (property tests) but not independently reviewed.
- R11 new: the sandbox's chill, lock and out-of-hours behaviour is our reading; every output built on it is labelled inferred or unknown.

### Open questions for the user

1. Go/no-go on Phase 1 scope (docs/ROADMAP.md decision point 1), given R7.
2. Who contacts DTCC/SDF about the contract-address question and the token form? Drafts: DTC-028 (`drafts/dtcc-questions.md`), DTC-029 (vendors). Agents never send (G-OUTREACH).
3. Is a wallet or custody vendor the intended first design partner (discovery recommends it), and which?
4. Should a linter/formatter be added (none configured)?
5. Can the user supply the SEC no-action letter PDF for DTC-006 (sec.gov blocks curl)?
6. ADR for the ScenarioPack contract (DTC-039) belongs in programme docs: approve?

### What would make us stop

- DTCC states publicly that participants/wallet vendors must use only DTCC-provided test tooling and certification, with no third-party readiness tooling: then pivot to vendor-side conformance only.
- DTCC picks a token form the profile cannot express (a structural schema gap): redesign the profile, not the code.
- A prior-art search (PRIOR-ART.md, rerun before any "first" claim) finds an adopted, maintained equivalent: contribute upstream instead of building.
- Legal advice that the sandbox or reconciliation module creates exposure (G-LEGAL).
- No design partner and no DTCC movement by the end of M2, per the user's call.

## Prior art

Searched 2026-10-31 (read-only; GitHub API search, `gh api`; discovery notes re-checked where cheap). Weak evidence: GitHub search is keyword-based, misses Meridian-week hackathon repos and unindexed work, and ignores vendor private repos. Per G-NOVELTY this file must be re-run before anyone writes "first", "novel" or "nobody has built". Novelty here would mean "novel on Stellar".

### Searches run (created >= 2026-01-01 unless stated)

| Query | Hits | Relevant |
|---|---|---|
| "dtcc stellar" | 0 | |
| "dtcc tokenization" | 2 | `blocknetics/rwa-tokenization` (ERC-3643, Ethereum, 0*, no licence), `JamesTsetsekas/digital-securities-settlement` (Ethereum DvP, 0*): not Stellar, not a readiness kit |
| "mock dtcc" | 1 | `zainmorshed/dtcc-mock-service`: a password-expiry mock, unrelated |
| "sep-57 conformance", "sep-8 conformance", "t-rex stellar conformance", "stellar regulated asset test suite" | 0 | |
| "sep-41 conformance" | 2 | `Estamora-Soroban-Layers/estamora-contracts`/`-sdk` (Apache-2.0): escrow and a pre-flight simulation engine, not DTC |
| "dtc participant wallet", "dtc tokenization sandbox", "stellar institution sandbox mock", "tokenization sandbox institution simulator stellar" | 0 | |
| "stellar clawback forced transfer", "stellar allowlist trustline authorize" | 0 | |
| "record date holders snapshot stellar" | 0 | |
| "stellar t-rex compliance" | 1 | `Galmanus/vineland-stellar` (post-quantum compliance module for OZ T-REX, 0*, no licence): a module, not conformance |
| Earlier (discovery, 2026-10-29): "registered wallet allowlist stellar", "DTC participant wallet" | 0 | |
| Stellar org issues for "DTCC" in stellar-protocol, stellar-docs, OZ stellar-contracts, stellar-core | 0 | discovery note |

One query ("registered wallet allowlist stellar") timed out on 2026-10-31 and was not repeated; the discovery run's 0 is the only evidence.

### Adjacent work (what exists, what it misses)

| Project | Last push / licence | Covers | Misses for dtc-kit |
|---|---|---|---|
| `salkimos/Stellar-Preflight` | 2026-10-08 / MIT | ~31 typed receive-check codes for G/M/C destinations, SAC, SEP-41 simulation | No DTC registered-wallet semantics, no SEP-8, no SEP-57 allowlist reads; 0* (per discovery note screen_H_P054) |
| `StellaGate/stellagate` (`stellagate-core`) | 2026-10-19 / Apache-2.0 | ok/warn/block reasons for memo, trustline, SAC | Same gaps; no custom SEP-41 tokens |
| `GautamBytes/stellar-check`, `Eldren-cmd/stellar-send-guard`, `cyber-dawg/portcullis-client` (SEP-8 client) | 2026-09/10 | classic receive checks; SEP-8 client | Not DTC; 0* each |
| `useconcord/concord` | 2026-10-26 / MIT | Issuer-side reconciliation, BENJI run; read-only by design (ADR) | Issuer side, not participant allocation; may add participant features (absorb risk R6) |
| OpenZeppelin `stellar-contracts` (`rwa`, SEP-57 implementation) | 2026-10-24 / MIT | The T-REX token, compliance modules, RWA Wizard | No conformance for DTC rules; generic access-control viewer only |
| SDF `stellar-demo-wallet` | | SEP-8/24/31 test flows | Demo only |
| Canton: LocalNet, cn-quickstart, Denex Localnet (8.5M CC), BitDynamics DevKit (1.9M CC) | | Participant simulators with fake institutions | Canton only; the idea source, not a Stellar competitor |
| DTCC's own PSE environment | | Real pre-production | Participants only; login-gated; the kit cannot replace it, only prepare for it |
| Vendor onboarding bundles: IntellectEU (Canton), Fireblocks, Blockdaemon "Tokenization Starter Kit" | | Node ops, allowlist registration tooling, key custody | Canton only; reconciliation and corporate-action handling not described as vendor deliverables (discovery) |

### Verdicts (from discovery, re-checked read-only today where cheap)

- Participant-simulator sandbox with fake institutions on Stellar: no repo found today; discovery also found none. Weak evidence; consistent.
- Issuer-config linter + conformance suite: PARTIAL in discovery (Assay, Recon overlap, not re-checked today). This project does NOT target the linter for DTC tokens (DTC configures them).
- Participant-side allocation of DTC's consolidated credit: no equivalent found; incumbents (Broadridge etc.) are chain-agnostic and may cover it for large participants (discovery).

### Not searched

SDF org repos beyond the issue searches above; OpenZeppelin issues/PRs; vendor private repos and docs; npm and crates.io for this topic; X/LinkedIn/Discord; DTCC GitHub (if any); repos created before 2026-01-01; non-English repos; Meridian-week hackathon submissions (Devpost). The G-NOVELTY gate is NOT satisfied for any "first" claim: do not make one.

## Sources

Trust tags: [P] primary, [S] secondary, [V] vendor, [I] inference, [E] estimate, [U] unverified. Map of discovery notes: `../../docs/SOURCES.md`. Notes are research output, not truth; every note ends with "what I did not check".

### Discovery notes used (`../../../zero-to-one-discovery/notes/`, i.e. `/home/ezedikeevan/Desktop/blockchain/stellar/zero-to-one-discovery/notes/`)

| Note | Date | Used for |
|---|---|---|
| `dtc_participant_package_and_requirements.md` | 2026-10-29 | PRIMARY INPUT. Sections 2.3 (requirement tables W1-W10, T1-T9, O1-O5) -> profile rows; 2.4/2.6 -> Stellar rows; 3 -> primitive mapping; 4 -> architecture and profile fields; 5 -> blocking analysis; 6 -> vendor table |
| `meridian_dtcc_update.md` | 2026-10-29 | DTCC FAQ facts (detokenise before record date, free-of-value), Protocol 30 dates, networks live |
| `institutional_onboarding_screen.md` | | Onboarding steps, SEP-8 and token-model choices, wallet/custodian lag |
| `institutional_tooling_gaps.md` | | Needs matrix: SEP-8 server/client gaps, participant books gap, vendor state |
| `canton_playbook.md`, `canton_vs_stellar_gap_map.md` | | Sandbox-with-fake-institutions idea (item 2), wallet checklist template |
| `corporate_action_payout_engine.md` | | Why an issuer payout planner does not apply to DTC tokens; participant allocation reframe |
| `sdf_adopt_vs_build.md` | | Adoption evidence: audited, open source, live, neutral, repeat partner |
| `screen_H_P054.md` | 2026-10-31 | Receive-check prior art, SAC error codes (e.g. 'balance is deauthorized' #11), contract-address facts |
| `IDEA_REGISTER.md` section C0 | 2026-10-29 | Strategy shortlist rows 1 (DvP standard, deferred), 2 (participant simulator = this project), 3 (linter/conformance) |

### Primary sources behind profile rows (URLs also inside the profile files)

| Source | Tag | Read by whom, when |
|---|---|---|
| SEC no-action letter to DTC, 2025-12-11 (Preliminary Base Version) https://www.sec.gov/files/tm/no-action/dtc-nal-121125.pdf | P | Discovery agent 2026-10-29 via a saved copy (403 to curl; not worked around). NOT opened at scaffold |
| DTCC tokenization hub FAQ https://www.dtcc.com/products-and-services/digital-assets/tokenization/hub | P | Discovery 2026-10-29 |
| DTCC tokenization product page https://www.dtcc.com/products-and-services/digital-assets/tokenization | P | Discovery 2026-10-29; **re-read at scaffold 2026-10-31: tile "Token standard SEP-41", sentence "Stellar (SEP-41) and Arc from Circle (ERC-20) are anticipated in 2027"** |
| DTCC Tokenization Service At-a-Glance PDF https://communications.dtcc.com/rs/669-QIL-921/images/DTCC%20Tokenization%20Service%20At-a-Glance.pdf | P | Discovery |
| DTCC L1/L2 evaluation framework (updated 2026-08-12) https://files.dtcc.com/download/assets/evaluation-framework-l1-l2-blockchain-networks.pdf/8e9c53b2965e11f19a98ca3087bcb34c | P | Discovery |
| DTCC Learning Center help pages `https://dtcclearning.com/helpfiles/dda/tokenization_service/Content/Topics/tokenization_srvc/{welcome,register_wallets,register_a_wallet,accounts_oct_rev,conversion_orders,corp_actions_overview,corp_actions_workflow,service_accounts,members,glossary}.htm` | P | Discovery 2026-10-29; `corp_actions_workflow.htm` and `conversion_orders.htm` re-read 2026-10-31 (8:00 pm ET Position Capture sentence; "does not allow fractional tokens"; forced reconversion note) |
| SEP-41 Soroban Token Interface, Draft v0.5.2 (updated 2026-08-24) https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0041.md | P | Header and `transfer(from, to: MuxedAddress, amount)` read 2026-10-31 via `gh api` |
| SEP-57 T-REX, Draft v0.4.0 (updated 2026-09-08) https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0057.md | P | Function list read 2026-10-31 via `gh api` |
| SEP-8 Regulated Assets, Active v1.7.4 (updated 2022-02-21) https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0008.md | P | Header read 2026-10-31 |
| SDF docs: control asset access https://developers.stellar.org/docs/tokens/control-asset-access ; anatomy of an asset https://developers.stellar.org/docs/tokens/anatomy-of-an-asset | S | URLs return 200 on 2026-10-31; content cited via the discovery notes' local mirror, not re-read |
| Vendor documents (Fireblocks help, BitGo docs, Taurus CAPITAL, Blockdaemon docs) | V / P (docs) | See `readiness-pack/wallet-vendor-matrix.md` |

### Not read (login-gated or blocked)

DTCC API Reference Guide, Wallet Solution Provider Connectivity Guide, Onboarding Checklist, Client Readiness Checklist (Canton and Besu), launch Q&A deck, Tear Sheet and Roadmap; the DTCC Technical Readiness checklist on the Canton page (Google sign-in). sec.gov by curl (403). Fireblocks support page HTML (403 to curl/WebFetch in discovery; text came through the public Help Center JSON endpoint, flagged there as a possible workaround). None of these were accessed by the scaffold.

### Re-verification table

Filled by DTC-006: one line per `published` row with the supporting quote and date.

## Deploy and publish checklist (later phase)

Nothing here has been deployed or published (2026-11-08). This is the list to make it mechanical. The user deploys and publishes; agents do not (G-OUTREACH).

### 1. What must never happen

- **No mainnet.** Adapters reject any network other than `testnet` or `local` at compile time and at runtime (G-VALUE). Do not add a mainnet config, do not fund a mainnet account, do not point `testnet-spike.ts` at another Horizon.
- **No keys in the repo, CI secrets or images** (G-SECRETS). The spike generates throwaway testnet keys at runtime and discards them; nothing to configure.
- **No real sanctions data, no hosted screening, no custody** (G-LEGAL). The sandbox "OFAC" list is a fictional id.
- **No wording of DTC compatibility or certification** anywhere (G-DTCC). Keep "DTC-shaped, not DTC-certified" on every surface, the `x-dtc-kit-disclaimer` header on every sandbox response, and fictional names.
- **No login-gated DTCC material** in profiles, fixtures or docs.

### 2. Static console (`web/`)

| Item | Value |
|---|---|
| Build | `pnpm install && pnpm demo:data` (repo root), then `cd web && pnpm install --ignore-workspace --frozen-lockfile && pnpm build` |
| Output | `web/dist/` (static; relative asset paths, `base: './'`; hash routing, so any static host works, no rewrites) |
| Size | about 0.7 MB JS (177 kB gzipped), 41 kB CSS, bundled Geist fonts; no runtime network requests |
| Env vars | none |
| Host | any static host (GitHub Pages, Cloudflare Pages, Netlify, S3 + CDN). Set `Cache-Control: no-cache` on `index.html` |
| Before publishing | re-run `pnpm demo:data` so the provenance date is current; check both themes and 375 px width; run the DESIGN.md pre-flight |

### 3. npm packages

Currently `private: true` under `@sik/*`. To publish, per package: remove `private`, choose the scope, add `files`, `repository`, `publishConfig.access`, and a build step, because the packages ship TypeScript sources run by Node type stripping (consumers on Node >= 22.18 can import `.ts` only from their own code, not from `node_modules`). Plan: emit JS + `.d.ts` with `tsc` (`rewriteRelativeImportExtensions`) into `dist/` and point `exports` there.

| Package | Publish? | Notes |
|---|---|---|
| `@sik/dtc-kit-profile-spec` | yes | schema + profiles + loader; `./pure` entry is browser-safe |
| `@sik/dtc-kit-core` | yes | state machines and the ChainAdapter port; no I/O |
| `@sik/dtc-kit-sandbox` | yes | `./browser` entry (registry, handler, scenarios) and Node server |
| `@sik/dtc-kit-adapter-stellar-sac` | yes | depends on `@stellar/stellar-sdk` 17.4.0 |
| `@sik/dtc-kit-adapter-stellar-sep57` | after DTC-026 | plans not yet run on testnet; publish with that stated in the README |
| `@sik/dtc-kit-conformance` | yes | runner, CLI (`bin` to add), pack JSON and schema |
| `@sik/dtc-kit-reconciliation` | after review | allocation maths should get an independent review before a participant relies on it; `holders-source` reads the holders-at-ledger schema from disk (set `DTC_HAL_SCHEMA`) |

Also publish `packages/conformance/packs/dtc-kit-readiness.pack.json` and `schema/scenario-pack.schema.json` as stable URLs (cross-project contract; ADR draft is DTC-039).

### 4. Sandbox container

`packages/sandbox/Dockerfile` and `docker-compose.yml` exist but have **never been built** (no docker on the build machine, DTC-017). On a machine with docker: `docker compose -f packages/sandbox/docker-compose.yml up --build`, then `pnpm conformance run` style checks via `node -e` against `http://localhost:8080` (or `runScripted("http://localhost:8080", ...)`). Env vars: `PORT` (default 8080), `HOST` (default `127.0.0.1`; the container must set `HOST=0.0.0.0`), `DTC_PROFILE` (`dtc-stellar` default, or `dtc-generic`). Pin the image digest before publishing.

### 5. CI (GitHub Action, to add)

```yaml
# .github/workflows/dtc-kit.yml (sketch)
jobs:
  check:
    runs-on: ubuntu-latest
    defaults: { run: { working-directory: projects/dtc-kit } }
    steps:
      - uses: actions/checkout@v4
      - uses: pnpm/action-setup@v4
        with: { version: 10.22.0 }
      - uses: actions/setup-node@v4
        with: { node-version: 24 }
      - run: pnpm install --frozen-lockfile
      - run: pnpm check
      - run: pnpm conformance run --junit conformance.xml
      - run: cd web && pnpm install --ignore-workspace --frozen-lockfile && pnpm build
```

Do not run `pnpm testnet:spike` in CI by default (network, Friendbot rate limits); run it manually and commit the new fixture.

### 6. Testnet objects

There are no long-lived testnet contract ids. The recorded run (`fixtures/sac-force-transfer/testnet-run.json`) used a throwaway issuer and holders created on 2026-11-08 (asset `SBXTKN`, issuer `GDXRG7AWR6F6VAGFNCJMINZLPPDQK2X7AQRGDZQHUKCRZ6ZY5EBMPPMI`). Testnet resets periodically; after a reset the explorer links in the console stop resolving while the fixture (hashes, ledgers, envelopes) stays valid evidence of what happened. Re-run `pnpm testnet:spike` and `pnpm demo:data` to refresh.

### 7. Before any public launch

- Re-run the prior-art search (PRIOR-ART.md) and keep "no first/novel claims" (G-NOVELTY).
- DTC-006: re-verify every `published` generic row against its primary source, or downgrade it.
- Legal review of the wording and of the sandbox's fictional sanctions feature (G-LEGAL).
- Decide licence notices for bundled fonts (SIL OFL 1.1) and icons (MIT) in the console's About text.
