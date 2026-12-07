# maker-checker (`@sik/maker-checker`, ticket prefix MKR)

> Part of the [Issuer Readiness Kit](../../README.md). Written for the standalone project: see [how to read paths](../README.md#reading-the-per-tool-documents).

## Commands in this repository

Run from the repository root. Further down, the commands are as written for the standalone project; read their paths as the [docs index](../README.md#reading-the-per-tool-documents) explains.

```sh
pnpm mkr policy validate fixtures/maker-checker/policies/example-treasury.policy.json
pnpm mkr audit verify fixtures/maker-checker/testnet/e2e-audit.jsonl
pnpm mkr:contract:test        # the demo SEP-57 token (contracts/rwa-demo)
```

Demo only: testnet, unaudited, never holds keys.

**DEMO-ONLY. Testnet only. Not audited. Holds no long-lived keys. Not a signer, not a wallet, not a custodian.**

A headless **policy and audit layer for multi-party Soroban authorisation**. It sits on top of existing signers (wallets, KMS/HSM, custody APIs, or a UI such as `tupui/stellar-stratum` through XDR hand-off) through an adapter interface, and provides:

1. `PolicyDoc`: canonical JSON (RFC 8785 subset) with a content hash; roles maker / checker / admin; thresholds; spend limits; contract and function allow-lists; time windows; expiry.
2. An approval state machine `proposed -> approved -> signed -> submitted | rejected | expired | cancelled` with separation of duties: a maker can never approve their own request, nobody counts twice, and (if the policy says so) the maker cannot contribute a signature.
3. Collection of the Soroban authorisation entries that addresses other than the transaction source must sign, each checked against the plan, then enforce-mode simulation (the case Stratum refuses today).
4. An append-only, hash-chained audit log; request state is rebuilt from the log alone.
5. SEP-57 control-action builders (freeze, unfreeze, forced_transfer, pause, unpause).
6. An HTTP API (`openapi/openapi.yaml`), a CLI (`mkr`), and a web approval console (`web/`) that is a client of that API.

**Limit you must not forget:** this layer's rules are enforced off-chain, by this software. Anyone holding a signing key can bypass it. It records who proposed and approved what, in a tamper-evident log; it does not replace on-chain controls. See [Specification](#specification-normative) section 0 and [Risks](#risks) ("Review before anyone holds keys").

## Status (2026-11-08)

| Area | State | Evidence |
|---|---|---|
| Canonical JSON, policyHash (MKR-001) | Working | 41 vectors; byte-equal to an independent Python reference on the example policy and 300 generated documents |
| PolicyDoc parser and validator (MKR-002) | Working | all 20 invalid fixtures give their code; fails closed |
| Policy evaluation (MKR-003) | Working | 31 table cases, every deny reason, determinism under shuffling |
| Approval state machine, SoD S1-S4 (MKR-004/006) | Working | transition tests, 10,000-sequence property test, SEP-53 tamper tests |
| Audit log, file store, export (MKR-007/008/024) | Working | tamper-class tests, two-process conflict test, golden CSV |
| Auth plan, share verification, merge, assembly (MKR-010..013, 015) | Working for single-node entries | offline tests per failure mode; testnet run |
| SEP-57 builders (MKR-017) | Working | names and order checked against OZ stellar-tokens 0.7.1; freeze executed on testnet |
| Service, HTTP API, CLI, submitter (MKR-009, 025..027) | Working | full flow over HTTP in tests; projection rebuild identical; mainnet submit refused |
| Testnet end to end (MKR-031) | Recorded | `fixtures/testnet/e2e-run.json`: 20 steps, 8 refusals, freeze tx in ledger 5,622,041, `is_frozen = true` |
| Demo RWA token (MKR-036) | DEMO-ONLY | `contracts/rwa-demo`, OZ 0.7.1 wrapper, freeze/pause path only |
| Web console (MKR-038) | Builds, checked in a browser | recorded run, live console (re-driven end to end after the audit fixes: freeze tx `87775496…f233a7`, testnet ledger 5,628,989, `is_frozen = true` read back; S3 refusal shown), policy editor, audit tamper demo. No horizontal overflow at 375, 390 or 414 px on any view |
| Re-plan on expiry (MKR-014) | Partial | re-plan exists; approval invalidation on digest change not tested |
| Multisig G accounts, delegates entries (MKR-016, MKR-040) | Not yet | single-key accounts only; delegate entries refused at assembly |
| SEP-43 wallet, KMS, XDR hand-off adapters (MKR-019..022) | Not yet | stubs throw `NotImplemented` with the ticket id; the demo uses a labelled wallet simulator |
| Custody API adapter (MKR-023) | BLOCKED | vendor access (G-OUTREACH) |
| Checkpoints/anchoring, fuzzing, OpenAPI conformance suite (MKR-032, 030, 029) | Not yet | anchored-head verification exists; no anchor implementation |
| Threat model, runbook, review package (MKR-028, 034, 033) | Not yet | MKR-033 BLOCKED on G-LEGAL |

### Fixed after the independent audit (2026-11-08)

Policy view overflow on phones; "refused before any signature" wording (now "scripted attempts, each refused, none reached the chain"; two had a key sign first); `/demo/*` wallet routes now run after bearer authentication, and the server refuses a foreign Host header (DNS rebinding) and a foreign browser Origin; `mkr serve --tokens <map.json>` for caller identity, with a startup warning when absent and a note when `--rpc` is missing; a second G-VALUE guard in `createRpcSubmitter`; friendbot retry and timeout, `--network-family-autoselection-attempt-timeout` in the demo scripts, retries for account reads and simulation on the flaky shared testnet RPC; Live tab CORS for ports 4173-4182 and 5173-5182; a Live console bug where proposing while another request was selected snapped the selection back (approvals landed on the wrong request).

### Known limits (not fixed)

- `mkr serve` without `--tokens` has no caller identity; maker, approver and cancel identities are trusted as sent (SEP-53 approval attestations still bind a key). Local development only.
- The demo wallet simulator signs for any local process that passes the Host, Origin and `demo:<principal>` checks. Run `demo:serve` on your own machine only.
- The `--allow-mainnet-submit` flag still exists as a human opt-in (second guard added; the flag is not compiled out).
- `pnpm audit --prod` did not complete in the audit sandbox (registry timeouts); dependency advisories are unchecked. The committed `rwa-demo.wasm` was not rebuilt from source by the auditor. Mutation-test results (S1, S3 guards) were not re-run by the auditor.
- The Live tab cannot work from an https-hosted console; hosted demos use the recorded tabs.

Test count: 70 TypeScript tests in 10 files (`pnpm test`) plus 4 contract tests (`pnpm contract:test`), all passing on 2026-11-08. The core was written before most of its tests in this run; key guards were mutation-checked (see TASKS MKR-004).

## Demo

[Demo walkthrough](#demo-walkthrough) has the commands and a 3-5 minute script. In short: `pnpm install && pnpm --dir web install && pnpm --dir web build && pnpm --dir web preview`, then optionally `pnpm demo:serve` for the live tab. [Deploy and publish checklist](#deploy-and-publish-checklist-later-phase-nothing-here-has-been-done) is the launch checklist.

## Read order

[`docs/GATES.md`](../GATES.md), then here: [Specification](#specification-normative) (normative), [Architecture](#architecture), [Tasks](#tasks), [Testing](#testing), [Risks](#risks), [Prior art](#prior-art), [Sources](#sources).

## Layout

```
SPEC.md ARCHITECTURE.md TASKS.md TESTING.md RISKS.md PRIOR-ART.md SOURCES.md
DEMO.md DEPLOY.md
src/            canonical, hash, errors; policy/ workflow/ auth/ audit/ control/ signer/ service/ api/ net/; cli.ts
schemas/        JSON Schema 2020-12: policy-doc, action-request, audit-entry, auth-bundle, provenance
openapi/        openapi.yaml (OpenAPI 3.1)
contracts/      rwa-demo: DEMO-ONLY OZ RWA wrapper deployed by the testnet scripts
fixtures/       policies/ (1 valid, 20 invalid), testnet/ (recorded e2e run + provenance), wasm/ (rwa-demo.wasm)
test/           10 test files + helpers (offline RPC stand-in, seeded PRNG)
scripts/        lint, jcs_reference.py, e2e-testnet, demo-server, build-demo-data, lib/ (testnet world, wallet simulator)
web/            approval console (Vite + React + Tailwind v4)
```

## Commands

```
pnpm install              # Node >=22.18 (24 tested), pnpm 10.22.0, own pnpm-lock.yaml
pnpm typecheck            # tsc --noEmit (strict)
pnpm test                 # node --test test/*.test.ts (no network)
pnpm lint                 # SPDX headers, TODO needs a ticket id, no secret-seed-shaped strings, JSON parses
pnpm check                # all three
pnpm contract:test        # cargo test for contracts/rwa-demo (offline, -j 2)
pnpm contract:build       # stellar contract build, copies the wasm to fixtures/wasm/
pnpm e2e:testnet          # TESTNET: records a new fixtures/testnet/e2e-run.json (about 3 min)
pnpm demo:serve           # TESTNET: API + wallet simulator on 127.0.0.1:8787 for the live console
pnpm demo:data            # rebuild web/src/data/demo.json from fixtures (no network)
node src/cli.ts --help    # mkr CLI
```

Dependencies: runtime `@stellar/stellar-sdk` 17.4.0, `@noble/hashes` 2.4.0 (audited SHA-256); dev `ajv`, `ajv-formats`, `typescript`. Contract: `soroban-sdk` 25, OpenZeppelin `stellar-tokens` 0.7.1 (MIT, used as a dependency).

## Verified on

2026-11-08, Linux, Node v24.18.0, pnpm 10.22.0, Rust 1.97.1, Stellar CLI 25.2.0: `pnpm check` (typecheck ok, 70 tests pass, lint ok), `pnpm contract:test` (4 pass), `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` (clean), `pnpm --dir web build` (ok), `pnpm e2e:testnet` (recorded run above), `pnpm demo:serve` driven from the console.

## Licence

Apache-2.0 (repo root `LICENSE`). SPDX header in every source file. No third-party code is copied (`docs/THIRD_PARTY.md`); OZ stellar-tokens is a Cargo dependency.

## Contents of this file

The project documents that were once separate files (SPEC, TASKS and the others) are the sections below: [Demo walkthrough](#demo-walkthrough) · [Specification (normative)](#specification-normative) · [Architecture](#architecture) · [Tasks](#tasks) · [Testing](#testing) · [Risks](#risks) · [Prior art](#prior-art) · [Sources](#sources) · [Deploy and publish checklist (later phase; nothing here has been done)](#deploy-and-publish-checklist-later-phase-nothing-here-has-been-done)


## Demo walkthrough

Testnet only. The recorded tabs work offline from committed fixtures; only the Live tab needs the network.

### 1. From a clean checkout

Requirements: Node >= 22.18 (24 tested), pnpm 10.22.0. Rust 1.97.1 and Stellar CLI 25.2.0 only if you rebuild the contract (the wasm is committed).

```sh
cd projects/maker-checker
pnpm install                 # library deps (the console imports the library's own core from ../src)
pnpm --dir web install       # console deps
pnpm check                   # optional: typecheck, 70 tests, lint (no network)
pnpm --dir web build         # runs pnpm demo:data (fixtures -> web/src/data/demo.json), tsc, vite build -> web/dist
pnpm --dir web preview       # http://localhost:4173 (or the next free port it prints)
```

Live tab (optional, needs internet; writes to testnet only):

```sh
pnpm demo:serve              # second terminal; about 30 s to fund accounts and deploy the demo token
                             # then Live console -> Connect (http://127.0.0.1:8787)
MKR_COOLDOWN=20 pnpm demo:serve   # shorter cooldown for a live audience (default 30 s)
```

`demo:serve` generates throwaway keys in memory, funds them with friendbot, deploys `fixtures/wasm/rwa-demo.wasm`, registers the demo policy and serves the API with a labelled wallet simulator. Ctrl-C ends it and the keys are gone. Friendbot can take about 15 s to answer; the script now passes `--network-family-autoselection-attempt-timeout=10000`, retries friendbot four times with backoff and, if it still fails, prints a one-line reason and exits without starting. The Live tab accepts a console served from localhost or 127.0.0.1 on ports 4173-4182 and 5173-5182 (Vite moves to the next port when one is taken). **Run `demo:serve` on your own machine only, never on a shared host or a server:** it signs with in-memory throwaway keys for any local caller that passes its checks (loopback Host header, allow-listed or absent Origin, a `demo:<principal>` bearer token), so another local user could drive it.

Re-record the fixture (about 3 minutes, testnet):

```sh
pnpm e2e:testnet && pnpm demo:data
```

CLI checks an engineer may want to see:

```sh
node src/cli.ts policy hash fixtures/policies/example-treasury.policy.json
node src/cli.ts policy validate fixtures/policies/invalid/groups-overlap.policy.json --json   # exit 1
node src/cli.ts audit verify fixtures/testnet/e2e-audit.jsonl
node src/cli.ts audit export fixtures/testnet/e2e-audit.jsonl --format csv --control-actions
```

### 2. Investor script (3-5 minutes)

**0:00 Overview tab.** "This is the approval layer an institution puts in front of Stellar signing keys." Point at the gate badges: DEMO-ONLY, TESTNET ONLY, UNAUDITED. Read the amber notice out loud: the rules are enforced off-chain by this software; a key holder can bypass it. "It does not claim to be custody. It is workflow and evidence."

**0:40 Hero figure.** "8 of 8 refused": in the recorded testnet run, eight scripted attempts to break the rules were each refused with a stable error code and none reached the chain. Say it is scripted, not a hit rate. Two of them had a key sign something first (Carol over the wrong statement; the operator on an auth entry the maker then tried to submit) and the service still refused. The chip says where it came from: testnet run, ledger 5,622,041, 2026-11-08.

**1:00 Stat tiles.** Three SEP-53 approvals, re-verified in this page, not just shown. One authorisation entry collected from a second signer (the operator), which the Stratum multisig UI refused to build when we read its code on 2026-10-31 (PITCH.md has the source; it may have changed since). 14 audit entries whose hash chain the page re-derives. 45 s from proposal to on-chain freeze, including a 20 s cooldown the policy imposed.

**1:30 Recorded run tab.** Scroll the 20 steps. Click "Refused 8". Walk three: the mint blocked by a deny rule (403), Alice trying to approve her own request (S1, 422), the operator's signature arriving from Alice's device (S3, 422). Then "All 20" and the last steps: enforce-mode simulation, fee payer signature, submit, `is_frozen = true`. Click the transaction link: it opens the testnet explorer.

**2:30 Policy tab.** Show the rules in words: 2 checkers and 1 admin for control actions; at most 1,000 XLM per transfer to one listed recipient. In "Try the policy engine", pick "Send 1,500 XLM": Deny, PER_REQUEST_LIMIT_EXCEEDED. Pick "Mint": Deny, deny rule. This is the same evaluator the API runs, in the browser. In "Edit and validate", load `duplicate-key`: the parser refuses a JSON trick most parsers accept.

**3:15 Audit log tab.** "Try to tamper with a copy": edit entry 6 (an approval). Verification fails at seq 6. Restore. Cut the tail: it fails only because we compare against an anchored head. "That is why operators anchor the head outside the service."

**3:45 Live console (if `demo:serve` runs).** As Alice, Freeze holder. Switch to Bob, Approve; Carol, Approve; Dana, Approve. Plan auth. Wait for the cooldown counter. "Sign entry: maker's device": refused, S3. "Sign entry: operations desk", "Assemble and sign", "Submit". Read is_frozen: true, with a live chip and the ledger. If the server is not running, the tab says so and shows nothing simulated; use the Recorded run instead.

**4:30 Close.** What exists: the policy format, the state machine, multi-party auth-entry collection, the audit chain, an API and a CLI, all tested and run on testnet. What does not yet: real wallet, KMS and custody adapters, multisig source accounts, an audit. See `PITCH.md`.

## Specification (normative)

Status: MVP, 2026-11-08 (core implemented and run end to end on testnet; see README status table). Package `@sik/maker-checker`, ticket prefix `MKR`. DEMO-ONLY until gates G-VALUE and G-CRYPTO open (`docs/GATES.md`). Changes made during the MVP run are marked "(2026-11-08)".
Trust tags: [P] primary source read (URL/path and date given), [S] secondary, [V] vendor, [I] inference, [E] estimate, [U] unverified (a spike ticket exists).
The key words MUST, MUST NOT, SHOULD, MAY are used in the RFC 2119 sense.

### 0. What this is and is not

maker-checker is a **headless policy and audit layer for multi-party Soroban authorisation**. It decides whether an action may proceed, records who proposed and approved it, helps collect the several signatures a Soroban transaction can need, and keeps a tamper-evident log.

It is **not** a signer (it never sees a private key, seed or mnemonic, and no API field can carry one), **not** a wallet, **not** a UI, and **not** a custodian. Signing happens in existing signers reached through the adapter interface (section 9): hardware/software wallets that speak SEP-43, KMS/HSM clients the host provides, custody-vendor APIs, or a UI such as `tupui/stellar-stratum` through XDR hand-off.

Important limit [I]: everything in sections 2 to 5 is enforced **off-chain, by this layer**. A holder of a signing key who bypasses this layer is not stopped by it. On-chain enforcement is the job of the account (classic thresholds, an OpenZeppelin smart account policy) and of the token (SEP-57 roles). This layer adds who-proposed, who-approved, what-exactly-was-approved, and evidence; it does not replace on-chain controls and MUST NOT be described as doing so.

Explicitly independent of OpenZeppelin smart accounts and of Perch: nothing here imports or requires them. Perch's policy IR and `CANONICAL.md` were read for ideas only (section 3, [Prior art](#prior-art)); no code was copied (G-LICENCE).

#### 0.1 Terms

| Term | Meaning |
|---|---|
| principal | A named participant in a PolicyDoc (`maker-alice`). Not a key; it may have an attestation address. |
| maker | Role that may propose an action. |
| checker | Role that may approve or reject. |
| admin | Role that may register policies and may be required as an additional approver. |
| request | One proposed action (`ActionRequest`), content-addressed. |
| intent | The machine-checkable meaning of a request: network, source, contract, function, typed args, authorised-invocation tree digest. |
| slot | One signature obligation inside a Soroban authorisation entry (section 7). |
| bundle | Portable JSON used to move auth entries between signers (section 7.4). |
| attestation | Evidence that a principal made a decision (section 5.4). |

### 1. Data flow

```
 maker (propose)            policy engine            checkers (approve/reject)
      |                          |                              |
      v                          v                              v
 [intent + summary] -> evaluate(PolicyDoc, intent) -> requirement pinned -> approvals w/ attestations
                                                                     | threshold met + cooldown elapsed
                                                                     v
                         auth plan: simulate(record) -> decode entries -> slots, bundle
                                                                     |
              signer A (SEP-43 / KMS / custody) <---- slot 1 -----+  |  +---- slot 2 ----> signer B
                                  \_____ signed entries ___________\ | /
                                                                    v
                         merge shares -> re-simulate(enforce) -> envelope signature(s) -> submit
   every arrow above appends a hash-chained audit entry (section 8)
```

### 2. PolicyDoc v1

TypeScript shapes: `src/policy/types.ts`. JSON Schema 2020-12 (structure only): `schemas/policy-doc.schema.json`. Semantic rules: 2.5. A document MUST pass both.

#### 2.1 Fields

| Field | Type | Rule |
|---|---|---|
| `version` | `1` | Other values: `PD_VERSION_UNSUPPORTED`. |
| `id` | string `^[a-z0-9][a-z0-9-]{1,63}$` | Policy family id. |
| `name` | string 1..120 | Human label. |
| `network` | `{name: "testnet"\|"mainnet", passphrase}` | Passphrase MUST equal the well-known value for the name: `Test SDF Network ; September 2015` or `Public Global Stellar Network ; September 2015` [P: SDK `Networks`, installed 17.4.0]. |
| `validity` | `{notBefore, expiresAt}` | RFC 3339 UTC seconds, `Z`. `expiresAt` is mandatory: no immortal policies. `notBefore < expiresAt`. |
| `principals` | array, sorted by `id` | See 2.2. 2..200 entries. |
| `separation.makerCannotSign` | boolean | If true, a principal who proposed a request MUST NOT contribute any signature to it (section 5.5, S3). |
| `requestTtlSeconds` | int 60..2592000 | A request becomes `expired` this long after `createdAt` if not terminal. |
| `authEntryTtlLedgers` | int 1..17280 | Ledgers an auth entry stays valid after planning (17280 = about 24 h at 5 s ledgers [E]). |
| `rules` | array, sorted by `id` | 1..200. Section 2.3. |
| `supersedes` | hex32 | `policyHash` of the document this replaces. |

#### 2.2 Principals

`{id, label, roles, address?, attestation}`.
- `id`: `^[a-z][a-z0-9_-]{1,63}$`, unique.
- `roles`: non-empty subset of `admin`, `checker`, `maker`, **sorted ascending**, unique. One principal MAY hold several roles; separation of duties (5.5) applies per request, not per principal.
- `attestation`: non-empty subset of `host-asserted`, `stellar-sep53`, sorted. `stellar-sep53` requires `address` (a `G` address, `PD_SEP53_NEEDS_ADDRESS`). `host-asserted` means the host application authenticated the caller and vouches; it is weaker and is labelled as such in every audit entry (5.4).

#### 2.3 Rules

`{id, effect, description?, match, makers?, approval?, limits?, windows?, cooldownSeconds?}`.
- `effect: "allow"` REQUIRES `makers` and `approval`. `effect: "deny"` MUST NOT carry `makers`, `approval`, `limits`, `windows` or `cooldownSeconds` (`PD_DENY_HAS_ACTION_FIELDS`).
- `match.targets`: sorted by `contract`; each `{contract: C..., functions: FunctionRule[]}`, functions non-empty, sorted by `name`, **no wildcard** (a `*` fails the name pattern, `PD_BAD_VALUE`).
- `FunctionRule`: `{name, amountArg?, recipientArg?, recipients?}`. `amountArg` and `recipientArg` are zero-based argument indexes. `recipients` (sorted, unique) restricts the recipient and REQUIRES `recipientArg` (`PD_RECIPIENT_ARG_MISSING`).
- `match.controlKinds` (optional, sorted): restricts the rule to control actions of those kinds (section 6). Every listed kind MUST have a matching function in `targets` (`PD_CONTROLKIND_FUNCTION_MISMATCH`; the mapping is the table in section 6.1).
- `makers`: principal ids that hold `maker`.
- `approval.checkers` and optional `approval.admins`: `{min, from}`; `from` principals hold the group's role; `min <= from.length`; the two `from` sets MUST be disjoint (`PD_GROUPS_OVERLAP`) so one person never counts twice.
- `limits.perRequest`: `{contract, max}` where `max` is a base-unit decimal string (i128 range). `limits.rolling`: `{contract, windowSeconds 60..2592000, max}`. Every limit's contract MUST appear in `match.targets` and some function for that contract MUST declare `amountArg` (`PD_LIMIT_CONTRACT_NOT_TARGETED`, `PD_AMOUNT_ARG_MISSING`).
- `windows`: `{days, startUtc, endUtc}`, UTC only in v1 (no time-zone database), `startUtc < endUtc` (`PD_WINDOW_ORDER`), no overnight windows (write two windows).
- `cooldownSeconds`: 0..2592000, a timelock between threshold met and signing allowed.

#### 2.4 Parsing (fail closed)

`parsePolicyDoc(text)` MUST reject: duplicate JSON object keys at any depth (`PD_DUPLICATE_KEY`; `JSON.parse` silently keeps the last, so parse with a tokenizer), unknown fields (`PD_UNKNOWN_FIELD`), unknown enum values (`PD_BAD_ENUM`), wrong types (`PD_BAD_TYPE`), pattern/range failures (`PD_BAD_VALUE`), `null` anywhere and floats (`PD_BAD_TYPE`), and any number outside the safe-integer range (`PD_BAD_VALUE`). Added 2026-11-08: text that is not JSON, or nests deeper than 32 levels, or exceeds 1 MiB is `PD_SYNTAX`/`PD_BAD_VALUE`; a missing required field is `PD_MISSING_FIELD`. A `__proto__` key is treated as data (and refused as unknown), never as a prototype. Idea taken from Perch's fail-closed parser [P: `crates/perch-ir/src/lib.rs` header, commit 2258433, read 2026-10-31]; implementation is independent.

#### 2.5 Semantic validation codes

`validatePolicyDoc` collects **all** violations as `{path (JSON Pointer), code, message}`; it never stops at the first.

| Code | Condition |
|---|---|
| `PD_NOT_SORTED` | Any list required to be sorted is not (principals by id; rules by id; roles; attestation; targets by contract; functions by name; `from`; `recipients`; `controlKinds`; `days`). Sorting is required so equal policies have equal bytes. |
| `PD_DUPLICATE_ID` | Duplicate principal id or rule id. |
| `PD_UNKNOWN_PRINCIPAL` | A rule refers to an id not in `principals`. |
| `PD_ROLE_MISSING` | A principal listed in `makers` lacks `maker`; in `checkers.from` lacks `checker`; in `admins.from` lacks `admin`. |
| `PD_GROUPS_OVERLAP` | `checkers.from` and `admins.from` intersect. |
| `PD_MIN_EXCEEDS_FROM` | `min > from.length`. |
| `PD_ALLOW_NEEDS_APPROVAL` | Allow rule without `makers` or `approval`. |
| `PD_DENY_HAS_ACTION_FIELDS` | See 2.3. |
| `PD_SEP53_NEEDS_ADDRESS` | Attestation includes `stellar-sep53` and no `address`. |
| `PD_ADDRESS_INVALID` | Not a valid strkey (checksum) of the required kind; muxed `M...` is rejected in v1. |
| `PD_VALIDITY_ORDER` | `expiresAt <= notBefore`. |
| `PD_NETWORK_PASSPHRASE_MISMATCH` | See 2.1. |
| `PD_LIMIT_CONTRACT_NOT_TARGETED` / `PD_AMOUNT_ARG_MISSING` | See 2.3. |
| `PD_RECIPIENT_ARG_MISSING` | `recipients` without `recipientArg`. |
| `PD_WINDOW_ORDER` | `startUtc >= endUtc`. |
| `PD_CONTROLKIND_FUNCTION_MISMATCH` | See 2.3. |
| `PD_DEAD_RULE` | An allow rule that can never be approved: for **every** maker `m` in `makers`, `from \ {m}` has fewer than `min` principals in some group (S1 excludes the proposer). (2026-11-08: the earlier wording "remove all makers" was stricter than S1 requires; a maker may approve another maker's request.) |
| `PD_SUPERSEDES_UNKNOWN` | `supersedes` is set but that hash is not registered (checked at registration, not by the pure validator). |

Fixtures: `fixtures/policies/example-treasury.policy.json` (valid) and `fixtures/policies/invalid/*.policy.json` with `EXPECT.json` (one code per file). Each invalid file MUST produce at least its expected code.

#### 2.6 Versioning and supersession

A registered PolicyDoc is immutable and identified by `policyHash`. A change is a new document with `supersedes`. A request pins the `policyHash` it was proposed under; a later policy does not retroactively change an in-flight request (section 5.6). Registering a superseding document is itself recorded (`policy.registered`) and needs the `admin` role; it MAY be required to go through an ordinary request/approval cycle by a rule that targets the host's own policy-registry action (out of scope for v1; the registry is a host concern, ticket MKR-026).

### 3. Canonicalisation and hashing

#### 3.1 JCS subset

Canonical bytes are RFC 8785 JSON Canonicalization Scheme output [P: RFC 8785] for the subset the kit produces: objects, arrays, strings, booleans, **safe integers**. Amounts that can exceed 2^53 are decimal **strings** (so no number ever needs the ECMAScript number-to-string rules). `canonicalize` MUST throw `MKR_E_CANON_UNSUPPORTED_VALUE` on: non-integer numbers, integers beyond +-(2^53-1), `NaN`/`Infinity`, `undefined`, `null`, `bigint`, symbols, functions, lone surrogates, and any object with a prototype other than `Object.prototype`/`null`. Rules: no insignificant whitespace; object members sorted by UTF-16 code units of the key; arrays keep order; strings escaped per RFC 8785 section 3.2.2.2 (only `"` `\` and C0 controls; `/` and non-ASCII literal; control characters without a short form as lowercase `\u00xx`). Implementation MUST NOT use `JSON.stringify` for ordering or escaping decisions (it may be used for nothing but number formatting of safe integers, where it is exact). Differs from Perch's CANON v1, which also restricts numbers to `u32`; ours needs ledger numbers and TTLs.

#### 3.2 policyHash

`policyHash = lowercase-hex(SHA-256(canonicalBytes(doc)))`, **untagged**, so any external signer can recompute it with a standard JCS library and SHA-256. Interoperability with Perch's `doc_hash` is a non-goal (different schema).

#### 3.3 Tagged hashes

Every other hash is `SHA-256(domainTag || bytes)` with the ASCII tags in `src/hash.ts` (`DOMAIN`): `sik-mkr/request/v1\n`, `sik-mkr/intent/v1\n`, `sik-mkr/approval/v1\n`, `sik-mkr/audit/v1\n`, `sik-mkr/auth-plan/v1\n`, `sik-mkr/checkpoint/v1\n`. No tag is a prefix of another. A canonical JSON object starts with `{`, a tag never does, so no tagged preimage equals an untagged policy preimage.

#### 3.4 Required test vectors

(a) RFC 8785 section 3.2.2.3 sorting example and the RFC's number/string examples restricted to our subset; (b) at least 20 hand-built edge cases (empty object/array, nested order, astral characters, U+2028/2029, DEL, `/`); (c) vectors from an **independent** implementation (cyberphone/json-canonicalization test data, Apache-2.0 [U: licence and file list to be verified at copy time, G-LICENCE]) filtered to the subset; (d) differential test against a second implementation written by a different agent from this section alone (MKR-001 acceptance).

### 4. Policy evaluation

`evaluate(EvaluationInput): PolicyDecision` is **pure, total and deterministic**; time and prior spend are inputs. Deny by default.

#### 4.1 Inputs

`policy`, `policyHash`, `maker` (principal id), `networkPassphrase`, `nodes` (flattened authorised-invocation tree, root first; section 4.3), optional `controlKind`, `nowUnix`, `priorSpend` (rolling totals supplied by the caller from the audit projection).

#### 4.2 Algorithm

1. If `nowUnix < notBefore` -> deny `POLICY_NOT_YET_VALID`; if `>= expiresAt` -> `POLICY_EXPIRED`; if passphrase differs -> `NETWORK_MISMATCH`.
2. `maker` MUST be a principal holding `maker` (`MAKER_UNKNOWN`, `MAKER_NOT_MAKER_ROLE`).
3. For each rule decide `matches(rule)`: **every** node in `nodes` must be covered by some target/function of that rule (contract and function equal), recipients (if restricted) must contain the node's recipient, and if `controlKinds` is present the request's `controlKind` must be listed. A rule matches only if all nodes are covered. Partial coverage is not a match (and, if no rule matches, yields `CONTRACT_NOT_ALLOWED` or `FUNCTION_NOT_ALLOWED` or `RECIPIENT_NOT_ALLOWED` for the first uncovered node, for the operator's benefit).
4. If any **deny** rule matches -> deny `DENY_RULE_MATCHED` with that rule id. Deny wins regardless of order. A deny rule matches if **any** node is covered (stricter than allow): denying `mint` anywhere in a tree denies the whole request.
5. Among matching **allow** rules, drop those whose `makers` lacks the proposer (`MAKER_NOT_PERMITTED_BY_RULE`). If none remain -> deny `NO_MATCHING_ALLOW_RULE`.
6. For each remaining rule check limits (4.5) and windows (4.6); a rule that fails is dropped with its reason recorded. If none remain -> deny with the collected reasons.
7. Merge the surviving allow rules into one requirement (4.4).

Rule order is irrelevant by construction.

Additions (2026-11-08): (a) when no allow rule matches, the reported reason is the most specific miss across all allow rules, ranked `CONTRACT_NOT_ALLOWED` < `FUNCTION_NOT_ALLOWED` < `RECIPIENT_NOT_ALLOWED` < `CONTROL_KIND_NOT_ALLOWED` (a rule that covers every node but not the request's control kind), plus `NESTED_CALL_NOT_ALLOWED` when the miss is below the root; ties merge, so the result stays order-independent. (b) The service runs steps 1, 2 and 4 on the root call **before** simulation: a request the policy forbids outright is recorded as `request.policy_denied` with `stage: "pre-simulation"` without asking the network, which also covers calls that would fail simulation (a `mint` on a token whose identity verifier is not wired). The full evaluation on the simulated tree still follows for everything else.

#### 4.3 The whole tree is checked

Policy applies to **every** authorised invocation node, not just the root. A transaction can authorise a nested token transfer deep inside another call; signing a transaction authorises all of it. Stratum documents the same hazard in its code: "`needsNonInvokerSigningBy` ignores source-account entries, yet signing the transaction authorises every call in them, including token transfers made deep inside the contract" [P: `tupui/stellar-stratum` `src/lib/contract/invoke.ts`, commit 51f8db9, read 2026-10-31]. The flattening is produced by `planAuth` (7.3) from the simulated entries; a request proposed from an intent alone (before simulation) is re-evaluated with the real tree at planning time and denied with `MKR_E_PAYLOAD_MISMATCH` if the tree differs from the approved `invocationTreeDigest`.

#### 4.4 Merged requirement

If several allow rules survive, take the **most restrictive** value of each component: `checkersMin = max`, `adminsMin = max`, union of `from` sets per group, `cooldownSeconds = max`, `windows` = intersection of the rules' windows (a rule without windows contributes "always"). If the intersection of windows is empty or the union `from` set is smaller than the max `min` -> deny `OUTSIDE_TIME_WINDOW` / `NO_MATCHING_ALLOW_RULE`. The merged requirement is **pinned in the request record at proposal time** (5.6).

#### 4.5 Limits

`amount` for a node comes from the argument at `amountArg` decoded as an i128 (or u128) base-unit integer. If the argument is absent or not an integer -> `AMOUNT_ARG_UNDECODABLE` (deny; fail closed). `perRequest`: the **sum of amounts per contract across all nodes** MUST be `<= max`. `rolling`: `priorSpend.total + this request's amount <= max`, where `priorSpend` counts amounts of requests in states `approved`, `signed`, `submitted` of the same policy `id` (any version) within `windowSeconds` before `nowUnix`, counted from the time the request reached `approved`; requests that end `rejected`, `expired` or `cancelled` release their amount. Amounts are in the token's base units; no decimals or prices are interpreted. Rolling accounting needs state; it is derived from the audit log projection, never stored separately (single source of truth). [I] An off-chain cumulative limit is only as strong as the layer's authority over the keys (section 0).

#### 4.6 Windows

Signing and submission (not proposal or approval) are allowed only inside one of the merged windows, evaluated in UTC at the time of the signing attempt. `evaluate` returns the windows; the state machine enforces them at the `signing_completed` and `submitted` events.

#### 4.7 Deny reasons

`DenyReason` in `src/policy/evaluate.ts` is the stable set. Messages are not stable; reasons are.

### 5. Approval workflow

#### 5.1 States

`proposed -> approved -> signed -> submitted`, with terminal `rejected`, `expired`, `cancelled`. `submitted`, `rejected`, `expired`, `cancelled` are terminal (`TERMINAL_STATES`). Brief: `proposed -> approved -> signed -> submitted | rejected | expired`; `cancelled` is added so a maker can withdraw (deliberate, noted in TASKS MKR-004).

#### 5.2 ActionRequest and Intent

Shapes: `src/workflow/types.ts`, `schemas/action-request.schema.json`. `id = requestHash = TAG_request SHA-256(JCS(request without id))`, so two different requests can never share an id and an id commits to the entire request including `policyHash`, `maker`, `intent`, `unsignedTxXdr` and `nonce`.

`Intent` is what approvers approve. It is **derived by the service**, never supplied as free text by the maker: the maker supplies `{contract, function, args, source}`; the service builds the unsigned transaction with the SDK, simulates it, and computes `invocationTreeDigest` over the canonical form of the authorised tree(s). `ScValJson` is the typed JSON form of a Soroban value: `{type, value}` with 64/128/256-bit integers as decimal strings, `bytes` as lowercase hex, `address` as strkey, `map` as an ordered array of `{key, value}` in XDR order. The mapping both ways is MKR-011 (spike MKR-018 for edge types: `Option`, `Result`, `Duration`, `Timepoint`, tuples). `summary` (clear-signing text) is generated by the kit from the intent; a human-supplied reason is stored only as `reasonHash` and the plaintext lives outside the log (8.4).

#### 5.3 Transition table

`applyEvent(record, event, ctx)` is a pure reducer. Illegal events throw `MKR_E_TRANSITION_ILLEGAL`.

| From | Event | Guard | To |
|---|---|---|---|
| (none) | `proposed` | decision.outcome is allow; `request.expiresAt = createdAt + requestTtlSeconds`; maker holds `maker` | `proposed` |
| `proposed` | `approval_recorded` (approve) | S1, S2, attestation valid, approver in a `from` set not yet satisfied, not expired | `proposed`; or `approved` when both groups reach `min` (sets `thresholdMetAt`, `signingEligibleAt = thresholdMetAt + cooldown`) |
| `proposed` | `approval_recorded` (reject) | approver holds checker or admin and is in a `from` set; S1 | `rejected` (one rejection terminates) |
| `proposed`, `approved` | `cancelled` | actor is the maker or holds admin | `cancelled` |
| `approved` | `signature_collected` | now >= `signingEligibleAt`; inside window; slot known (S3) | `approved` (progress) |
| `approved` | `signing_completed` | all slots complete and envelope signature weight met; now >= `signingEligibleAt`; inside window | `signed` |
| `signed` | `submitted` | inside window; not expired; `signedTxXdrHash` matches | `submitted` |
| any non-terminal | `expired` | `nowUnix >= request.expiresAt` | `expired` |

A submit that fails on the network leaves the record `signed` with a `request.submit_failed` audit entry; the request can be retried until it expires or the transaction's own time bounds pass.

#### 5.4 Approvals and attestation

An approval is `{statement, attestation}`. `ApprovalStatement` (canonical JSON, then signed) is
`{v:1, kind:"mkr-approval", requestId, policyHash, intentDigest, decision, approver, at, nonce}`. Its message string is `JCS(statement)` and its digest is `TAG_approval SHA-256`.

- `stellar-sep53`: the approver's wallet signs the message string with SEP-53 (`SHA-256("Stellar Signed Message:\n" + message)` signed with the account's ed25519 key) [P: `@stellar/stellar-sdk` 17.4.0 `Keypair.signMessage`/`verifyMessage` doc comments in `lib/esm/base/keypair.d.ts`, read 2026-10-31; SEP-53 text itself not re-read, [U]]. Verification: `Keypair.fromPublicKey(address).verifyMessage(message, signature)` where `address` equals the principal's declared `address`. Via SEP-43 `signMessage` [P: SEP-43 v1.2.1 Draft, read 2026-10-31] wallets differ in how they frame the result (the SEP says "HEX-encoded message derived from the public key and original message", which is ambiguous); a per-wallet conformance spike is MKR-019.
- Storage (2026-11-08): the full approval `{statement, attestation}` (including the SEP-53 signature) is kept in `approval.recorded.data.approval`, so anyone holding the log can re-verify every approval offline; replay re-verifies them (the web console does this in the browser). Transaction and auth-entry signatures stay digests only (8.4).
- `host-asserted`: the host authenticated the caller. Accepted only if the principal's `attestation` list contains it. Recorded as such; reports flag every approval that is host-asserted.

Replay protection: the statement binds `requestId`, `policyHash`, `intentDigest`, `decision`, `approver`, `at` and a `nonce`; an approval cannot be reused for another request, another decision, or after the request is changed (any change changes `requestId`).

#### 5.5 Separation of duties (invariants)

- **S1**: the maker of a request MUST NOT approve or reject it, in any group, under any attestation, even if they hold `checker` or `admin`. Enforced in the reducer by comparing `statement.approver` with `request.maker`.
- **S2**: each principal counts at most once per request across both groups; a second approval by the same principal is `MKR_E_SOD_VIOLATION`.
- **S3**: if `separation.makerCannotSign`, the maker MUST NOT contribute any auth-entry share or envelope signature (the signer id is mapped to principals through the signer registry; unmapped signer ids are refused in that mode).
- **S4**: an approver MUST be named in the pinned requirement's `from` list; approvals from other principals are `MKR_E_SOD_VIOLATION` even if they hold the role.
- **S5**: attestation `address` must equal the principal's declared `address`; the audit entry records which scheme was used.
- **S6**: policy registration by an admin is not an approval of a request; an admin who registered the policy version still cannot approve their own request (S1 covers it).

Property tests (TESTING.md) assert S1 to S4 hold for every sequence of events the generator can produce.

#### 5.6 Expiry and pinning

The merged requirement and `policyHash` are pinned at proposal. If the policy expires or is superseded afterwards the request completes under the pinned requirement unless it is cancelled; an operator SHOULD cancel requests whose policy was withdrawn for cause (`policy.registered` with `supersedes`, plus an admin `cancelled` event). [I] This avoids a retroactive policy change silently approving or blocking in-flight work; the alternative (re-evaluate on every step) is rejected because approvals would have been given against different rules.

### 6. SEP-57 control-action templates

`buildControlAction(params)` returns a typed invocation, not a transaction. It validates addresses and amount shape, renders the clear-signing summary, and returns the attributes policy matching needs. It does not simulate, sign or propose.

#### 6.1 Templates

Function names and argument order are from SEP-57 T-REX v0.4.0 (Draft, updated 2026-09-08) [P: `stellar/stellar-protocol` `ecosystem/sep-0057.md`, read 2026-10-31]. **They match a Draft**; the deployed OpenZeppelin `rwa` crate can differ (spike MKR-018). Checked 2026-11-08 [P: `stellar-tokens` 0.7.1 `src/rwa/mod.rs` in the local cargo registry]: `set_address_frozen(user_address, freeze, operator)`, `freeze_partial_tokens`, `unfreeze_partial_tokens`, `forced_transfer(from, to, amount, operator)` and `Pausable::pause(caller)`/`unpause(caller)` have these names and orders; `set_address_frozen` was executed on testnet through `contracts/rwa-demo` (an OZ 0.7.1 wrapper). The rest of MKR-018 (events, role model, 0.8.0) is open.

| `controlKind` | Function(s) | Arguments (position: name) | Auth | `amountArg` / `recipientArg` |
|---|---|---|---|---|
| `freeze` | `set_address_frozen(user_address, freeze=true, operator)`; partial: `freeze_partial_tokens(user_address, amount, operator)` | 0 user_address: Address; 1 freeze: bool (or amount: i128); 2 operator: Address | `operator` | partial: amountArg 1 |
| `unfreeze` | `set_address_frozen(user_address, freeze=false, operator)`; partial: `unfreeze_partial_tokens(user_address, amount, operator)` | as above | `operator` | partial: amountArg 1 |
| `forced_transfer` | `forced_transfer(from, to, amount, operator)` | 0 from; 1 to; 2 amount: i128; 3 operator | `operator` | amountArg 2, recipientArg 1 |
| `pause` | `pause(caller)` | 0 caller: Address | `caller` | none |
| `unpause` | `unpause(caller)` | 0 caller | `caller` | none |

SEP-57 has no function called "unfreeze": it is `set_address_frozen(..., false, ...)`. The doc comment on `pause` in the Draft reads "Returns true if the contract is paused", which contradicts its signature; treated as a Draft text error [I], recorded as spike MKR-018.

Out of v1 builders but in the Draft: `mint`, `burn`, `recover_balance`, `set_compliance`, `set_identity_verifier`. The example policy denies `mint`/`burn` through this layer on purpose.

#### 6.2 Summary text

Examples (generated, not free text): `FREEZE all balances of GABC...WXYZ on token CDEF...1234 (operator GOPS...5678)`; `FORCED TRANSFER 1250.0000000 units from GAAA...BBBB to GCCC...DDDD on token CXXX...YYYY (operator ...)`. The summary lists contract id in full in `facts` (never only an abbreviation), shows the operator, and adds to `warnings` when: the destination of a forced transfer is not in the rule's `recipients`; a freeze targets the operator itself; the `from` and `to` of a forced transfer are equal.

#### 6.3 Why policy-check these

SDF's docs state "Transfers and control functions not yet supported in wallets" for SEP-57 [S: quoted in `notes/institutional_tooling_gaps.md` and `canton_vs_stellar_gap_map.md` row 4, from stellar-docs `tokens/anatomy-of-an-asset.mdx`; not re-read here, [U]]. DTCC's own materials describe a root-wallet override and quarterly SEC reporting of its non-corporate-action use [P: via `dtc-kit` profile rows `authorities.dtc-override-root-wallet`, `compliance.quarterly-sec-report-counts`, both `published`]; the audit export (8.8, `--control-actions`) produces the list of control actions that such a report would start from. Nothing in this kit is "DTC-compatible" (G-DTCC).

### 7. Multi-party Soroban authorisation-entry collection

This is the gap `tupui/stellar-stratum` leaves: it refuses calls that need another address's authorisation entry [P: `src/lib/contract/invoke.ts` `buildInvocationXdr`, error text "This call needs an authorization signed by ..., which cannot be collected here. Only calls the source account authorizes by signing the transaction can be built.", commit 51f8db9, read 2026-10-31; the same refusal is stated in `USER_FLOWS.md`]. We do not claim Stratum lacks anything else.

#### 7.1 Facts the design rests on

All from the installed SDK `@stellar/stellar-sdk` 17.4.0 type declarations and doc comments, read 2026-10-31 (`lib/esm/base/auth.d.ts`, `lib/esm/contract/assembled_transaction.d.ts`, `lib/esm/rpc/*.d.ts`) unless marked.
1. Credential arms: `sourceAccount`, `address` (legacy), `addressV2` (CAP-71; the address is bound into the signed payload; SDK default for new entries), `addressWithDelegates` (CAP-71-01; one entry signed by the top-level account and/or nested delegates, all signing the **same** payload bound to the top-level address; delegate arrays sorted by address, no duplicates). Simulation never emits the delegates variant; which accounts use delegated authentication is client-side, account-specific knowledge.
2. `sourceAccount` credentials need no entry signature: the transaction envelope signature covers them. `needsNonInvokerSigningBy()` lists addresses with unsigned address credentials and skips source-account ones.
3. Signatures commit to `signatureExpirationLedger`. Changing it clears other nodes' signatures. Simulation returns 0 for it; the client must choose a real value before anyone signs. `checkAuthEntryReadiness` reports `unsignedBy` and `expired` (expiry exclusive).
4. `buildAuthorizationEntryPreimage(entry, validUntil, passphrase)` returns the `HashIdPreimage`; the signing payload is `SHA-256(preimage XDR)`.
5. `authorizeEntry` accepts a `Keypair` or a `SigningCallback` that may return a bare signature, `{signature, publicKey}`, or `{signatureScVal}` (verbatim ScVal for custom account contracts: passkeys, smart wallets).
6. `simulateTransaction(tx, addlResources?, authMode?, useUpgradedAuth?)` with `authMode` in `enforce | record | record_allow_nonroot`.
7. `AssembledTransaction.signAuthEntries` signs sequentially and its doc says "Sending to all `needsNonInvokerSigningBy` owners in parallel is not currently supported!" and that delegates must be signed with `authorizeEntry` and `forAddress`.

#### 7.2 Invocation tree digest

`invocationTreeDigest = TAG_intent SHA-256(JCS(tree))` where `tree` is the list (in entry order) of `{credentialType, address (absent for sourceAccount), rootInvocation}`; `rootInvocation` is rendered as `{contract, function, args: ScValJson[], subInvocations: [...]}` recursively. Nonce and expiry are **excluded** (they change on re-plan; the tree of authorised calls is what approvers approve).

#### 7.3 Planning (`planAuth`)

1. Build the unsigned `invokeHostFunction` transaction for the intent (source account sequence from RPC).
2. `simulateTransaction` with `authMode: "record"` (and `record_allow_nonroot` as a documented alternative for calls where a non-root frame authorises) [U: which mode a given flow needs is spike MKR-016]. Fail with `MKR_E_SIMULATION_FAILED` including the contract error.
3. Decode each returned entry (`inspectAuthEntry`-equivalent). For `address`/`addressV2` entries create a **slot**; for `sourceAccount` entries record nothing (covered by 7.9).
4. Choose `validUntil = latestLedger + authEntryTtlLedgers` (the same for all slots of the plan), record it as the slot's `signatureExpirationLedger`, compute each slot's `preimageHash` with it. Nonces come from simulation. (2026-11-08: the entry XDR is kept as simulated; signers receive `validUntil` in `SignAuthEntryRequest` and write it with `authorizeEntry`, and verification requires the signed entry's expiry to equal it.)
5. Compute the tree digest; compare with the request's approved digest (`MKR_E_PAYLOAD_MISMATCH`); evaluate policy on the flattened nodes (4.3).
6. Account kinds: `classic` for `G`, `contract` for `C`. For a `G` address whose account has multiple signers read signers/thresholds (`getAccountSigners`) [U: see 7.11].
7. Output `AuthPlan` (`src/auth/types.ts`); `planId = TAG_auth_plan SHA-256(JCS({requestId, unsignedTxHash, slots' (address, nonce, validUntil, digest)}))`; `slotId = planId[0..16] ":" index`.

#### 7.4 Slots, signer nodes and the bundle

A slot has one or more **signer nodes** (top-level address first; delegates depth-first for `addressWithDelegates`). Every node signs the same `preimageHash`. `AuthBundle` (`schemas/auth-bundle.schema.json`) carries slots (entry XDR, preimage hash, readable tree text, signer nodes) and `collected` shares. It contains no secrets, may be moved by file, HTTP or QR chunks, and is safe to hand to an untrusted relay because every share is re-verified (7.5).

#### 7.5 Collecting and verifying a share

For each slot the host picks a signer adapter whose `addresses()` includes the node address and calls `signAuthEntry` with `entryXdr`, `preimageXdr`, `preimageHash`, `nodePath`, a human `summary`, and the request id (adapter interface, section 9). The adapter MUST show or enforce the summary where it can (capability `clearSigning`). On return `verifyCollectedShare` checks: slot exists and not expired; the returned entry equals the planned entry in every byte except the signature of that node (same address, nonce, expiry, credential type, rootInvocation); for a classic ed25519 node the signature verifies over `preimageHash` for the node's key; for a contract node only structure is checked and validity is established by enforce-mode simulation at assembly (7.7), because `__check_auth` cannot be evaluated locally. Failures: `MKR_E_AUTH_ENTRY_INVALID`.

#### 7.6 Merging

`mergeBundles(a, b)` is commutative, associative and idempotent; it refuses different `planId` or `requestId`; per slot it merges shares node by node; two different signatures for the same node are `MKR_E_AUTH_ENTRY_INVALID`. This allows several signers to work in parallel on different slots and bundles to be merged afterwards, which the SDK's sequential flow does not offer (7.1 item 7). Whether parallel signing of the **same** entry is useful depends on the account (7.11).

#### 7.7 Assembly

`assembleForEnvelopeSigning`: place the signed entries into the operation's `auth` array in plan order; **re-simulate in `enforce` mode** with the signed entries; fail with `MKR_E_SIMULATION_FAILED` (carrying the contract error) if it does not succeed; apply the returned resource data and fee; refuse (`MKR_E_AUTH_PLAN_STALE`) if any `validUntil` is within `SAFETY_LEDGERS` (12) of the latest ledger. The result is the envelope for source-account signing. Enforce-mode simulation is also the only validity check for contract-account signatures.

#### 7.8 Re-planning

When entries are about to expire, `replanAuth` produces a new plan with new `validUntil` and nonces; **all collected shares are discarded** (they commit to the old expiry) and `auth.planned` records the reason. Approvals are NOT discarded when the tree digest is unchanged; they are when it differs.

#### 7.9 Source-account credentials and the envelope

Entries with `sourceAccount` credentials, the fee payer and sequence number are covered by the envelope signature(s). The transaction source account may itself be a multisig G account: `TxSignerRequirement` records its signers and thresholds read at `readAtLedger` (spike MKR-016 confirms the weight rule for Soroban operations, [U]). Envelope signatures are requested through `signTransaction` and merged with `addEnvelopeSignature`. v1 (2026-11-08) treats the weight as met when the source account's own key has signed (single-key sources); multisig source accounts wait for MKR-016. For classic multisig threshold collection of a plain transaction, an existing tool (Stratum, Refractor) MAY be used through the XDR hand-off adapter; this layer still owns approvals and audit.

#### 7.10 Failure modes (each has a test)

simulation fails in record mode; entry expires between plan and assemble; signer returns an entry for another invocation; signer returns the right entry with a changed nonce or expiry; same node signed twice differently; contract account signature rejected by `__check_auth` (enforce simulation fails); tree changes after approval (RPC state drift changes sub-invocations); maker tries to sign (S3); delegate arrays unsorted or duplicated; signer pending forever (request expires); RPC down (retry, no state change).

#### 7.11 Unknowns (spikes)

U1 Does a G account with several signers authorise an address-credential entry with several signatures, with which threshold (medium?) and ordering rules? The SDK says a bare signature "is verified against this address" and mentions multisig accounts whose signing key differs from the credential address, which suggests yes [I], but the host rule is not confirmed [U]. U2 Which `authMode` the RPC needs for flows where a non-root frame authorises. U3 Exact SEP-43 `signAuthEntry` behaviour per wallet (input is a preimage; output is documented as a "signed hash"). U4 Whether Freighter and others implement `signAuthEntry` for contract-token calls [U; the gap map says Freighter mobile lacks it for x402]. U5 Protocol 30 effects on auth (votes 2026-11-03 testnet, 2026-11-23 mainnet [P: docs/ROADMAP.md]).

Observed on testnet 2026-11-08 [P: `fixtures/testnet/e2e-run.json`, freeze tx in ledger 5,622,041]: a call whose authorising address (the token operator, a single-key G account) differs from the transaction source yields one `addressV2` entry in `record` simulation; the entry signed by that second key with `authorizeEntry` at the plan's `validUntil` passes `enforce` simulation and the transaction succeeds. U1 (several signers on one G account) and U2 remain open.

### 8. Audit log

#### 8.1 Entry

`AuditEntry` (`src/audit/types.ts`, `schemas/audit-entry.schema.json`): `{version:1, seq, prevHash, at, type, actor, requestId?, policyHash?, data, hash}`. `seq` is gapless from 0. `prevHash` of seq 0 is `GENESIS_HASH` (64 zeros).

#### 8.2 Hash

`hash = TAG_audit SHA-256(JCS(entry without hash))`, lowercase hex. Chain integrity: `entry[n].prevHash == entry[n-1].hash`.

#### 8.3 Event types and required `data`

`policy.registered {policyHash, supersedes?, registeredBy, doc}`; `request.proposed {kind, controlKind?, headline, request, decision}`; `request.policy_denied {reasons}`; `approval.recorded {approver, decision, scheme, statementDigest}`; `request.threshold_met {thresholdMetAt, signingEligibleAt}`; `auth.planned {planId, slots (address, nonce, validUntil), reason, plan}`; `auth.slot_collected {slotId, nodePath, signerId, signatureDigest}`; `auth.slot_declined {slotId, signerId, reason}`; `request.signed {signedTxXdrHash}`; `request.submitted {txHash, ledger?}`; `request.submit_failed {code}`; `request.rejected`, `request.cancelled`, `request.expired`; `control.built {controlKind, contract}`; `audit.checkpoint {headSeq, headHash, signedBy?, signatureBase64?}`. (2026-11-08: the full PolicyDoc, request, decision and plan are carried so the projection can be rebuilt from the log alone, ARCHITECTURE D1; none of them holds a secret. `approval.recorded` also carries the full approval, see 5.4.)

#### 8.4 What is never logged

Private keys, seeds, mnemonics (impossible: no input carries them); raw signatures are stored as digests, not values; the free-text business reason is stored as `reasonHash` only; PII beyond principal ids and labels declared in a PolicyDoc. `actor` is a principal id or `system`. [I] Append-only conflicts with erasure rights; since personal data is not stored, erasure applies to the reason plaintext held outside the log. Counsel to confirm (RISKS R-L2).

#### 8.5 Tamper evidence is not tamper proof

A hash chain detects edits and deletions inside the chain but not truncation of the tail or wholesale replacement. Mitigation: `audit.checkpoint` entries (optionally signed by a principal via `signMessage`) and **external anchoring of the head** (`GET /v1/audit/head`) by the operator: a WORM store, a transparency log, or a ledger transaction memo/manageData written by the host [U: no anchoring implementation in v1; interface only]. `verify` accepts an externally supplied anchored head and fails if the log is shorter or differs.

#### 8.6 Verification

`AuditLog.verify({fromSeq?, trustedPrevHash?})` re-derives every hash and link and checks `seq` gaplessness and entry shape; reports the first failure (`bad_hash`, `bad_prev`, `bad_seq`, `bad_shape`).

#### 8.7 Stores

`AuditStore {head, append(entry, expectedSeq), read(from, limit)}`. `append` is atomic and rejects a stale `expectedSeq` (`MKR_E_AUDIT_APPEND_CONFLICT`) so two writers cannot fork the chain. `MemoryAuditStore` (tests, MKR-008) and `FileAuditStore` (JSON Lines, one canonical entry per line, `fsync` per append, advisory file lock, MKR-007). A database store is an adapter for the host.

#### 8.8 Export

`jsonl` (the log itself), `csv` (seq, at, type, actor, requestId, summary), and `--control-actions` (only `control.built` / request lifecycle entries for control kinds, with approvers and attestation scheme).

### 9. Signer adapter interface

`src/signer/adapter.ts` is normative. The kit calls adapters; adapters never give the kit a key. Results are `signed | pending(ticket, pollAfterMs) | declined(reason)` because custody and wallet flows are asynchronous.

#### 9.1 Capabilities

`signTransaction`, `signAuthEntry`, `signMessage`, `clearSigning` (`none | basic | full-auth-tree`), `asynchronous`, `contractAccounts`. The kit MUST refuse to route a high-risk request (policy flag in a later version; today: any `control` request) to a signer whose `clearSigning` is `none` unless the host overrides, and always records the capability used in `auth.slot_collected`.

#### 9.2 Adapters

| Adapter | Kind | What it wraps | Status |
|---|---|---|---|
| `StubSigner` | stub | Throwaway keypairs from `Keypair.random()` at runtime; scripted sign/decline/pending. Test-only. | MKR-005 |
| `createSep43Adapter` | wallet-sep43 | Any wallet exposing SEP-43 `getAddress/signTransaction/signAuthEntry/signMessage` [P: SEP-43 v1.2.1 Draft, read 2026-10-31] (Freighter, xBull, Lobstr via a Wallets-Kit-style bridge; Stellar Wallets Kit has modules for Ledger, Trezor, D'CENT, OneKey, Lobstr, Fordefi, Ghostsig and others [S: `notes/screen_I4_wallets.md`]). | MKR-020 |
| `createKmsAdapter` | kms | Raw ed25519 over a host-provided KMS/HSM client; produces ed25519 signatures over `preimageHash` and envelope hashes. For custom accounts returns `signatureScVal`. | MKR-021 |
| `createXdrHandoffAdapter` | xdr-handoff | UIs with no API. Exports unsigned XDR, a Stratum import (Stratum accepts import by XDR/SEP-7/QR/Refractor ID [P: Stratum README, commit 51f8db9]), accepts the signed XDR back by file/paste/Refractor poll. Classic-transaction signatures only. | MKR-022 |
| `createCustodyApiAdapter` | custody-api | Fireblocks/BitGo/Taurus-style co-signer APIs; asynchronous. Vendor Soroban support is unconfirmed: Fireblocks' help article says "Soroban tokens are not currently supported" and covers classic assets only [S: `notes/dtc_participant_package_and_requirements.md`, article updated 2026-06-23]. | MKR-023, BLOCKED(vendor access, G-OUTREACH) |

#### 9.3 Stratum integration, stated precisely

Stratum is a browser dapp (Vite/React, hosted, Radicle Pages), MIT, copyright Consulting Manao GmbH [P: repo, commit 51f8db9, 2026-10-31]. I found no server component, role model, policy or audit trail in its source (keyword search over `src` for role/policy/audit/approver/proposer/webhook/notif matched only protocol-registry "role" labels and a UI submit-log listener). Integration is therefore **XDR hand-off**: this layer owns the request, approvals and audit; Stratum is where co-signers review and sign classic-envelope signatures, using Refractor (`src/lib/stellar.ts` `submitToRefractor`) as transport if the operator allows a third-party service. It cannot sign auth entries for other addresses (7). No contact with the maintainer was made; any approach is the user's (G-OUTREACH, `drafts/` only).

### 10. HTTP API

Normative file: `openapi/openapi.yaml` (OpenAPI 3.1; paths listed in `test/smoke.test.ts`). Node `node:http`, no framework, JSON only.

#### 10.1 AuthN/Z (shape, not mechanism)

`Authorization: Bearer <token>`; the host maps a token to a caller identity and the identity to a principal id. Token issuance, mTLS, OIDC and rate limiting are **host responsibilities** and out of scope. The server binds `127.0.0.1` by default. Authorisation: register policy -> `admin`; propose -> principal with `maker`; approvals -> the approving principal themself (the attestation must match; the HTTP caller identity alone is never sufficient unless the principal allows `host-asserted`); reads -> any authenticated principal named in the policy. No endpoint takes or returns key material.

#### 10.2 Endpoints

See the OpenAPI file; summary: policies (register/list/get/evaluate), requests (propose/list/get/cancel/submit), approvals (statement/record), auth (plan/entries/assemble/signatures), control-actions/build, audit (read/head/verify), healthz. (2026-11-08: `POST /v1/requests` also accepts `control` instead of `intent`; `POST /v1/policies` takes `{policy, registeredBy}`. The `/demo/*` routes that `scripts/demo-server.ts` mounts beside the API belong to the demo wallet simulator, hold throwaway testnet keys, and are not part of this API.)

#### 10.3 Error mapping

Errors are `{code, message, details?}` with `code` from section 12. HTTP: 400 usage/validation, 403 policy denied or mainnet submit blocked, 404 unknown, 409 illegal transition, 422 guard rejected (SoD, attestation, payload mismatch, simulation), 502 network.

### 11. CLI

Binary `mkr` (`node src/cli.ts`). Commands, flags and tickets are the table in `src/cli.ts` (`COMMANDS`), which is normative for names and flags. Exit codes: 0 ok; 1 denied or verification failed; 2 usage/input error; 3 network error; 70 not implemented. All commands that take `--json` print one JSON document on stdout; diagnostics go to stderr. `--state <dir>` points at a local directory holding the audit log and request projection; the CLI is a thin client over the same library as the server. Nothing in the CLI accepts a key.

### 12. Error codes

`MKR_E_CANON_UNSUPPORTED_VALUE`, `MKR_E_POLICY_PARSE`, `MKR_E_POLICY_INVALID`, `MKR_E_POLICY_UNKNOWN`, `MKR_E_POLICY_DENIED`, `MKR_E_TRANSITION_ILLEGAL`, `MKR_E_SOD_VIOLATION`, `MKR_E_ATTESTATION_INVALID`, `MKR_E_REQUEST_EXPIRED`, `MKR_E_PAYLOAD_MISMATCH`, `MKR_E_AUTH_PLAN_STALE`, `MKR_E_AUTH_ENTRY_INVALID`, `MKR_E_AUTH_SLOT_UNKNOWN`, `MKR_E_SIMULATION_FAILED`, `MKR_E_AUDIT_CHAIN_BROKEN`, `MKR_E_AUDIT_APPEND_CONFLICT`, `MKR_E_SIGNER_UNAVAILABLE`, `MKR_E_SIGNER_DECLINED`, `MKR_E_MAINNET_SUBMIT_BLOCKED`, `MKR_E_USAGE` (`src/errors.ts`). Policy violation codes are the `PD_*` set in 2.5.

### 13. Out of scope (explicit)

Key generation, storage, backup, recovery or ceremony; any UI in the package (the `web/` console added 2026-11-08 is a demo client of the HTTP API, not part of the library); a hosted multi-tenant service; user management and token issuance; sanctions/KYC screening (G-LEGAL); classic-only multisig coordination (Stratum/Refractor do it); on-chain policy contracts and anything depending on OpenZeppelin smart accounts; price/oracle-based limits (limits are base units); time zones other than UTC; mainnet writes by agents (G-VALUE); SEP-8 approval servers; notifications (webhooks are a host concern); a claim that the log is legally sufficient records (counsel, RISKS R-L1).

## Architecture

Normative interfaces are in [Specification](#specification-normative); this file explains modules, data flow and the decisions behind them. Status 2026-11-08: core implemented (see README status table); signer adapters other than `StubSigner` remain stubs. Added in the MVP run: `src/service/` (RequestService, submitter), `src/net/rpc.ts` (RPC wiring), `src/api/client.ts`, `src/audit/file-store.ts` and `export.ts` (Node-only parts split from the browser-safe `log.ts`), `contracts/rwa-demo`, `web/` (a client of the API).

### Position in the programme

`docs/ARCHITECTURE.md` lists maker-checker as independent: it consumes existing signers and SEP-57 control actions, and owns the `PolicyDoc` canonical JSON contract. It depends on no other project. Other projects depend on it only through published interfaces: `schemas/policy-doc.schema.json`, `openapi/openapi.yaml`, the CLI, and the library API. It never imports another project's source (ADR-0002).

### Layers

```
 CLI (src/cli.ts)        HTTP API (src/api/)               <- thin; same library underneath
        \                   /
         service layer (RequestService, PolicyRegistry, Submitter)      MKR-009/026/027
        /        |         |            \
 policy/       workflow/   auth/         audit/                          pure cores
 parse         machine     plan          log + stores
 hash          (reducer)   bundle        export/checkpoint
 evaluate                  assemble
        \        |         |            /
          canonical.ts, hash.ts, errors.ts                               MKR-001
                       |
 control/sep57.ts (builders)            signer/ (adapter interface, stub, wallet, kms, handoff, custody)
```

### Modules

| Path | Responsibility | Pure? | Ticket |
|---|---|---|---|
| `src/canonical.ts`, `src/hash.ts` | RFC 8785 subset, SHA-256, domain tags | yes | MKR-001 |
| `src/policy/parse.ts` | fail-closed parse + semantic validation, `PD_*` | yes | MKR-002 |
| `src/policy/evaluate.ts` | allow/deny + merged requirement; time and spend are inputs | yes | MKR-003 |
| `src/workflow/machine.ts` | event-sourced reducer, SoD invariants | yes | MKR-004 |
| `src/workflow/approval.ts` | approval statement, SEP-53 verification | yes (crypto only) | MKR-006 |
| `src/audit/*` | hash chain, stores, export, checkpoints | store I/O only | MKR-007/008/024/032 |
| `src/auth/*` | plan, bundle, merge, assemble | network via injected `AuthDeps` | MKR-010..015 |
| `src/control/sep57.ts` | control-action builders | yes | MKR-017 |
| `src/signer/*` | adapter interface and adapters | I/O at the edge | MKR-005/020..023 |
| `src/service/*` | orchestration, projection from audit | I/O | MKR-009/026/027 |
| `src/api/*` | node:http server | I/O | MKR-025 |

### Decisions

**D1. The audit log is the source of truth; request state is a projection.** Every state change is an event appended to the hash-chained log; the current record of a request is `fold(applyEvent, events)`. Consequences: no second store can disagree with the log; rolling spend limits are computed from the same events; recovery after a crash is "replay the log". Cost: projection rebuild time grows with the log (indexed snapshots are an optimisation, not a source of truth).

**D2. Pure cores, injected edges.** `evaluate`, `applyEvent`, canonicalisation, share verification and merging take time, RPC and attestation verification as inputs. This makes the security-critical logic testable without a network and allows property tests (TESTING.md).

**D3. Content addressing everywhere.** The policy is its hash; the request id is its hash; audit entries chain by hash; the plan id is a hash. An approval binds to ids, so it cannot be moved to another request or survive a change.

**D4. Deny by default, fail closed.** Unknown fields, ambiguous lists, undecodable amounts, partial rule coverage of a call tree, missing windows intersections: all deny. Idea from Perch's IR [P: `perch-ir` header, read 2026-10-31], reimplemented.

**D5. Off-chain enforcement is stated as off-chain.** The layer gates workflow and records evidence; it cannot stop a key holder. SPEC section 0 and RISKS R-S1 say so; the docs never call the layer "enforcement" of custody.

**D6. No key material crosses any interface.** Adapters return signatures; the kit stores digests of signatures; no API field is named or typed to carry a secret. `StubSigner` keys are generated at runtime and never persisted (G-SECRETS); lint checks for seed-shaped strings.

**D7. Signers are reached through one interface with asynchronous results.** Wallets prompt humans; custody consoles approve later. `signed | pending | declined` plus `poll` covers both. The kit tracks capability `clearSigning` and records it in the audit.

**D8. Stratum by hand-off, not by embedding.** Stratum is a browser dapp with no server API [P]; the integration is an XDR hand-off adapter. We do not fork or vendor it (MIT permits it, but there is no need and its UI is not our product).

**D9. Parallel collection by merge, not by lock.** Bundles merge commutatively (SPEC 7.6), so independent signers can work offline on the same plan and a coordinator merges whatever arrives. The SDK's own helper is sequential [P: `assembled_transaction.d.ts`].

**D10. Independence from OpenZeppelin smart accounts.** Policies are not compiled to on-chain rules. An operator may additionally configure OZ smart-account policies (`simple_threshold`, `weighted_threshold`, `spending_limit` exist in `packages/accounts/src/policies`, v0.8.0, per `notes/screen_I4_wallets.md`); this layer neither requires nor generates them. Perch (which lowers a policy IR onto OZ accounts) is a different layer, noted in PRIOR-ART.

### Data flow for the multi-signer path

See SPEC section 1 and section 7. Key invariants: the expiry is fixed in the plan before anyone signs; the tree digest approved by checkers equals the tree in the signed entries; the transaction is re-simulated in enforce mode after all entries are in; the source account signs last.

### Failure and recovery

Process dies mid-append: the file store detects a partial last line and refuses to append until repaired (MKR-007). RPC down: planning/assembly return `MKR_E_SIMULATION_FAILED` or a network error without state change. Entries expire: re-plan discards shares, keeps approvals if the digest is unchanged (SPEC 7.8). Policy expires mid-request: request completes under the pinned requirement unless cancelled (SPEC 5.6).

### Scaling and size

Not a goal at scaffold. A single process with a JSON Lines log is expected to be adequate for treasury-scale volumes (tens to thousands of requests per day [E, not measured]); the store interface allows a database.

## Tasks

Rules: `docs/AGENT_GUIDE.md` (repo root `docs/`). Pick the lowest-numbered `TODO` whose dependencies are `DONE`; mark `IN-PROGRESS (date)`; finish with `DONE (date): note`. One task at a time. A gate that blocks a task is recorded as `BLOCKED(<gate or reason>)`.
Estimates are [E]: half a day to two days of agent work, not measured.
All commands run in this directory. `pnpm test` = `node --test test/*.test.ts`; `pnpm check` = typecheck + test + lint.

**The first five (MKR-001..MKR-005) have no dependencies and can start in parallel.** Together they replace the stubs on the main path (canonical hash, policy parse, evaluation, state machine, a test signer) and an agent finishing them can already run a policy through a full propose/approve cycle in a test.

Status key: TODO, IN-PROGRESS, DONE, BLOCKED.

---

### Wave 1: pure core (no network)

#### MKR-001: Canonical JSON (RFC 8785 subset) and policyHash
- Status: DONE (2026-11-08): RFC 8785 subset canonicaliser and untagged policyHash; 41 vectors (RFC 8785 sorting/escaping examples in the subset plus edge cases), every unsupported value throws; byte-identical to `scripts/jcs_reference.py` for the example policy and 300 generated documents (`cmp` acceptance holds); hash recorded in `fixtures/policies/example-treasury.policy.hash`. Not done: cyberphone vectors (SPEC 3.4 c, licence check not made) and a second agent's implementation (3.4 d). SHA-256 moved to `@noble/hashes` (audited) so the core also runs in the browser. Deps: none. Size [E]: 1 day.
- Files: `src/canonical.ts`, `src/policy/hash.ts`, `test/canonical.test.ts`, `fixtures/vectors/jcs/*.json`, `scripts/jcs_reference.py` (independent reference).
- Acceptance: (1) `pnpm test` includes at least 40 canonicalisation vectors incl. SPEC 3.4 (a)-(c); (2) every unsupported value in SPEC 3.1 throws `MkrError` code `MKR_E_CANON_UNSUPPORTED_VALUE`; (3) `node src/cli.ts policy canonicalize fixtures/policies/example-treasury.policy.json | cmp - <(python3 scripts/jcs_reference.py fixtures/policies/example-treasury.policy.json)` exits 0 (Python `json.dumps(sort_keys=True, separators=(",",":"), ensure_ascii=False)` is an independent implementation for this subset; document where it differs and why the subset avoids it); (4) `node src/cli.ts policy hash <file>` prints 64 lowercase hex and equals `sha256sum` of the canonical bytes; (5) the value is recorded in `fixtures/policies/example-treasury.policy.hash`.
- Test: `pnpm test`.

#### MKR-002: PolicyDoc parser and validator
- Status: DONE (2026-11-08): tokenizer with duplicate-key/null/float/unsafe-int detection, structural + semantic validation collecting all violations; all 20 invalid fixtures produce their code; multi-fault test; parser-accepted documents pass the JSON Schema. Added PD_SYNTAX and PD_MISSING_FIELD (SPEC 2.4) and a precise PD_DEAD_RULE (SPEC 2.5). Deps: none. Size [E]: 1.5 days.
- Files: `src/policy/parse.ts` (+ a duplicate-key-detecting JSON tokenizer), `test/policy-parse.test.ts`.
- Acceptance: (1) `fixtures/policies/example-treasury.policy.json` parses with zero violations; (2) for every entry in `fixtures/policies/invalid/EXPECT.json`, `parsePolicyDoc` returns a violation with the expected code (test iterates the file); (3) a document with three independent faults returns all three; (4) strkey checksum validation implemented without the SDK's throwing helpers leaking (use `StrKey.isValidEd25519PublicKey` / `isValidContract` from `@stellar/stellar-sdk`); (5) `node src/cli.ts policy validate <file> --json` prints `{"ok":true}` or `{"violations":[...]}` and exits 0/1; (6) a document passing the parser also passes `schemas/policy-doc.schema.json` (test).
- Test: `pnpm test`.

#### MKR-003: Policy evaluation
- Status: DONE (2026-11-08): 31 table cases covering every DenyReason, boundaries, merged requirement, windows, determinism under rule shuffling (found and fixed an order-dependent reason), no-I/O check. Most-specific no-match reason and pre-simulation deny check recorded in SPEC 4.2. Deps: none (works on parsed objects; parser not required). Size [E]: 2 days.
- Files: `src/policy/evaluate.ts`, `test/evaluate.test.ts`.
- Acceptance: table-driven tests with at least 30 cases covering every `DenyReason`; nested-node coverage (a deny rule matching a sub-invocation denies the request); amounts as `bigint` with i128 edges; rolling-limit arithmetic including exact boundary (`total == max` allowed, `+1` denied); window boundaries (`startUtc` inclusive, `endUtc` exclusive, day change); merged requirement takes max/union/intersection (SPEC 4.4); determinism: rule array shuffled gives an identical `PolicyDecision`; `evaluate` performs no I/O and reads no clock (test passes a frozen `nowUnix`, lint rule forbids `Date.now`/`fetch` in `src/policy/`).
- Test: `pnpm test`.

#### MKR-004: Workflow reducer (`applyEvent`)
- Status: DONE (2026-11-08): reducer with every SPEC 5.3 row; S1-S4 dedicated tests; seeded property test over 10,000 sequences (SEED to replay); legalNextEvents check. `cancelled` added vs the brief as planned. Mutation check: removing the S1 guard is caught (an isolated S1 case was added after the first mutation survived), removing S3 is caught. Tests were written after the code in this run, not test-first. Deps: none (attestation verifier injected via `TransitionContext`; only `host-asserted` is exercised until MKR-006). Size [E]: 2 days.
- Files: `src/workflow/machine.ts`, `test/machine.test.ts`, `test/machine.property.test.ts`.
- Acceptance: (1) every row of SPEC 5.3 has a positive and a negative test; (2) S1 to S4 (SPEC 5.5) each have a dedicated test; (3) property test with a seeded PRNG (seed printed on failure) generates at least 10,000 random event sequences over a 4-principal policy and asserts after every step: maker never in `approvals`; no principal twice; terminal states absorb; `approved` implies both groups at `min`; `signed` implies `approved` first and `nowUnix >= signingEligibleAt`; (4) cancelled added vs the brief is noted in the ticket DONE line; (5) `legalNextEvents` agrees with `applyEvent` (every returned event applies, a sampled illegal one throws).
- Test: `pnpm test`.

#### MKR-005: StubSigner (test signer)
- Status: DONE (2026-11-08): StubSigner with runtime Keypair.random() in a private field, never serialised (test + source check); sign/decline/pending-then-sign; refuses to sign an auth entry whose preimage hash does not match. Also the runtime-key signer used on testnet. Deps: none. Size [E]: 0.5 day.
- Files: `src/signer/stub.ts`, `test/stub-signer.test.ts`.
- Acceptance: throwaway keys from `Keypair.random()` generated in the constructor and never serialised (no `fs`, `console` or `JSON.stringify` of the keypair in `src/signer/stub.ts`; lint rule added to `scripts/lint.ts`); scripted modes `sign`, `decline`, `pending-then-sign`; `signMessage` output verifies with `Keypair.verifyMessage`; `signTransaction` adds a decorated signature that verifies; `signAuthEntry` returns an entry whose signature verifies over `preimageHash` (uses `authorizeEntry` with a callback); two instances have different addresses; `addresses()` lists them.
- Test: `pnpm test`.

### Wave 2: audit, approvals, orchestration

#### MKR-006: Approval statement and SEP-53 attestation
- Status: DONE (2026-11-08): approval statement/message/digest; SEP-53 verification; every statement field tamper, wrong address, replay and disallowed host-asserted refused. The CLI statement command works against a --state dir. Deps: MKR-001, MKR-004. Size [E]: 1 day.
- Files: `src/workflow/approval.ts` (new), `src/workflow/machine.ts` (`verifyApproval`), `test/approval.test.ts`.
- Acceptance: `approvalStatement`/`approvalMessage`/`approvalDigest` implemented per SPEC 5.4; `verifyApproval` accepts a SEP-53 signature made by `StubSigner.signMessage` and rejects: wrong address, tampered field (each field of the statement), replay on another request, `host-asserted` when not allowed; `node src/cli.ts approval statement <id> ...` prints the message string; the machine rejects an approval whose statement `requestId`/`policyHash`/`intentDigest` differ from the record.
- Test: `pnpm test`.

#### MKR-008: AuditLog, MemoryAuditStore, verify
- Status: DONE (2026-11-08): AuditLog, MemoryAuditStore, pure verifyEntries (also used in the browser); one test per tamper class plus anchored-head truncation; 1,000 entries verify well under 2 s; CLI audit verify/head; schema validation. Deps: MKR-001. Size [E]: 1 day.
- Files: `src/audit/log.ts`, `test/audit.test.ts`, `fixtures/audit/*.jsonl`.
- Acceptance: append builds `seq`, `prevHash`, `hash` per SPEC 8.2; concurrent appends with a stale `expectedSeq` throw `MKR_E_AUDIT_APPEND_CONFLICT`; `verify` detects each of: edited field, deleted middle entry, reordered entries, wrong genesis, bad shape, duplicate seq (one test each, naming the failing `seq` and reason); 1,000-entry log verifies in under 2 s [E]; `node src/cli.ts audit verify <log.jsonl>` exits 0/1; `audit head` prints `{seq,hash}`; entries validate against `schemas/audit-entry.schema.json`.
- Test: `pnpm test`.

#### MKR-007: FileAuditStore (JSON Lines)
- Status: DONE (2026-11-08): FileAuditStore (canonical JSON lines, fsync, lock file, mode 0600, partial-line detection and repair). Two-process conflict test passes. The `--repair` CLI flag is not wired (library `repair()` only). Deps: MKR-008. Size [E]: 1 day.
- Files: `src/audit/log.ts`, `test/audit-file.test.ts`.
- Acceptance: one canonical entry per line; `fsync` on append; second writer process gets `MKR_E_AUDIT_APPEND_CONFLICT` (test spawns two `node` processes); truncated last line (simulated crash) is detected by `verify` and `append` refuses to continue until repaired by an explicit `--repair` that moves the partial line to `<log>.partial` and records an `audit.checkpoint`; file created with mode 0600.
- Test: `pnpm test`.

#### MKR-009: RequestService and the request CLI
- Status: DONE (2026-11-08): RequestService (propose/approve/reject/cancel/expire, rolling spend from the projection, projection rebuilt from the log alone, tested identical), CLI request/approval commands over --state. Instead of `scripts/demo-offline.ts` the offline end-to-end is `test/service.test.ts` and the testnet one is MKR-031. Deps: MKR-002, MKR-003, MKR-004, MKR-006, MKR-007, MKR-008. Size [E]: 2 days.
- Files: `src/service/requests.ts` (new), `src/cli.ts`, `test/service.test.ts`.
- Acceptance: `propose` (policy evaluation, request id, pinned requirement, audit entries `request.proposed` or `request.policy_denied`), `approve`, `reject`, `cancel`, expiry sweep; the request projection is rebuilt from the audit log alone (test deletes the projection and rebuilds it identically); rolling spend is computed from the projection (SPEC 4.5); CLI `request propose|show|approve|reject|cancel|list` work end to end with `--state <dir>` using `StubSigner` attestations; a script `scripts/demo-offline.ts` runs a full propose, two approvals, threshold, cooldown (injected clock) and prints the audit log; `node scripts/demo-offline.ts` exits 0.
- Test: `pnpm test`.

### Wave 3: Soroban authorisation entries

#### MKR-016: SPIKE: capture auth-entry fixtures on testnet and settle the multi-signer questions
- Status: IN-PROGRESS (2026-11-08): single-key case answered on testnet (addressV2 entry from a second G signer passes enforce simulation, SPEC 7.11, recorded run). U1 (multisig G account), U2 (authMode for non-root frames) and the six capture cases are not done. Deps: none (needs network). Size [E]: 2 days.
- Question: U1 (does a G account with several signers authorise an address-credential entry with several signatures; threshold; ordering), U2 (`authMode` needed for non-root frames), U5 (Protocol 30 effects, if testnet has voted by then).
- Method: implement `fixtures/capture/capture-auth-entries.ts`; on **testnet only** with throwaway keys from `Keypair.random()` (never written), build the six cases listed in that file, simulate in `record` and `enforce` modes, try 1-of-2 and 2-of-2 signatures on a multisig G account's entry, record RPC responses.
- Decision rule: if two-signature entries from a G account are accepted at the account's medium threshold, add `AuthSignerNode` multi-signature support for classic accounts (SPEC 7.4 updated first) and size MKR-013; if not, one signer per classic slot and multi-signer accounts must use the envelope path. Record results in SPEC 7.11 with `[P]` and the ledger numbers.
- Acceptance: `fixtures/auth-entries/<case>/` exist with `*.provenance.json` validating against `schemas/provenance.schema.json`; `pnpm lint` passes (no seeds); SPEC 7.11 updated; written findings in the DONE line.
- Test: `pnpm test` (fixtures load).

#### MKR-011: ScValJson mapping and invocation tree digest
- Status: DONE (2026-11-08): scValToJson/jsonToScVal round-trip (2,000 generated values incl. 128/256-bit edges, schema-valid), tree digest independent of nonce/expiry and sensitive to every listed change; flattening for evaluation. Timepoint/Duration/Option fail closed (MKR-018). Deps: MKR-001. Size [E]: 1.5 days.
- Files: `src/auth/scval.ts` (new), `src/auth/tree.ts` (new), `test/scval.test.ts`.
- Acceptance: `scValToJson`/`jsonToScVal` round-trip for every ScVal type in SPEC 5.2 (property test over generated values); map key order preserved; i128/u128/i256/u256 round-trip at +-2^127 edges; `invocationTreeDigest` is independent of nonce and expiry and changes when any arg, function, contract or sub-invocation changes (tests); built from SDK-constructed `SorobanAuthorizationEntry` objects offline; output validates against `schemas/action-request.schema.json` `$defs/scval`.
- Test: `pnpm test`.

#### MKR-010: Plan: decode simulated entries into slots
- Status: DONE (2026-11-08): planAuth with injected deps; slots for address entries only; preimage hash recomputed in test; stable ids; PAYLOAD_MISMATCH and SIMULATION_FAILED tested; exercised on testnet. addressWithDelegates decode is via the SDK but untested (no fixture). Deps: MKR-011. Size [E]: 2 days.
- Files: `src/auth/plan.ts`, `test/plan.test.ts`.
- Acceptance: offline, with SDK-constructed simulation responses (and the MKR-016 fixtures when present): `address`, `addressV2`, `addressWithDelegates`, and `sourceAccount` entries decode; slots only for address-type entries; `validUntil` written into each entry and `preimageHash` equals `SHA-256(buildAuthorizationEntryPreimage(...).toXDR())` (test recomputes); `planId`/`slotId` stable across runs; tree digest mismatch yields `MKR_E_PAYLOAD_MISMATCH`; simulation error yields `MKR_E_SIMULATION_FAILED` with the contract error text; `AuthDeps` is injected (no network in tests).
- Test: `pnpm test`.

#### MKR-012: Bundle and share verification
- Status: DONE (2026-11-08): toBundle (schema-valid) and verifyCollectedShare with one test per failure mode. Contract-account shares: structural check only, as specified, but no contract-account test yet. Deps: MKR-010, MKR-005. Size [E]: 1.5 days.
- Files: `src/auth/bundle.ts`, `test/bundle.test.ts`.
- Acceptance: `toBundle(plan)` validates against `schemas/auth-bundle.schema.json`; `verifyCollectedShare` accepts a valid ed25519 share made with `StubSigner` and rejects (one test each): different nonce, different expiry, different rootInvocation, different address, missing signature, signature over another slot's hash, expired slot, unknown slot; contract-account share passes structural checks only (documented in the test name).
- Test: `pnpm test`.

#### MKR-013: Merge bundles and completeness
- Status: DONE (2026-11-08): mergeBundles commutative/associative/idempotent over 1,000 seeded cases; conflicts and foreign plans refused; isComplete. Deps: MKR-012. Size [E]: 1 day (+1 if MKR-016 finds multi-signature classic nodes).
- Files: `src/auth/bundle.ts`, `test/merge.property.test.ts`.
- Acceptance: property tests (seeded, 1,000 cases): `merge(a,b) == merge(b,a)`, associativity, idempotence; different `planId` refused; conflicting signatures for the same node refused; `isComplete` true only when every slot node has a verified share; merging in any order of three signers gives byte-identical bundles.
- Test: `pnpm test`.

#### MKR-014: Re-plan on expiry
- Status: TODO (2026-11-08): `replanAuth` re-plans and the service records `auth.planned` with reason `replan`, but approval invalidation on digest change and the stale-plan workflow are not tested. Deps: MKR-010, MKR-013. Size [E]: 1 day.
- Files: `src/auth/plan.ts`, `test/replan.test.ts`.
- Acceptance: re-plan changes `validUntil` and nonces, discards all shares, emits an `auth.planned` audit entry with `reason: "expiry"`; approvals survive when the tree digest is unchanged and are void when it changed (workflow event `expired`-like path defined and tested); a plan within `SAFETY_LEDGERS` of expiry is reported stale.
- Test: `pnpm test`.

#### MKR-015: Assembly, enforce-mode simulation, envelope signatures
- Status: DONE (2026-11-08): assembly in plan order, enforce-mode failure carries the contract error, stale plan refused, envelope signature merge refuses foreign keys and other transactions; testnet run passed enforce simulation (via the e2e script, not a separate assemble-testnet.ts). Multi-node (delegates) entries are refused (MKR-040). Deps: MKR-013. Size [E]: 2 days.
- Files: `src/auth/assemble.ts`, `test/assemble.test.ts`, `scripts/assemble-testnet.ts`.
- Acceptance: offline tests with injected `simulate`: entries placed in plan order, enforce-mode failure surfaces the contract error, stale plan refused; `addEnvelopeSignature` merges decorated signatures and refuses a signature that does not verify over the envelope hash; **testnet** run of `scripts/assemble-testnet.ts` (throwaway funded keys, a two-party `transfer`) produces an envelope that `simulateTransaction` (enforce) accepts; the script submits nothing (submission is MKR-027).
- Test: `pnpm test`; `node scripts/assemble-testnet.ts` (network).

### Wave 4: control actions and signer adapters

#### MKR-018: SPIKE: SEP-57 Draft vs OpenZeppelin `rwa` crate
- Status: IN-PROGRESS (2026-11-08): names and argument order checked against OZ stellar-tokens 0.7.1 source and set_address_frozen executed on testnet (SPEC 6.1). Events, role model and 0.8.0 comparison open; no drafts/ note yet. Deps: none. Size [E]: 1 day.
- Question: do function names, argument order, auth model (`operator` vs `caller`), events and the `pause` doc glitch in SEP-57 v0.4.0 match `OpenZeppelin/stellar-contracts` `packages/tokens/src/rwa` at its latest release (v0.8.0 at discovery)? Is there an `unfreeze` function? Which role must the operator hold (OZ role-manager)?
- Method: read the crate and its tests; build the `rwa` example on testnet with a throwaway admin; call `set_address_frozen`, `forced_transfer`, `pause` in simulation.
- Decision rule: templates follow the deployed crate version that tests pass against; any difference from the Draft goes in SPEC 6.1 with `[P]` and a drafts/ note for the user to send to OZ (G-OUTREACH). If the crate differs by more than names, pin the version in `buildControlAction` and add a `contractVersion` field.
- Acceptance: SPEC 6.1 updated with the crate commit; `fixtures/control/*.json` of simulated invocations with provenance.
- Test: `pnpm test`.

#### MKR-017: SEP-57 control-action builders
- Status: DONE (2026-11-08): builders for freeze/unfreeze (full and partial), forced_transfer, pause/unpause; validation, summaries, warnings; integration with evaluate on the example policy; CLI `control build`. Deps: MKR-011 (and MKR-018 for argument truth). Size [E]: 1.5 days.
- Files: `src/control/sep57.ts`, `test/sep57.test.ts`.
- Acceptance: `buildControlAction` for each kind returns the SPEC 6.1 function and typed args; invalid addresses, negative or non-decimal amounts, equal `from`/`to`, token that is not a `C` address are `MkrError`; summary text matches snapshot tests; output feeds `evaluate` (an integration test builds a freeze, evaluates it against the example policy and gets `allow` with 2 checkers + 1 admin, and a `mint` is denied by `deny-rwa-mint-burn`); `node src/cli.ts control build freeze --token C... --operator G... --user G... --json` works.
- Test: `pnpm test`.

#### MKR-019: SPIKE: SEP-43 and SEP-53 wallet conformance
- Status: TODO. Deps: none. Size [E]: 1.5 days.
- Question: for Freighter, xBull, Lobstr (via Stellar Wallets Kit source and docs): what exactly do `signAuthEntry` (input: preimage vs entry; output: signature vs hash) and `signMessage` (SEP-53 framing vs the "HEX-encoded message" wording) do; which support contract-token calls; which show the auth tree.
- Method: read module source in `Creit-Tech/Stellar-Wallets-Kit` and wallet repos read-only; testnet runs need a human with a browser wallet, which is the user's step: list them in `drafts/wallet-conformance-checklist.md` and mark those rows `BLOCKED(user)`.
- Decision rule: if a wallet's `signMessage` does not verify with `Keypair.verifyMessage`, the SEP-43 adapter marks it `approvals: false` and checkers using it must use `host-asserted` or another wallet.
- Acceptance: `docs/WALLET-MATRIX.md` (new, tags [P]/[U] per cell, dated); SPEC 5.4/9.2 updated.
- Test: none (docs).

#### MKR-020: SEP-43 adapter
- Status: TODO. Deps: MKR-019, MKR-005. Size [E]: 1.5 days.
- Files: `src/signer/adapters.ts` (or `src/signer/sep43.ts`), `test/sep43.test.ts`.
- Acceptance: adapter wraps an injected object with the SEP-43 methods; a fake wallet in tests implements the SEP; `signAuthEntry` sends the preimage XDR (SPEC 9) and maps the reply; errors in the SEP-43 error shape map to `declined`/`MKR_E_SIGNER_UNAVAILABLE`; capabilities derived from the matrix of MKR-019.
- Test: `pnpm test`.

#### MKR-021: KMS/HSM adapter
- Status: TODO. Deps: MKR-005. Size [E]: 1.5 days.
- Files: `src/signer/kms.ts`, `test/kms.test.ts`, `docs/KMS.md`.
- Acceptance: depends on an injected `Ed25519Signer {publicKey(): Uint8Array; sign(data): Promise<Uint8Array>}`; signs envelope hash, auth preimage hash, and SEP-53 messages; test double is `Keypair`; `docs/KMS.md` lists which clouds' KMS offer Ed25519 as [U] items to verify (no vendor SDK dependency is added; no network in tests).
- Test: `pnpm test`.

#### MKR-022: XDR hand-off adapter (Stratum, Refractor)
- Status: TODO. Deps: MKR-005. Size [E]: 1.5 days.
- Files: `src/signer/xdr-handoff.ts`, `test/xdr-handoff.test.ts`.
- Acceptance: `export(envelope)` returns base64 XDR, a file path variant, and a Stratum import link in the format Stratum's `src/lib/urlState.ts` accepts (read that file first; record the format in SPEC 9.3); `import(signedXdr)` verifies the signatures added belong to the expected signer set and the transaction hash is unchanged; Refractor polling is injected and off by default; the adapter refuses to be used for `signAuthEntry` (returns `declined` with reason "Stratum cannot collect authorization entries").
- Test: `pnpm test`.

#### MKR-023: Custody-vendor API adapter
- Status: BLOCKED(vendor access, G-OUTREACH). Deps: MKR-005. Size [E]: 2 days.
- Question: do Fireblocks, BitGo, Taurus, Dfns expose Soroban auth-entry or raw-message signing for Stellar via API? Evidence so far: Fireblocks says Soroban tokens unsupported (2026-06-23, [S]); BitGo lists classic Stellar tokens only [S].
- Unblock: the user obtains sandbox access or written answers; agent drafts the questions in `drafts/custody-questions.md`.
- Acceptance (when unblocked): asynchronous ticket flow works against the vendor sandbox.

### Wave 5: service surface and hardening

#### MKR-024: Audit export
- Status: DONE (2026-11-08): jsonl and csv (RFC 4180, formula guard), control-actions filter, golden file `fixtures/testnet/e2e-control-actions.csv`, head line. Deps: MKR-008. Size [E]: 1 day.
- Files: `src/audit/export.ts`, `test/export.test.ts`.
- Acceptance: `jsonl`, `csv` (RFC 4180 quoting; formula-injection guard: cells starting with `=+-@` are prefixed with `'`), `--control-actions` filter; `node src/cli.ts audit export <log> --format csv --control-actions` output matches a golden file; export of a verified log includes the head hash line.
- Test: `pnpm test`.

#### MKR-025: HTTP server
- Audit fixes (2026-11-08): `mkr serve --tokens <map.json>` (bearer token to principal), startup warning when running without caller identity, note when `--rpc` is missing; loopback Host check and foreign-Origin refusal; `createRpcSubmitter` refuses to be built for the public network without `allowMainnet`. Test added in `test/service.test.ts`. Open: the `--allow-mainnet-submit` flag is not compiled out (G-VALUE).
- Status: DONE (2026-11-08): node:http server for every OpenAPI path, injected bearer-to-principal mapping, 127.0.0.1 default, 1 MiB limit, error mapping, optional CORS allow-list for the console. `mkr serve --state` works. No request logging at all (so nothing sensitive is logged). Deps: MKR-009, MKR-015. Size [E]: 2 days.
- Files: `src/api/server.ts`, `src/api/auth.ts`, `test/server.test.ts`.
- Acceptance: every path in `openapi/openapi.yaml` is routed; bearer token to principal mapping is an injected function; binds `127.0.0.1` by default; request body limit 1 MiB; JSON only; error shape per SPEC 10.3; no endpoint logs a body that can contain signatures except as digests; `mkr serve` starts and `GET /v1/healthz` answers.
- Test: `pnpm test`.

#### MKR-026: Policy registry and supersession
- Status: DONE (2026-11-08): register requires admin (both versions when superseding), idempotent, unknown supersedes refused, superseded policy refuses new proposals, policy.registered entry. Deps: MKR-009. Size [E]: 1 day.
- Files: `src/service/policies.ts`, `test/policies.test.ts`.
- Acceptance: register requires admin; same document registers idempotently; `supersedes` must reference a registered hash (`PD_SUPERSEDES_UNKNOWN`); superseded policy refuses new proposals but in-flight requests complete (SPEC 5.6); `policy.registered` audit entry; listing shows `supersededBy`.
- Test: `pnpm test`.

#### MKR-027: Submitter
- Status: DONE (2026-11-08): RPC submitter with bounded polling, idempotent per envelope hash; mainnet refused unless allowMainnetSubmit (tested); failed submit stays signed with request.submit_failed (tested). Deps: MKR-015. Size [E]: 1 day.
- Files: `src/service/submit.ts`, `test/submit.test.ts`.
- Acceptance: `submit` calls RPC `sendTransaction` then polls `getTransaction` with a bounded timeout; refuses `mainnet` unless `allowMainnetSubmit` (`MKR_E_MAINNET_SUBMIT_BLOCKED`, G-VALUE) even when the policy says mainnet; failure leaves the record `signed` with `request.submit_failed`; double submit of the same envelope hash is idempotent; tests use an injected RPC.
- Test: `pnpm test`.

#### MKR-028: Threat model
- Status: TODO. Deps: none. Size [E]: 1 day.
- Files: `docs/THREAT-MODEL.md` (new).
- Acceptance: STRIDE table per flow in SPEC section 1; each threat has mitigation, test id or `OPEN`; includes at least: approval replay, TOCTOU between approval and signing, tree drift after approval, malicious signer returning altered entry, malicious bundle relay, audit truncation, clock manipulation, policy downgrade by superseding, maker-checker collusion, host-asserted spoofing, dependency compromise, log injection through free-text fields; every `OPEN` item is listed in [Risks](#risks).
- Test: none (docs); reviewed in MKR-033.

#### MKR-029: OpenAPI conformance test
- Status: TODO. Deps: MKR-025. Size [E]: 1 day.
- Acceptance: a test parses `openapi/openapi.yaml` (use a small YAML-to-JSON dev dependency or convert once to JSON), starts the server, calls every operation with generated examples, and validates every response body against the declared schema with ajv; undeclared status codes fail the test.
- Test: `pnpm test`.

#### MKR-030: Fuzz and differential tests for parser and canonicaliser
- Status: TODO. Deps: MKR-001, MKR-002. Size [E]: 1 day.
- Acceptance: seeded generator produces at least 50,000 documents (valid, near-valid mutations of the example, hostile Unicode); canonical output equals `scripts/jcs_reference.py` for all accepted values; the parser never throws anything other than `MkrError`; no input takes longer than 100 ms [E]; run time under 60 s.
- Test: `pnpm test` (CI size) and `node scripts/fuzz.ts --iterations 500000` (manual).

#### MKR-031: End-to-end testnet demo (SEP-57 freeze with maker-checker and multi-party authorisation)
- Status: DONE (2026-11-08): `scripts/e2e-testnet.ts` (pnpm e2e:testnet) deploys the DEMO-ONLY OZ RWA wrapper, runs 20 API steps including 8 refusals, freezes the holder (tx be6b6fea…, ledger 5,622,041), reads is_frozen=true, verifies the audit chain. Recorded in fixtures/testnet/ with provenance. docs/E2E.md not written; DEMO.md covers it. Deps: MKR-009, MKR-013, MKR-015, MKR-017, MKR-018, MKR-027. Size [E]: 2 days.
- Files: `scripts/e2e-testnet.ts`, `docs/E2E.md`.
- Acceptance: on testnet, with throwaway keys: deploy an OZ rwa token (script from MKR-018), propose `freeze` as maker, approve by two checkers and one admin (SEP-53 attestations), cooldown (set to 0 for the demo), plan auth, collect an entry from a second address using `StubSigner`, assemble, sign, submit, observe `is_frozen == true`; `mkr audit verify` passes on the produced log; the log and a transcript are saved under `out/` (gitignored) and the explorer links are in `docs/E2E.md`. Mainnet is not touched.
- Test: `node scripts/e2e-testnet.ts` (network, writes testnet only).

#### MKR-032: Audit checkpoints and anchoring interface
- Status: TODO. Deps: MKR-008, MKR-006. Size [E]: 1 day.
- Acceptance: `checkpoint()` appends `audit.checkpoint` signed through an adapter `signMessage`; `verify({anchoredHead})` fails when the log is shorter than or differs from the anchored head; an `Anchor` interface with a file-based sample and no network implementation; documented that real anchoring is a host decision (SPEC 8.5).
- Test: `pnpm test`.

#### MKR-033: Counsel and security review package
- Status: BLOCKED(G-LEGAL, user decision to engage counsel and a security reviewer). Deps: MKR-028. Size [E]: 1 day to assemble.
- Output: `docs/REVIEW-PACKAGE.md` with audit-scope manifest (modules, hashes, commit), threat model, the questions in [Risks](#risks) section "Review before anyone holds keys", and a list of what the reviewers should not assume. The agent assembles; the user engages reviewers.
- Acceptance: file exists; every item in RISKS "Review before anyone holds keys" is referenced.

#### MKR-034: Operator runbook
- Status: TODO. Deps: MKR-025. Size [E]: 1 day.
- Files: `docs/RUNBOOK.md`.
- Acceptance: deployment hardening (bind, TLS terminator, token issuance outside), log backup and anchoring routine, incident response for "approval given to wrong request", "signer compromised", "policy compromised", restore from audit log, upgrade procedure keeping `policyHash`; states plainly that the service holds no keys and cannot stop a key holder.

#### MKR-035: Draft note for the Stratum maintainer
- Status: TODO. Deps: MKR-022. Size [E]: 0.5 day.
- Output: `drafts/stratum-note.md` (not sent; G-OUTREACH): what the XDR hand-off needs from Stratum (stable import link format, no breaking change notice), what this layer adds, no request that duplicates their features. The user decides whether to send.
- Acceptance: file exists; contains only claims traceable to PRIOR-ART.

---

### Wave 6: MVP run (2026-11-08)

#### MKR-036: DEMO-ONLY RWA token for testnet
- Status: DONE (2026-11-08): `contracts/rwa-demo` wraps OpenZeppelin stellar-tokens 0.7.1 RWAToken + Pausable with one operator (dependency, not copied). 4 contract tests; fmt and clippy -D warnings clean; wasm built with `stellar contract build` (21,371 bytes, sha256 48b6e9c5…8e1a) and committed as `fixtures/wasm/rwa-demo.wasm`. Mint/transfer/forced_transfer need identity and compliance contracts and are not wired.

#### MKR-037: Demo server and wallet simulator
- Audit fixes (2026-11-08): `/demo/*` routes run after authentication; Host and Origin guards in `startServer`; friendbot retry/timeout; retries for account reads and simulation; `onInternalError` hook logs the cause behind a 500 in `demo:serve`; CORS ports 4173-4182 and 5173-5182. Re-driven end to end: freeze tx `87775496…f233a7`, ledger 5,628,989, `is_frozen = true`. Open: the simulator still signs for any local caller that passes the checks (DEMO-ONLY, documented in DEMO.md).
- Status: DONE (2026-11-08): `pnpm demo:serve` creates a testnet world (runtime keys, friendbot, token deploy), registers the policy and serves the API on 127.0.0.1:8787 with `/demo/*` wallet-simulator routes. Driven end to end from the web console on 2026-11-08 (freeze tx in ledger 5,622,359).

#### MKR-038: Web approval console
- Audit fixes (2026-11-08): Policy view no longer overflows at 375-414 px; hero figure reworded to "N of N refused" with the scripted-attempt caveat; Live console selection no longer snaps back after a proposal. Screenshots in `docs/screenshots/` regenerated for overview, policy and the live run.
- Status: DONE (2026-11-08): `web/` (Vite, React, TS strict, Tailwind v4, kit tokens): overview, recorded run with in-browser re-verification of approvals and chain, live console over the API, policy viewer/editor/evaluator running the real core, audit viewer with tamper demo and exports. Data from `pnpm demo:data`.

#### MKR-039: Investor docs
- Status: DONE (2026-11-08): MVP-PLAN.md, DEMO.md, PITCH.md, DEPLOY.md, README status table.

#### MKR-040: Combine shares of multi-node (delegates) entries
- Status: TODO. Deps: MKR-016. `signedEntries` refuses entries with more than one signer node; combining node signatures into one entry is not implemented.

### Cross-project requests

- `docs/ARCHITECTURE.md` lists `PolicyDoc canonical JSON` as owned by maker-checker. Request: add a line that the schema lives at `projects/maker-checker/schemas/policy-doc.schema.json`, the hash rule is SPEC 3.2 (SHA-256 of RFC 8785 bytes, untagged), and that external signers MAY implement it from SPEC section 3 alone.
- `docs/SOURCES.md` lists `OpenZeppelin/stellar-contracts` licence as "OZ licence (check)": GitHub reports MIT (2026-10-31).
- No change needed to other projects.

## Testing

Runner: `node --test test/*.test.ts` (Node 24, type stripping, no build). Commands: `pnpm typecheck`, `pnpm test`, `pnpm lint`, `pnpm check` (all three). Network tests are marked in their ticket and are never part of `pnpm test` unless an env var (`MKR_NETWORK=1`) is set.

### Strategy by layer

| Layer | Technique | Where |
|---|---|---|
| Canonicalisation | RFC 8785 vectors; independent reference (`scripts/jcs_reference.py`); differential fuzz | MKR-001, MKR-030 |
| Policy parse/validate | one fixture per violation code (`fixtures/policies/invalid/EXPECT.json`); multi-fault documents; schema/parser agreement | MKR-002 |
| Evaluation | table-driven (>= 30 cases), boundaries, determinism under rule shuffling, no I/O | MKR-003 |
| Workflow | transition table tests + seeded property tests of SoD invariants S1 to S4 over >= 10,000 random event sequences | MKR-004 |
| Attestation | tamper every field of `ApprovalStatement`; replay across requests | MKR-006 |
| Audit | one test per tamper class; two-process append conflict; crash-truncation | MKR-007/008 |
| Auth entries | SDK-built entries offline; merge algebra property tests; failure-mode list SPEC 7.10 | MKR-010..015 |
| Adapters | interface contract suite run against every adapter with a fake backend | MKR-005/020..022 |
| HTTP | OpenAPI conformance (every operation, every declared status) | MKR-029 |
| End to end | testnet script with throwaway keys | MKR-031 |

### Property-test conventions

A tiny seeded PRNG (xorshift128+ or mulberry32; no dependency) in `test/helpers/prng.ts`. Every property test prints its seed on failure and accepts `SEED=<n>` to replay. Generators produce events with a bias toward illegal ones (wrong actor, repeated approver, late events) so guards are exercised.

### Fixtures

- Policies: `fixtures/policies/` (valid example, 20 invalid derivatives; regenerate with `node scripts/make-invalid-fixtures.ts`).
- Auth entries: `fixtures/auth-entries/<case>/` captured on testnet by `fixtures/capture/capture-auth-entries.ts` (MKR-016). Each file has `<name>.provenance.json` (script, RPC URL, ledger, capture date, `containsSecrets:false`; schema `schemas/provenance.schema.json`).
- Addresses in fixtures are public. Synthetic strkeys derived from byte patterns have no known private key. **No seed, mnemonic or funded mainnet account may appear in any fixture**; `pnpm lint` fails on seed-shaped strings (G-SECRETS).
- Throwaway keys exist only in memory during a test or demo run.

### How to capture a new fixture

1. Write or extend the case in `fixtures/capture/capture-auth-entries.ts`.
2. Run it against testnet: `node fixtures/capture/capture-auth-entries.ts https://soroban-testnet.stellar.org fixtures/auth-entries`.
3. It generates throwaway keypairs, funds them with Friendbot, builds the transaction, simulates in the needed modes, and writes `request.json`, `simulation.json`, `entries.json` plus provenance. It does not sign anything it cannot discard and does not submit (MKR-031 is the only submitting script).
4. Run `pnpm lint` and `pnpm test`.

### What the tests must never do

Contact mainnet; write to mainnet; use a real person's address; log a signature value; depend on wall-clock time (inject `nowUnix`); depend on test order.

### Coverage expectations

No numeric coverage target (would be invented). Required: every `DenyReason`, every `PD_*` code, every row of SPEC 5.3, every failure mode of SPEC 7.10 and every tamper class of SPEC 8.6 has at least one named test; `pnpm test` lists them.

## Risks

Gates: see [`docs/GATES.md`](../GATES.md). Status date 2026-10-31. Likelihood/impact are judgements [I], not measurements.

### Gates that apply

| Gate | Where it bites here |
|---|---|
| G-SECRETS | No key material anywhere; `StubSigner` throwaway keys; lint on seed-shaped strings. |
| G-VALUE (closed) | No mainnet writes by agents; `Submitter` blocks mainnet by default; any pilot holding value needs an audit scope document, a cap and written user approval. |
| G-CRYPTO | Hand-written RFC 8785 canonicalisation is hash-critical. Not cryptography, but treated like it: independent vectors, differential reference, external review before anything holding value depends on the hash. SHA-256 and ed25519/SEP-53 come from `node:crypto` and the SDK. README says DEMO-ONLY. |
| G-LEGAL (closed for hosted/custody; open for local libraries) | Anything that looks like custody, hosted signing, sanctions screening, or retention of personal data. We build the library and local CLI/server only. See "Review before anyone holds keys". |
| G-LICENCE | Stratum (MIT), Perch (Apache-2.0), Tessera (Apache-2.0): ideas only, no code copied. |
| G-NOVELTY | PRIOR-ART carries the search and its limits; no "first" claims. |
| G-OUTREACH | Stratum maintainer, OZ, custody vendors: drafts only (MKR-035, MKR-018, MKR-023). |
| G-DTCC | DTCC maker-checker for its own service is a participant-UI feature [P via note]; no Stellar requirement exists. Never label output "DTC-compatible". |
| G-ZK | Not touched. |

### Risk register

| ID | Risk | L | I | Mitigation / owner |
|---|---|---|---|---|
| R-S1 | Off-chain policy is bypassed by anyone holding a key; users mistake it for custody control. | high | high | SPEC section 0; README banner; no "enforce" wording; recommend on-chain controls (account thresholds, SEP-57 roles) in parallel. |
| R-S2 | TOCTOU: transaction approved, then changed before signing (tree drift, different args). | med | high | Content-addressed request id; approvals bind `intentDigest`; plan re-checks tree digest; enforce-mode re-simulation; MKR-010/011/015. |
| R-S3 | Approval replay or forgery (host-asserted spoofing). | med | high | Statement binds request/policy/intent/decision/approver/nonce; SEP-53 signatures; host-asserted only where the policy allows and flagged in reports. |
| R-S4 | Separation of duties bypass (maker counts as checker; one person two approvals). | med | high | Invariants S1 to S4, property tests (MKR-004). |
| R-S5 | Malicious or buggy signer returns an altered auth entry. | med | high | `verifyCollectedShare` byte-compare except signature; ed25519 verification; enforce-mode simulation for contract accounts. |
| R-S6 | Audit log truncation or wholesale replacement. | med | high | Checkpoints and external head anchoring (MKR-032); verify with anchored head; documented as operator duty. |
| R-S7 | Clock manipulation (cooldown, windows, expiry). | med | med | Time is an input; host supplies a trusted clock; large skew alarms [U: not specified yet]. |
| R-S8 | Parser/canonicaliser differential: two implementations hash the same policy differently, so an external signer approves a different document. | med | high | Subset-only JCS, independent reference, fuzz (MKR-001/030). |
| R-S9 | Log injection or CSV formula injection via labels. | low | med | Labels are bounded and validated; CSV export prefixes risky cells (MKR-024). |
| R-S10 | Supply-chain compromise (`@stellar/stellar-sdk`, ajv). | low | high | Pinned lockfile; minimal deps; review before value. |
| R-T1 | Unknown on-chain rule for multi-signature G-account auth entries (U1) invalidates the classic multi-signer slot model. | med | med | Spike MKR-016 before MKR-013 sizing. |
| R-T2 | SEP-57 is a Draft; OZ implementation differs (arg order, roles). | med | med | Spike MKR-018; templates pin a contract version. |
| R-T3 | SEP-43 wallets differ on `signAuthEntry`/`signMessage` semantics; some cannot sign contract-token auth. | high | med | Wallet matrix (MKR-019); capability flags; adapters mark wallets unusable for approvals when SEP-53 verification fails. |
| R-T4 | Protocol 30 changes auth semantics or fees (votes 2026-11-03 testnet, 2026-11-23 mainnet). | low | med | Re-run MKR-016/031 after the testnet vote. |
| R-T5 | RPC state drift between plan and assembly changes sub-invocations. | med | med | Digest check; re-plan; failure-mode test (SPEC 7.10). |
| R-M1 | SDF ships js-stellar-sdk #1466/#1606 helpers; library pieces become redundant. | med | med | Keep unique value in policy format, SoD, audit; build thin wrappers; re-check each release (PRIOR-ART 5). |
| R-M2 | Stratum adds its own roles/audit, or a contract-based treasury (WarrantX, Aegis) gains institutional users. | med | med | Neutral interop (XDR hand-off); policy/audit format as the portable part; do not compete on UI. |
| R-M3 | No demand: DTC participants buy wallet tooling from custody vendors, not neutral kits (`notes/dtc_participant_package_and_requirements.md`: "Nobody I found sells a DTC-participant readiness product stand-alone"). | med | high | Design partners are custody/wallet vendors; demo with a SEP-57 freeze; do not build more than M7 before a partner exists. |
| R-M4 | Vendor APIs for Soroban signing do not exist (Fireblocks: Soroban tokens unsupported, [S]). | high | med | KMS adapter path (MKR-021); custody adapter BLOCKED. |
| R-L1 | The log is not a legally sufficient record for any regulator's recordkeeping rule. | med | med | Do not claim it; counsel (below). |
| R-L2 | Append-only log vs erasure rights. | low | med | No personal data in the log by design; reason text outside the log; counsel to confirm. |

### Review before anyone holds keys (counsel and security)

We never hold keys. This section lists what must be reviewed **before any operator runs this layer in front of real value, or before anyone builds a hosted variant or integrates a signer that holds keys on someone's behalf**. The scaffold itself touches none of this; the user engages the reviewers (G-LEGAL, G-OUTREACH). Nothing here is legal advice.

#### Counsel

1. **Does operating this layer constitute custody or "control" of digital assets** in the operator's jurisdictions, even though no key is held? The service decides when a transaction may be signed and can sequence signers; some regimes look at control, not key possession. Cover: US state money-transmitter and trust-company rules, NYDFS, MiCA (EU), UK, Singapore, as relevant to the first operator [U].
2. **Sanctions and KYC**: this layer does no screening. Does an operator relying on it for approvals create screening obligations at the approval step? (G-LEGAL.)
3. **Recordkeeping**: whether a hash-chained JSON log satisfies books-and-records, SOX or regulator retention rules; retention periods; WORM requirements; who must hold the anchor.
4. **Data protection**: principal ids, labels and any reason text; lawful basis; erasure vs append-only; cross-border transfer if logs are anchored externally.
5. **Liability and wording**: disclaimers ("not custody", "does not enforce on-chain"), indemnities in any open-source licence interplay (Apache-2.0 is as-is), representations made to institutions.
6. **Regulated-asset control actions** (freeze, forced transfer, pause): obligations of the issuer or transfer agent when these are executed; reporting (DTCC describes quarterly SEC reporting of root-wallet use [P via dtc-kit profile row `compliance.quarterly-sec-report-counts`]); whether the audit export is evidence or merely a convenience.
7. **Approval records as electronic signatures**: whether SEP-53 signatures by a wallet key count as approval evidence for internal-controls purposes.
8. **Outsourcing**: if an institution runs this layer via a vendor, the third-party-risk implications.

#### Security

1. **Independent code review and audit** of the pure cores (canonicalisation, evaluation, reducer, share verification, merge, audit chain) with the threat model (MKR-028) and a scope document. G-CRYPTO and G-VALUE stay closed until done.
2. **Formal or model-checked state machine**: SoD invariants S1 to S4 in a model (TLA+ or equivalent) in addition to property tests [U: not planned in tickets; recommend adding before value].
3. **Canonicalisation differential review** against at least one independent JCS library.
4. **Signer integration review**: for each adapter, who sees what is signed; clear-signing coverage; behaviour on malicious entries; for KMS, key policy, IAM, key rotation and audit of the KMS side; for custody vendors, their approval policies are separate controls that must not contradict this layer's.
5. **Deployment hardening**: authentication of callers (mTLS/OIDC), network position, secrets handling for tokens (no signer secrets exist in this service), log storage permissions, backup and anchoring, time source.
6. **Key ceremony and recovery are out of scope and unreviewed**: any operator needs their own (HSM ceremony, backup, break-glass).
7. **Penetration test** of the HTTP surface and of the bundle/relay path (malicious bundles).
8. **Dependency and supply-chain review** (`@stellar/stellar-sdk`, ajv dev only, Node version).
9. **Incident response**: runbook (MKR-034) reviewed; drill for "approval given to the wrong request" and "signer compromised".
10. **Protocol dependency review** after Protocol 30: auth semantics, fee model.

### Open questions for the user

1. Which first operator or design partner (custody vendor, DTC participant, issuer) do we build for? Without one, stop after M7 (R-M3).
2. Do you want the audit-anchoring interface to name a specific mechanism (WORM bucket, transparency log, ledger memo)? Left open (SPEC 8.5).
3. Do you accept host-asserted approvals at all, or should the first release require SEP-53 for every approver?
4. Should classic multisig threshold collection stay delegated to Stratum/Refractor (current plan) or be absorbed later?
5. Appetite to send the Stratum note (MKR-035) and a question to OpenZeppelin about SEP-57 argument order (MKR-018)?
6. Engage counsel/security now or after M7? (BUILD-PLAN M8.)

### What would make us stop

- SDF ships the js-stellar-sdk multi-party and readiness helpers **and** a policy/audit layer, or Stratum adds a server-side role/audit model: reassess (R-M1/R-M2); the portable policy and audit formats may still be worth publishing as a spec.
- MKR-016 shows Soroban auth for multi-signer accounts cannot be coordinated headlessly in a useful way.
- Counsel concludes that operating the layer is regulated activity in the first target jurisdiction and no operator will take that on (R-L1, legal item 1).
- No design partner by the end of M7.
- Any need to hold or see a private key to make the design work: that violates ADR-0003; stop and redesign.

## Prior art

Searched 2026-10-31 (G-NOVELTY). Method: read-only `gh api` repository metadata and shallow clones (never executed) for the repos below; GitHub repository search with `created:>=2026-01-01` for six queries (counts in section 3); installed-SDK type declarations; the discovery notes (re-checked where cheap). Trust tags per `docs/AGENT_GUIDE.md`. **Nothing here supports the words "first", "novel" or "nobody has built"**: earlier verdicts in this programme were wrong repeatedly (AGENT_GUIDE, Pitfalls), and section 4 lists what was not searched.

### 1. What exists

#### 1.1 `tupui/stellar-stratum` (the signer UI this layer sits on top of)
- Facts [P: GitHub API 2026-10-31; clone at commit `51f8db9c534c`, read 2026-10-31]: created 2025-08-31, last push 2026-10-27, 4 stars, not archived, **licence MIT** (`LICENSE`, "Copyright (c) 2025 Consulting Manao GmbH"; `package.json` `"license": "MIT"`). Browser dapp (Vite, React); deployment via Radicle Pages (README). The shallow clone shows one commit; history was not examined.
- Covers (README + code): multisig configuration with lock-out checks; review before signing (operations in words, asset issuers, config changes, nested token transfers inside contract calls, tx hash); signature verification per account; sharing via Refractor links or air-gapped QR (`src/pages/AirgapSigner.tsx`, `submitToRefractor` in `src/lib/stellar.ts`); wallets Freighter, xBull, Albedo, Lobstr, Ghostsig, Ledger, Trezor and others; contract calls for any Soroban contract incl. SACs (`src/lib/contract/invoke.ts`); import by XDR/SEP-7/QR/Refractor ID; 24 h transaction validity.
- **Refuses calls that need another address's authorisation entry** [P: `src/lib/contract/invoke.ts` `buildInvocationXdr`, the error string quoted in SPEC 7; `USER_FLOWS.md` says the same].
- What I did **not** find: a server, role model, proposer/approver separation, policy (limits, allow-lists), audit log, notifications. Basis: directory listing and a keyword search over `src` (role, policy, audit, approver, proposer, webhook, notif) which matched only protocol-registry "role" labels (`src/lib/protocols/registry.ts`) and a UI submit-log listener (`src/lib/submitLog.ts`). Absence in a shallow read is not proof; the maintainer may have unpublished work. Discovery note agrees [S: `screen_I4_wallets.md`].
- Licence consequence: permissive; we do not copy code (G-LICENCE), we integrate by XDR hand-off. Not in `docs/THIRD_PARTY.md` because nothing is copied.

#### 1.2 `stellar-registry/perch` (policy IR, read for ideas)
- Facts [P: API + clone commit `2258433aa340`, 2026-10-31]: created 2026-08-07, last push 2026-10-28, 1 star, **Apache-2.0**. "Composable policy layer for Soroban smart accounts: declarative policy IR, Rust+TS builders, lowering onto OpenZeppelin stellar-accounts."
- Ideas taken (reimplemented, nothing copied): canonical JSON with content hash as the identity of a reviewed policy (`CANONICAL.md`: RFC 8785 subset, `doc_hash = SHA-256(canonical bytes)`, domain-separated fragment hashes); fail-closed parsing (unknown fields, duplicate keys, unknown enum tags rejected; all violations collected); the explicit statement that per-invocation predicates cannot express cumulative limits and need a stateful sibling (`crates/perch-ir/src/lib.rs` header, issue #4). Differences: Perch lowers to on-chain OZ smart-account policy rules; ours is off-chain workflow with roles, approvals and an audit log, independent of OZ accounts. Perch's canonical form allows only `u32` numbers; ours needs ledger numbers and TTLs and uses strings for amounts.
- Not examined: Perch's recovery, ZK and relay packages; its audit status beyond `docs/audit-scope.md` existing.

#### 1.3 `Use-Tessera/tessera` (policy at the signer)
- Facts [P: API + clone commit `3eab31c3`, README read 2026-10-31]: created 2026-10-06, last push 2026-10-28, 1 star, Apache-2.0. "Threshold signing for Stellar: FROST signers that enforce their own policy. Rust core, policy engine, signer daemon and CLI." Any t of n parties sign as one ordinary account; each signer decodes the transaction (the README's browser checker also takes a Soroban authorization entry), checks a `policy.toml` (deny by default, per-transaction and periodic caps) and refuses what is outside it. Self-described "new and unaudited".
- Relation: different layer. Tessera enforces limits **inside each signer** on a single FROST group key; we sequence human approvals and keep evidence above whatever signers exist. A Tessera signer could sit behind our adapter interface. The discovery note's claim of a hash-chained audit log in Tessera [S] was **not verified** here (no match for "audit" in the README).

#### 1.4 Multisig tooling around it
- `stellar-expert/refractor` [P: API 2026-10-31]: MIT, created 2021-03-04, last push 2026-10-12, 5 stars. Pending-transaction storage and signature aggregation API. No roles or policy (per discovery note [S]; code not read).
- `stellar-agent-registry/stellar-multisig-ui` [P: API]: MIT, one push on 2026-05-18, 0 stars. "Coordinator" UI; its README claims to be the first; Stratum predates it (created 2025-08-31).
- On-chain contract treasuries (a different approach: funds held by a contract that enforces M-of-N): `oluwarantimini/quorum-vault` (licence NOASSERTION), `vaultfox-labs/soroban-multisig-vault`, `real-boys/soroban-multisig-safe`, `auroravest/soroban-multisig`, `Aegis-Stellar/Aegis` (no licence; M-of-N safe with recurring per-owner allowances, testnet), `WarrantX/warrantx-app` (MIT; "Stellar treasury operations app with policy-controlled spending, approvals, indexing, and SDK tooling"; README: contracts + Next.js dashboard + Express API + indexer + PostgreSQL; "v0.1.1 is a testnet-only preview. The contracts are unaudited"). Metadata and READMEs only were read (2026-10-31); code not examined. These overlap on the buyer (teams wanting approvals and limits) but not on the mechanism (they hold funds in a contract; we sit above existing accounts and signers).
- `signerreach/signerreach` [P: API + README]: Apache-2.0, created 2026-10-14, pushed 2026-10-31. Offline checker that warns when a classic-account signer/threshold change would leave the account unadministrable. Complementary (account-configuration safety), not workflow. It could be a pre-flight check in a future MKR ticket for classic multisig changes; not in v1.
- OpenZeppelin `stellar-contracts` v0.8.0 smart-account policies `simple_threshold`, `weighted_threshold`, `spending_limit` (`packages/accounts/src/policies`) and `stellar/smart-account-kit` (Apache-2.0, created 2026-07-30, `signAuthEntryWithSigners` for "a multi-party coordinator") [S: `screen_I4_wallets.md`; kit metadata P: API 2026-10-31]. On-chain route, explicitly not used here.

#### 1.5 SDK pieces that cover part of the library layer (absorb risk)
- Installed `@stellar/stellar-sdk` 17.4.0 [P: `lib/esm/base/auth.d.ts`, `contract/assembled_transaction.d.ts`, read 2026-10-31] already provides: `authorizeEntry` (Keypair or callback incl. `signatureScVal` for custom accounts), `authorizeInvocation`, `buildAuthorizationEntryPreimage`, `buildWithDelegatesEntry` (CAP-71-01), `inspectAuthEntry`, `checkAuthEntryReadiness`, `AssembledTransaction.needsNonInvokerSigningBy` and sequential `signAuthEntries`, `Keypair.signMessage/verifyMessage` (SEP-53), `simulateTransaction(..., authMode)`.
- Discovery note: js-stellar-sdk Developer Experience Epic #1461 with children #1464 (transaction inspection, open), #1465 (fluent signing, open), #1466 (remote and multi-party signing helpers `prepareForRemoteSigning`/`applyRemoteSignatures`, open) and #1606 (`checkTransactionSignatures`) [S: `screen_I4_wallets.md`, issue states as of 2026-10-31 in the note; not re-fetched by me]. If #1466 ships, the plan/merge/bundle pieces in SPEC 7 partly become SDK calls. The unique parts that no SDK epic item mentions are roles, thresholds-by-policy, approvals with separation of duties, and the audit chain.
- SEP-43 (Draft v1.2.1), SEP-53 (referenced from the SDK docs; text not re-read), SEP-57 (Draft v0.4.0, updated 2026-09-08) [P: stellar-protocol, read 2026-10-31].

#### 1.6 Custody vendors
Fireblocks, BitGo, Taurus, Dfns, Blockdaemon: DTCC-listed wallet providers [S]. Fireblocks' help article (updated 2026-06-23) says Soroban tokens are not supported and covers classic assets only; BitGo docs list classic tokens only; Taurus markets SAC/SEP-41/SEP-57 support for issuance [S: `notes/dtc_participant_package_and_requirements.md`]. Blockdaemon's "Approver App" (participant must authorise every transaction) is documented for Canton [S, same note]. None of this was re-fetched; vendor Stellar/Soroban co-signing APIs are unverified (MKR-023 BLOCKED).

### 2. Verdict

PARTIAL gap, same as the discovery note's, now with sharper edges [I]:
- A browser multisig UI exists and is active (Stratum). It has no server-side workflow, policy or audit. It cannot collect another address's auth entry.
- Contract-based treasuries with approvals exist at hackathon/preview maturity (WarrantX, Aegis, quorum-vault and others). They are not a layer above existing accounts and signers.
- Policy enforced inside signers exists in a new, unaudited form (Tessera).
- The SDK is absorbing the low-level helpers.
- What I did not find in this search: a headless, vendor-neutral layer combining a canonical hashed policy, roles with enforced separation of duties, pinned requirements, multi-party auth-entry collection and a hash-chained audit log, plus SEP-57 control-action templates. Absence of evidence only. The sections below say how far I looked.

SDF adoption pattern [S: `notes/sdf_adopt_vs_build.md`]: SDF adopts audited, open-source, live-on-mainnet, neutral work from repeat partners; for institutional wallets it leaves the product to custody vendors. A library/spec layer is high absorb risk; the defensible parts are the policy format, the audit format, and conformance vectors that vendors can adopt.

### 3. Searches run (GitHub, repositories created on or after 2026-01-01, 2026-10-31)

"stellar maker checker" 0 results; "soroban multisig approval workflow" 1 (payableX/payablex-frontend, accounts-payable dashboard, not read); "stellar multisig policy audit log" 0; "soroban authorization entries multi-party" 0; "stellar treasury approval policy signer" 0; "stellar multisig" 53 (first 12 listed above or judged unrelated: mergepay-api, SoroWill, Vero-protocol, vesting platform, Stellar-Guard (CAP-0077 multisig freeze governance contract, not read), stellar-safe-wallet, StellarPOS); "soroban multisig" 53; "stellar multi-signature coordinator" 2; "stellar approval policy" 4 (WarrantX, Neurochain-DSL, Aegis, carmelita); "stellar custody policy engine" 1 (Tessera); "SEP-57 freeze forced transfer" 0. Counts are GitHub's `total_count` at query time; only the first page was inspected.

### 4. Not searched (G-NOVELTY honesty)

npm and crates.io registries; non-GitHub hosts; SDF org repos and issues beyond what the discovery note recorded (#1461 family not re-fetched); OpenZeppelin repos beyond metadata (OZ Monitor, role-manager, Relayer plugins); Lobstr Vault; Freighter/xBull/Albedo multisig features; Fireblocks/BitGo/Taurus/Dfns Stellar API docs; Canton Wallet Gateway and Console Wallet clear-signing implementations (the gap map cites them as analogues [S]); SEP discussions on a maker-checker extension to SEP-43; private or stealth projects; code of every repo named above. Any "none found" is bounded by this list.

### 5. Re-check before relying

Re-run the six GitHub queries and the js-stellar-sdk #1461/#1466/#1606 states before starting MKR-010 and again before any claim in a README or pitch. Date every re-run here.

## Sources

Trust tags: [P] primary read by an agent with URL/path and date, [S] secondary, [V] vendor, [I] inference, [E] estimate, [U] unverified.

### Discovery notes (`../../../zero-to-one-discovery/notes/`, relative to this project: `/home/ezedikeevan/Desktop/blockchain/stellar/zero-to-one-discovery/notes/`)

| Note | Used for |
|---|---|
| `screen_I4_wallets.md` (primary) | P045 verdict PARTIAL; Stratum facts; SDK epic #1461/#1466/#1606; OZ accounts policies; Tessera; other multisig repos |
| `canton_vs_stellar_gap_map.md` | row 4 "Institutional clear-signing + maker-checker for Soroban auth entries and SEP-57 control actions"; Canton analogues (Console Wallet clear signing, Wallet Gateway) |
| `canton_playbook.md` | maker/checker and clear-signing in the Canton world (read via grep, not in full) |
| `institutional_tooling_gaps.md` | policy/multisig/approval row; SEP-57 control plane row; SEP-8 production kit row (out of scope here) |
| `dtc_participant_package_and_requirements.md` | wallet vendors; Fireblocks/BitGo/Taurus/Blockdaemon status; DTC conversion-order "Pending Approval (Maker/Checker)" |
| `screen_I5_anchors_rwa.md` | SEP-29/SEP-8 context (read via grep; little relevant here) |
| `sdf_adopt_vs_build.md` | adoption pattern, absorb risk |

### External, read by the scaffolding agent on 2026-10-31

| Source | Tag | What was taken |
|---|---|---|
| https://github.com/tupui/stellar-stratum (commit 51f8db9c534c) | P | licence MIT; features; refusal of foreign auth entries (`src/lib/contract/invoke.ts`); no server/role/policy/audit found; Refractor transport |
| https://github.com/stellar-registry/perch (commit 2258433aa340) | P | Apache-2.0; `CANONICAL.md` rules; `crates/perch-ir/src/lib.rs` fail-closed and stateless-limit notes (ideas only) |
| https://github.com/Use-Tessera/tessera (commit 3eab31c327) | P | README: signer-side policy, FROST, Apache-2.0, unaudited |
| https://github.com/stellar/stellar-protocol `ecosystem/sep-0057.md` (v0.4.0 Draft, updated 2026-09-08) | P | control-action function names and arguments; changelog (can_transfer removed) |
| `ecosystem/sep-0043.md` (v1.2.1 Draft) | P | wallet interface methods and shapes |
| `ecosystem/sep-0029.md` (Active 0.5.0), `sep-0008.md` (Active 1.7.4) | P | statuses only (header lines) |
| `@stellar/stellar-sdk` 17.4.0 type declarations (installed here) | P | auth credential arms, authorizeEntry, preimage, authMode, SEP-53 sign/verify |
| GitHub API metadata for Refractor, smart-account-kit, quorum-vault, stellar-multisig-ui, Wallets Kit, WarrantX, SignerReach, Aegis, OZ stellar-contracts (MIT) | P | licence, dates, descriptions |
| RFC 8785 | P (not re-fetched; known standard) | canonical JSON |

### Not read / to be read by tickets

SEP-53 text (MKR-019); OZ `rwa` crate source (MKR-018); Stratum `src/lib/urlState.ts` import format (MKR-022); js-stellar-sdk #1461/#1466/#1606 live state (PRIOR-ART section 5); Soroban host `auth.rs`/`account_contract.rs` for the classic multi-signature rule (MKR-016); cyberphone JCS test data and licence (MKR-001).

## Deploy and publish checklist (later phase; nothing here has been done)

Status 2026-11-08: nothing is hosted, published or deployed except throwaway testnet contracts created by the demo scripts. Every item below waits for the user. **Nothing in this project may write to mainnet (G-VALUE).**

### 1. Static web console (`web/`)

| Item | Value |
|---|---|
| Build | `pnpm install && pnpm --dir web install && pnpm --dir web build` (needs the root install: the console imports `../src`) |
| Output | `web/dist/` (static, relative base `./`, fonts bundled, no runtime fetches except the Live tab and explorer links) |
| Host | any static host (GitHub Pages, Cloudflare Pages, Netlify, S3+CDN). No server-side code, no env vars |
| Size | about 0.63 MB JS (161 kB gzip) plus fonts, 2026-11-08 build |
| Live tab when hosted | calls `http://127.0.0.1:8787` from the viewer's browser. From an `https` origin, browsers may block this (mixed content / private network access). The recorded tabs are the hosted demo; the Live tab is for local demos. Do not expose `demo:serve` publicly |
| Checks before publishing | `pnpm demo:data` rebuilt from the current fixtures; light and dark at 1440 and 390 px; no console errors |

### 2. npm package `@sik/maker-checker`

- Today `private: true`, version 0.1.0. To publish: remove `private`, choose the public scope, add `exports` for `src/index.ts` built output (a `tsc` emit or a bundler step is needed: the source runs by Node type stripping and ships `.ts` imports), add `files` (src, schemas, openapi, README, LICENSE), and decide whether `scripts/` and `contracts/` stay out (they should).
- Keep the package DEMO-ONLY in its description until an audit (G-CRYPTO labelling rule).
- Publish `schemas/*.schema.json` and `openapi/openapi.yaml` with the package; other projects depend on the PolicyDoc schema and hash rule (SPEC 3.2).
- CLI binary: add `"bin": { "mkr": ... }` pointing at the built `cli.js`.

### 3. Contract (`contracts/rwa-demo`)

- DEMO-ONLY wrapper around OpenZeppelin `stellar-tokens` 0.7.1. **Do not publish to crates.io** and **never deploy to mainnet**: identity verifier and compliance are wired to the operator address, so it is not a usable RWA token.
- Testnet contract ids are ephemeral (a new one per `pnpm e2e:testnet` or `pnpm demo:serve`, operator key discarded at exit). Recorded instance: `CBOKJQLZUMEMWGRSTI6EPAXKNYBAG2GMA7Y25GYMN64JAMVN35IMGVCI` (deploy ledger 5,622,029, 2026-11-08); its operator key no longer exists, so it can only be read.
- Rebuild: `pnpm contract:build` (Stellar CLI 25.2.0, `stellar contract build`; plain `cargo build --target wasm32v1-none` fails because OZ enables `experimental_spec_shaking_v2`). Commit the wasm and update `fixtures/` by re-running `pnpm e2e:testnet` so the recorded sha256 matches.

### 4. The API as a service

Not for hosting yet. Before any operator runs `mkr serve` for real:

| Requirement | Why |
|---|---|
| Bind 127.0.0.1 behind a TLS terminator; host-issued bearer tokens mapped to principals (`mkr serve --tokens <map.json>`, or the `authenticate` option) | SPEC 10.1; without `--tokens` the server has no caller identity and prints a warning; the demo `demo:<principal>` tokens are for local demos only. The server also refuses a non-loopback Host header and a foreign browser Origin (DNS-rebinding guard); pass `allowedHosts` when fronted by a proxy |
| `--rpc <url>` given | without it plan, assemble and submit are unavailable |
| Durable audit store on a disk with backups; anchor `GET /v1/audit/head` externally (WORM store or a ledger memo) | SPEC 8.5; truncation is only detectable against an anchor |
| A trusted clock | cooldowns, windows and expiry depend on it (R-S7) |
| Real signer adapters (SEP-43, KMS) replacing the wallet simulator | the simulator holds keys in process memory; acceptable for testnet only |
| `--allow-mainnet-submit` left off | G-VALUE; agents never set it. A second guard makes `createRpcSubmitter` throw for the public network unless the flag opts in. Consider compiling the flag out until G-VALUE opens |
| `pnpm audit --prod` (root and web) run with a working registry | not completed in the audit sandbox (registry timeouts); direct deps are exact pins |
| Rebuild `fixtures/wasm/rwa-demo.wasm` from source and compare sha256 | the committed wasm matches the run record but was not rebuilt by the auditor; `rwa-demo` operator instance storage is never TTL-extended (low, demo only) |
| Runbook (MKR-034), threat model (MKR-028), review package (MKR-033) | counsel and security review before anyone holds keys |

Env vars used by the demo scripts only: `MKR_PORT` (default 8787), `MKR_COOLDOWN` (seconds, default 30), `MKR_RPC` (default `https://soroban-testnet.stellar.org`). No secrets are read from the environment.

### 5. What must never go to mainnet

- Any transaction from `scripts/e2e-testnet.ts`, `scripts/demo-server.ts` or `scripts/lib/world.ts` (they call `assertTestnet` and use testnet friendbot).
- `contracts/rwa-demo` in any form.
- The wallet simulator (`scripts/lib/wallet-sim.ts`) or `StubSigner` holding any key that controls value.
- A policy with `network.name = "mainnet"` submitted by this code before G-VALUE opens: an audit scope document, a value cap and the user's written approval.
