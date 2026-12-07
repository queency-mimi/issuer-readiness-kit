# token-invariants: RISKS

Gates are defined in [`docs/GATES.md`](../GATES.md).

## Gates touched

| Gate | How it applies |
|---|---|
| G-NOVELTY | No novelty claim. PRIOR-ART records a dated search (2026-10-31); at least six invariant/fuzz/mutation repos exist. The contribution stated is "standards-derived invariant packs + portable export", not a harness. |
| G-LICENCE | OZ is MIT: dev-dependency use allowed, attribution rows needed in `NOTICE`/`docs/THIRD_PARTY.md` when OZ crates are added (INV-030). The stellar-protocol repo has no root licence file [U]: SEP text is quoted briefly, never redistributed. Breakwater, Soroban-Fuzzer, soro-mutants are Apache-2.0 but are not copied. |
| G-DTCC | Invariants derive from SEP text and OZ code, not DTCC requirements. The export deliberately does not use `@published`/`@inferred`/`@unknown`. Any DTCC-derived scenario added later must carry the profile row status. |
| G-ZK | Nothing here concerns privacy; no claim of hidden amounts. |
| G-VALUE / G-SECRETS | Census (2026-11-03): mainnet reads only (Stellar Expert GET, raw GitHub GET, data-lake GET, RPC `getHealth`/`getLedgerEntries`/`getEvents`/`simulateTransaction`); simulation envelopes are unsigned with the all-zero key; the RPC wrapper has no method to send. No mainnet writes, no keys; `run` on testnet only with runtime-generated throwaway keys (INV-022, BLOCKED pending user go-ahead). |
| G-OUTREACH | Upstream reports (OZ, SDF, dtc-kit, Hubble seed rows from the census) are drafted under `drafts/`, never sent. |
| G-CRYPTO / G-LEGAL | Not touched. The minimal subject is DEMO-ONLY and not audited. |

## Risks

| ID | Risk | Likelihood / impact [E] | Mitigation |
|---|---|---|---|
| INV-R01 | **Crowded space.** Several 2026 invariant/fuzz/mutation repos exist (PRIOR-ART); another could ship token packs. | Medium / medium | Stay on the unfilled slice (standard packs, portable export), avoid rebuilding a harness, plug into Breakwater/Soroban-Fuzzer if INV-029 works. |
| INV-R02 | **SDK pin drift.** CLI 25.2.0 scaffolds `soroban-sdk` 25; OZ 0.8.0 needs 28; newer SDKs (29.0.1, 30.0.0-rc.1) exist; protocol 30 votes soon [P]. Contracts compiled with an older SDK may miss newer host features. | High / medium | INV-003 decides subject versions; one-line pin move; INV-031 watches standards/OZ; record in README which OZ line each subject uses. |
| INV-R03 | **Standards are Drafts.** SEP-41 v0.5.2 and SEP-57 v0.4.0 are Draft and changed in the last two months (SEP-41 2026-09-15, SEP-57 2026-09-09) [P]. An invariant could become wrong. | High / medium | Every export embeds the exact commits (`specRefs`); INV-031 drift watcher; `basis` separates SEP text from OZ observations. |
| INV-R04 | **OZ divergences from the SEP text** (event data format in code vs docs; forced_transfer unfreezing; batch functions; mint not allowlist-gated). Invariants encoding OZ behaviour as `must` could mislabel a valid alternative implementation. | Medium / medium | `basis: oz-observed`, never presented as SEP requirement; packs for OZ are separate (`oz-allowlist`, `oz-blocklist`); a token failing an `oz-observed` rule is reported as "differs from OZ", not "non-conformant". |
| INV-R05 | **Model bugs.** A wrong model makes a conforming token fail, or hides a defect. | Medium / medium | Mutant matrix (INV-006), SAC run (INV-013: the SDF-implemented SEP-41 reference), second subject (INV-018); counterexamples reviewed by hand. |
| INV-R06 | **Test cost.** `soroban-env-host` compile time and per-case contract deployment slow CI. | High / low | Small default cases (INV-028 sizing), cached target dir, `spec`+`cli` crates free of Soroban. |
| INV-R07 | **RWA fixture weight.** SEP-57 tokens need identity verifier, compliance, claim contracts; fixture effort may dwarf invariant work. | Medium / medium | INV-019 measures it; allowed to stub compliance and identity minimally and say so in the pack (`tags`). |
| INV-R08 | **ScenarioPack never materialises.** dtc-kit/conformance may choose a different shape or not exist. | Medium / low | Export is self-contained and executable in-repo; mapping is an adapter (INV-015). |
| INV-R09 | **False confidence.** A passing pack could be read as an audit. | Medium / high | README and every export state: property testing of listed invariants only, not an audit, not a certification; no claim about compliance with any regulation. |
| INV-R10 | **Demand.** The programme notes record the pack as "reusable in the readiness kit; low SDF absorb" but no named user [P: screen_I1_devtools.md]. | Medium / medium | Keep scope to M1-M2 until a consumer (dtc-kit conformance, an issuer, OZ) asks. |

