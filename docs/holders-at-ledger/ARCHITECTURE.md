# holders-at-ledger: ARCHITECTURE

Read `SPEC.md` first; this file explains module boundaries and decisions. Normative behaviour lives in SPEC.

## Workspace layout

Own Cargo workspace (ADR-0002), `Cargo.lock` committed by the user after first build, toolchain `rust-toolchain.toml` = 1.97.1.

```
crates/
  core/       sik-holders-at-ledger-core       (lib hal_core)
  time/       sik-holders-at-ledger-time       (lib hal_time)
  sources/    sik-holders-at-ledger-sources    (lib hal_sources)
  assets/     sik-holders-at-ledger-assets     (lib hal_assets)
  reconcile/  sik-holders-at-ledger-reconcile  (lib hal_reconcile)
  state/      sik-holders-at-ledger-state      (lib hal_state)   state at any past ledger (SPEC 14)
  cli/        sik-holders-at-ledger-cli        (bin holders-at-ledger)
fork-test/    separate workspace: soroban-sdk 29.0.1 testutils loads fork exports
schemas/      holders-snapshot.schema.json     (JSON Schema 2020-12, authoritative for shape)
examples/     synthetic sealed + unsealed snapshot
fixtures/     captured data + *.provenance.json (see TESTING.md)
scripts/      capture + independent verifier
```

## Dependency graph (crate level)

```
            core  <------------------------------+
           /  |  \                               |
        time sources                             |
              |  \                               |
            assets  \                            |
              |      \                           |
          reconcile   \                          |
               \       \                         |
                +------ cli ----------------------+
```

* `core` has no I/O and no network. It owns: error codes, `Amount`, strkey validation, `AssetId`, canonical JSON + hashing, `HoldersSnapshot` types, RFC 3339 helpers and the pure lake layout functions. Everything that must be byte-identical across machines lives here.
* `time` depends on `core`; implements the `LedgerResolver` trait and the pure `bisect_at_or_before`. HTTP clients are added by HAL-004/005 behind small traits so tests inject recorded responses.
* `sources` depends on `core`; defines `BaselineSource` (CSV, optional BigQuery) and `LedgerLake` (HTTP lake reader) plus the decoded `EntryChange`/`Entry` types. It owns the XDR dependency when HAL-009 adds it.
* `assets` depends on `core` and `sources`; one `HolderResolver` per holder class plus the pure `look_through` function and `required_classes` (the holder-completeness rule).
* `reconcile` depends on `core` and `assets`; sorts and validates holders, builds `coverage`, decides `reconciliation.status`, seals the snapshot.
* `cli` wires them; it is thin by rule (no business logic, only argument parsing and exit codes).

## State at a past ledger (added 2026-11-04, SPEC 14)

```
 lake (HTTP or file://, cache) ──► sources::http ──► sources::decode (zstd + stellar-xdr 30, apply order)
                                                         │ RawChange{kind, key, entry, phase}
                                                         ▼
                         state::ingest (N workers fetch+decode, 1 ordered writer)
                                                         ▼
          state::index (redb: (LedgerKey, ledger) -> state; baseline at first-1; pre-image check; hash chain)
             │                         │                          │                         │
     state::query (rules 14.3)   state::server (JSON-RPC)   state::fork (snapshot JSON)   state::holders
             │  ▲ upstream RPC only for keys unchanged in the window                       (record-date snapshot
             └──┘ (state::rpc_client)                                                      via hal_assets resolvers)
```

Decisions: **D11** a change log, not a state copy: the index stores only keys that changed in the window plus their pre-window state from STATE pre-images, so its size grows with activity, not with total state; keys never touched are answered from an upstream only when provably unchanged. **D12** order is verified, not trusted: each pre-image is compared with the reconstructed running state (this found the protocol-23 sequence-bump order). **D13** redb (pure Rust, MIT/Apache-2.0) for a single-file, transactional store; no server. **D14** `stellar-xdr` =30.0.0 to read protocol-30 ledgers; the fork JSON is still read by soroban-sdk 29 (stellar-xdr 28), which `fork-test/` checks.

## Data flow

```
 TimeSpec ──► LedgerResolver ──► LedgerRef N
                                    │
 BaselineSource.rows(asset) ───────►│                  ┌─► HolderResolver[trustline]
   (asOfLedger B)                   ▼                  ├─► HolderResolver[claimable]
 LedgerLake.changes(B+1..N) ──► ordered EntryChange ───┼─► HolderResolver[lp reserve]
                                                       ├─► HolderResolver[sac]
                                                       └─► HolderResolver[sep41]
                                         Vec<Holder> ◄──────────┘
                                              │
                reconcile: sort, coverage, reference supply, checks RC-01..06
                                              │
                          assemble ──► HoldersSnapshot ──► seal (hashes) ──► JSON
```

