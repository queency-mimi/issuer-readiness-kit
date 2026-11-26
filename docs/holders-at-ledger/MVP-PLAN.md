# holders-at-ledger: MVP plan

<!-- SPDX-License-Identifier: Apache-2.0 -->

Date: 2026-11-08. Goal: an investor-ready, working MVP of the flagship data tool. Hosting, crates/npm publishing and deployment come later (see `DEPLOY.md`); this plan makes them mechanical.

## 1. Current state (2026-11-08, before this plan)

* Rust workspace, 7 crates, 58 tests green on 2026-11-04 (`scripts/check.sh`). Release CLI builds (`target/release/holders-at-ledger`, rebuilt 2026-11-08 in 2 min 23 s) [P].
* Working: lake fetch + cache, LedgerCloseMeta decoding with pre-image checks, version index (redb), `getLedgerEntries` at a past ledger (library, CLI, JSON-RPC), tip check vs mainnet RPC (0 mismatches), fork export loading in soroban-sdk 29.0.1, record-date snapshot over the index for classic assets with RC-03 (`exact` for one real asset, `fixtures/golden/robovac-65290900.json`) [P: README, 2026-11-04].
* Local data: `.cache/lake` holds 1,535 real pubnet lake objects (ledgers 65,289,616-65,290,900 contiguous, plus 65,293,142-65,293,391); `.cache/index.redb` (1.08 GB) covers the first range but was built with an earlier decoder order [P: `index-info`, 3 TTL pre-image mismatches recorded].
* Not working / stubs: `resolve-time` resolvers (HAL-004..006), SEP-41 custom tokens (HAL-017/018), `--look-through` output (HAL-015), RC-04..06, BigQuery (HAL-010), baseline from Hubble (HAL-011 blocked: needs a Google login).
* No demo surface, no DEMO/PITCH/DEPLOY docs.
* Pain point for a demo: one snapshot costs one full RC-03 event re-scan of the window (433 s wall on 2026-11-04), so a "pick any ledger" explorer cannot be fed one snapshot at a time.

## 2. MVP definition: what an investor sees in 3-5 minutes

**Snapshot Explorer** (web app, `web/`), static build from committed real data:

1. Landing hero: the project in one sentence, gate badges (MAINNET READ-ONLY, UNAUDITED), and one signature figure with its provenance (the tip check against mainnet RPC: entries compared, 0 mismatches).
2. Pick a real pubnet asset and a ledger from the indexed window. See holders (address, type, balance, trustline flags), per-class coverage, holders sum, reference supply (RC-03), delta, the six RC checks, `holdersHash` and `snapshotHash`.
3. **Re-verify in the browser**: the page re-canonicalises the document (SPEC 4.1) and recomputes both SHA-256 hashes with WebCrypto; it shows match/mismatch. A "tamper" control changes one balance by one stroop to show the hash and RC-02 failing.
4. **Honest refusal**: a well-known asset (e.g. Circle USDC) whose history predates the window shows `unreconciled`, every class excluded with the reason. The tool lists what changed inside the window and refuses to call it complete. That is the core claim: `exact` must be earned.
5. **Trust panel**: tip check (index vs live mainnet RPC), pre-image checks from the rebuilt index, fork export loading in soroban-sdk. Every figure carries a recorded-capture chip (ledger + date).
6. **Optional live read** (button, read-only Horizon, rate-limited): current supply and trustline count of the selected asset now, labelled Live read and explicitly "not the same ledger as the snapshot".
7. **Reproduce**: the exact CLI commands that produced the shown file, plus `verify` (Rust) and `verify-snapshot.py` (Python).

**Docs site** (`site/`, Astro + Starlight, re-themed with the kit tokens): quickstart, CLI reference, snapshot format and hashing, state at a past ledger (library / JSON-RPC / fork), verification, measured numbers, status and limits.

## 3. Surface choice

Both, as recommended: the explorer carries the visual claim (holders, reconciliation, hash re-verification); the docs site carries the developer tool (library, CLI, JSON-RPC). No change from the recommendation.

## 4. Tasks (this session)

| Id | Task | Acceptance |
|---|---|---|
| M1 | Rebuild the 1,285-ledger index from the cached lake with the final decoder (no network) | `index-info`: 0 unexplained pre-image mismatches; report in `fixtures/state/` |
| M2 | HAL-048 batch snapshots: one key enumeration and one RC-03 event scan for many (asset, ledger) pairs; `snapshot-batch --plan` | unit tests; batch output byte-identical to single `snapshot` for the golden |
| M3 | Capture explorer fixtures from the rebuilt index: robovac (asserted new), assets whose issuer was created in the window (proven), USDC and one more established asset (unreconciled), several ledgers each | `fixtures/explorer/*.json` + provenance; every file passes Rust `verify` and the Python verifier |
| M4 | Browser verifier (TypeScript, third independent implementation of SPEC 4) | test vectors: `digest({})`, example, golden, every explorer fixture |
| M5 | `web/` Snapshot Explorer (Vite + React + TS strict + Tailwind v4, kit tokens, HAL accent) with `pnpm demo:data` | `pnpm build` offline; no number without provenance |
| M6 | `site/` docs (Astro 7.4.2 + Starlight 0.42.7, kit theme) | `pnpm build` offline |
| M7 | DEMO.md, PITCH.md, DEPLOY.md, README status table, TASKS statuses | read through; numbers traced to files |

## 5. Explicitly left out (and why)

* **Holder-complete snapshots of established assets** (USDC, AQUA, ...): need a baseline at the window start. Hubble needs a Google login (HAL-011, BLOCKED, agents must not log in); the baseline-free route (HAL-012) is a spike. The explorer shows these as `unreconciled`, never as complete.
* **Time-based requests** (`resolve-time`, HAL-004..006): the explorer picks ledgers; `snapshot --at @unix` already bisects inside the index. The resolvers stay `todo!("HAL-00x")` and the CLI exits 70.
* **SEP-41 custom tokens** (HAL-017/018), **look-through output** (HAL-015), **RC-04..06**: not on the demo path; exit 70 / `skipped` with their tickets.
* **Native XLM** (HAL-035): needs every account; not on the demo path.
* **Live snapshot in the browser**: computing a snapshot needs the index (GB-scale); the browser only verifies. Live mode is limited to read-only Horizon figures, labelled.
* **Larger windows / follow mode** (HAL-045): one 1,285-ledger window (about 2 hours of pubnet) is what the disk budget allows on this shared machine.
* Hosting, crates.io/npm publishing, a GitHub Action: later phase, listed in `DEPLOY.md`.