| INV-R11 | **Census misread as a verdict on a token.** A `drift` row names a live token; a reader may treat it as an accusation, or a `consistent` row as an endorsement. (2026-11-03) | Medium / high | Every census prints its limits; verdicts are per sample ("no mismatch in the sample"); mismatches carry ledger + tx hash so anyone can recheck; no outreach to token teams (G-OUTREACH), drafts only. |
| INV-R12 | **Sampling bias.** Ledgers are chosen from the token's own events plus a 30-ledger trailing window, so balance changes in ledgers where the token emits nothing are mostly missed (exactly the CPAL failure mode). (2026-11-03) | High / medium | Report `silentStorageChanges`; TIN-006 adds ledgers chosen from contract-data changes (needs a state-change index, e.g. #9 or Hubble); document in `limits`. |
| INV-R13 | **Layout inference wrong.** A token with two one-address numeric keys (e.g. `Balance` and `Locked`) or balances in instance storage can be mis-classified. (2026-11-03) | Medium / medium | `Balance` preferred, all candidates listed, `layout-unknown` when nothing fits; tip check compares the chosen layout with `balance()`. |
| INV-R14 | **Third-party data sources.** Population depends on Stellar Expert's API (free, rate limited, not under our control) and the public RPC (`mainnet.sorobanrpc.com`) and AWS data lake; any can change or throttle. (2026-11-03) | Medium / medium | Responses paced and cached; fixtures committed with provenance so `analyze` runs offline; `--rpc` flag; second population source is TIN-007. |
| INV-R15 | **Absorption.** SDF could extend Go `VerifyEvents` to contract data, or automate the Hubble seed, making the census redundant. (2026-11-03) | Medium / low | That is a good outcome; the census output is shaped as seed rows so it can be absorbed. |
| INV-R16 | **Tested OZ line lags.** The OZ subjects use `stellar-tokens` 0.7.1 because it shares `soroban-sdk` 25 with the CLI 25.2.0 template; OZ 0.8.0 (current) needs sdk 28. The two RWA deviations found on 0.7.1 are handled in 0.8.0 per source reading, so presenting them as current OZ defects would be wrong. (2026-11-08) | High / medium | Every surface says "OZ 0.7.1" and "0.8.0 handles both (source read, not run)"; INV-032 moves the workspace to sdk 28 and reruns. |
| INV-R17 | **Wrapper code is ours.** The OZ subjects are thin wrappers written here (admin as operator, stub identity/compliance). A harness result depends on the wrapper as much as on OZ; a wrapper mistake once left four planted bugs unplanted (2026-11-08, caught because the matrix failed). (2026-11-08) | Medium / medium | Wrappers delegate to OZ storage helpers line for line; the mutant matrix fails loudly when a bug is not planted; wrappers are DEMO-ONLY and never deployed. |
| INV-R18 | **Dependency advisories (cargo audit, 2026-11-08).** RUSTSEC-2026-0344 (ruzstd 0.8.3, decompression bomb, high) was a direct dependency of the census crate: fixed by moving to ruzstd 0.9.1 (census output unchanged, decoder unit test added). RUSTSEC-2026-0387 (crypto-bigint 0.5.5) is transitive through `soroban-env-host` testutils, which only the test builds use; not fixable here without moving the soroban-sdk pin (INV-R02); accepted for the DEMO-ONLY test code, nothing on the web demo path. `derivative` and `paste` are unmaintained warnings, also transitive. `cargo deny` is not set up (INV-030). (2026-11-08) **2026-12-07:** `serde_json` (RUSTSEC-2026-0649, -0650) and `url` (RUSTSEC-2026-0592) updated to patched releases. Still reported in all three Rust workspaces: RUSTSEC-2026-0387 (`crypto-bigint` 0.5.5) and RUSTSEC-2026-0620 (`curve25519-dalek` 4.1.3 and 5.0.0), both reached through the pinned Soroban libraries and, for `curve25519-dalek` 4.1.3, `ed25519-dalek` 2. | Low / low | Re-run `cargo audit` when the SDK pin moves (INV-032); INV-030 adds `cargo deny` to `scripts/check.sh`. |

## Open questions for the user

1. Keep the SDK pin at 25 (CLI template; OZ 0.7.1 works, INV-003) or move to OZ 0.8.0's line (28) to test current OZ and the batch functions (INV-032)?
2. Who is the first consumer of the export: dtc-kit conformance, OZ (upstream a conformance suite), or an issuer?
3. Is upstream reporting of OZ doc/impl mismatches desired (draft only)?
4. Is a testnet run (INV-022) wanted, and from which funding source?

## What would make us stop

* An existing maintained project ships standard-derived SEP-41/SEP-57/OZ packs with portable export (re-run PRIOR-ART before M3).
* SEP-57 is withdrawn or restructured so that OZ's RWA token no longer follows it.
* Stellar/OZ ship their own conformance suite; then contribute invariants there instead.