Single pass over the lake: every `EntryChange` is offered to every resolver (cheap key filters), so a ledger is downloaded and decoded once even for an asset with four holder classes.

## Decisions

**D1. Rust for everything.** ADR-0004: replay is XDR-heavy; the activity ledger measured 4.3-8.2 s per ledger in JS (F-6). The CLI is Rust so the same binary is the library's reference consumer.

**D2. Amounts are `u128` in memory, decimal strings on the wire.** i128 does not fit a JSON number or a float. `Amount` rejects non-canonical text. Negative balances cannot be represented, which turns a whole class of bugs into a decode-time error (`E_NEGATIVE_BALANCE` at decode).

**D3. The exact-custody view is primary; look-through is derived.** Reserves sit with the pool, claimable balances sit in the entry. Merging them into account balances would make the hash depend on a policy choice and break reconciliation. The policy lives in an optional `lookThrough` object (SPEC 3.7).

**D4. `exact` is hard to get.** The status rule is encoded both in code (`hal_reconcile::reconcile`) and in the JSON Schema (`allOf` conditionals), and tested on both sides, so a consumer that only validates the schema still cannot be handed `exact` with a missing class.

**D5. Hash members exclude `provenance`.** The hash is a claim about the ledger, not about who computed it. Two independent runs with different resolvers, baselines (Hubble vs a pure-lake rebuild) and machines must agree on `snapshotHash`; disagreement is the signal.

**D6. Canonical JSON written here, not imported.** The RFC 8785 subset needed is ~60 lines; a dependency would couple the hash definition to someone else's release. An independent Python implementation (`scripts/verify-snapshot.py`) guards against shared-bug blindness.

**D7. Baselines are inputs, not queries.** BigQuery needs a login (not permitted for agents, optional for users). The tool reads a documented CSV; producing it is a recipe, with an optional feature-gated BigQuery reader later. No-baseline mode (SPEC 7.4) gives a login-free end-to-end path for recently issued assets.

**D8. Time resolution is a trait with two independent implementations.** Stellar Expert is convenient but third-party and unspecified; the lake HEAD-bisection is slower but uses the same data the replay uses (consistency by construction). When both run they must agree.

**D9. Stub functions use `todo!("HAL-NNN")`; the CLI maps unimplemented subcommands to exit 70** after validating arguments, so users get a ticket id, not a panic.

**D10. Errors are a closed enum of stable codes** (SPEC 9) with a numeric exit-code mapping; messages are free text.

## Cross-project contract

`schemas/holders-snapshot.schema.json` is the artefact other projects consume (`docs/ARCHITECTURE.md` "Cross-project contracts"). Consumers pin the major version and vendor a copy by value, not by path (ADR-0002). A change to a hashed member's meaning is a major version and needs an ADR. See TASKS HAL-028.

## Extension points

* New holder class (e.g. Soroban `claimable`-like contracts): add a `ResolverClass`, a resolver, a `holderType` enum value, a `coverage` member (schema minor bump), and a row in SPEC 3.5.
* New baseline source: implement `BaselineSource`.
* New reference supply method: add to the `referenceMethod` enum (minor bump) and a check id.

## Demo surfaces (added 2026-11-08)

**D11. Batch over the index (HAL-048).** `snapshot_batch` splits a snapshot into a per-request plan (window check, completeness, baseline), shared candidate keys (one trustline scan grouped by asset, claimable balances and pools once) and one supply-event scan (`EventDeltas`: per contract, per ledger nets, scanned with scoped threads), then finishes each request. `snapshot` is a batch of one, so both paths share every line that decides a hashed member.

**D12. Surfaces read only committed captures.** `web/` (Snapshot Explorer) and `site/` (docs) are static builds. `web/scripts/build-data.mjs` turns `fixtures/explorer/`, `fixtures/state/`, `fixtures/fork/` and `fixtures/golden/` into `src/data/catalog.json` (with sha256 of every source file) and copies the snapshot files byte for byte, so the browser re-verifies the files the CLI wrote. `web/src/lib/verify.ts` is a third implementation of SPEC 4 (WebCrypto SHA-256), sharing no code with the Rust or Python verifiers. The only network call from the browser is an optional, labelled Horizon read.
