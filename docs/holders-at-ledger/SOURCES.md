# holders-at-ledger: SOURCES

Tags: [P] primary read by an agent on the date, [S] secondary, [V] vendor, [I] inference, [E] estimate, [U] unverified. Agents never logged in, signed up, posted or contacted anyone. Dates are 2026-10-31 unless stated.

## Discovery notes (inputs; research output, not truth)

| Note | Used for |
|---|---|
| `../zero-to-one-discovery/notes/screen_H_P019.md` | the pipeline, Stellar Expert endpoints, lake layout, Hubble limits, prior-art table, cheapest deliverable |
| `../zero-to-one-discovery/notes/screen_H_P014_P015_P016.md` | SEP-41 balance reconstruction facts (S-NOTE-P015), wallet-backend, Hubble dbt, drift detector idea, non-conforming tokens |
| `../zero-to-one-discovery/notes/corporate_action_payout_engine.md` | record-date snapshot verdict (PARTIAL), Concord scope, Hubble daily-snapshot caveat |
| `../zero-to-one-discovery/notes/dtc_participant_package_and_requirements.md` | consumer context (participant-side reconciliation), token forms; DTC rows `inferred`/`unknown` for Stellar |
| `../zero-to-one-discovery/notes/screen_I1_devtools.md` | (P029) context for the sister project; not used here |
| `../zero-to-one-discovery/notes/canton_vs_stellar_gap_map.md` | context only |
| `../activity-ledger/docs/VERIFIED-FINDINGS.md` | F-3 lake layout, F-5 classic payments emit CAP-67 transfers, F-6 JS decode 4.3-8.2 s per ledger, F-7 RPC retention ~7 days |

## Primary sources verified by the scaffold agent

### S-LAKE-1: Galexie public lake (anonymous S3 over HTTPS) [P, 2026-10-31]

* `GET https://aws-public-blockchain.s3.amazonaws.com/v1.1/stellar/ledgers/pubnet/.config.json` -> 200, `{"networkPassphrase":"Public Global Stellar Network ; September 2015","version":"1.0","compression":"zstd","ledgersPerBatch":1,"batchesPerPartition":64000}`.
* Delimiter listing of `v1.1/stellar/` -> `ledgers/`, `parquet/`. `ledgers/` -> `pubnet/`, `testnet/`. `parquet/` -> `pubnet/`, `testnet/`.
* Partition and key naming (reversed numbering `0xFFFFFFFF - n`), examples confirmed by listing and HEAD: `FFFFFFFF--0-63999/FFFFFFFD--2.xdr.zst`, `FFFFFFFF--0-63999/FFFF0600--63999.xdr.zst`, `FC642BFF--60544000-60607999/FC63EFAC--60559443.xdr.zst`, `FC1CE1FF--65216000-65279999/FC1C983E--65234881.xdr.zst`. Ledgers 0 and 1: HTTP 404; ledger 2: 200.
* HEAD of ledger 60559443: `Content-Length 129740`, user metadata `x-amz-meta-start-ledger: 60559443`, `end-ledger`, `start-ledger-close-time: 1767225596`, `end-ledger-close-time: 1767225596`, `protocol-version: 24`, `core-version: stellar-core 25.0.0 (e9748b05...)`, `compression-type: zst`, `network-passphrase`. Ledger 2: `start-ledger-close-time 1443631614` (2015-09-30T16:46:54Z); ledger 3: `1443633354`.
* Newest partition at capture: `FC1CE1FF--65216000-65279999`; newest key at capture was ledger 65,235,013 (Last-Modified 15:34:12Z) while Horizon reported 65,235,016 closed 15:34:24Z: lag about 3 ledgers on one sample [U: distribution].
* Parquet layout: `parquet/pubnet/v1/date=YYYY-MM-DD/<ledger>.parquet`, first date prefix `2015-09-30`, sizes 275-313 KB for 2025-12-31 [P].
* Testnet: `ledgers/testnet/` contains date-like prefix `2025-06-18/`; `.config.json` at the testnet root returns NoSuchKey [P]. Layout otherwise [U] (HAL-031).
* Bodies were **not** downloaded; the `LedgerCloseMetaBatch` XDR content is from activity-ledger F-3 [P, its date 2026-10-24/25].
* Capture: `scripts/capture-resolver-vectors.sh` -> `fixtures/time/resolver-vectors.json` (+ provenance).

### S-SE-1: Stellar Expert ledger/time API [P, 2026-10-31]

* `GET https://api.stellar.expert/explorer/public/ledger/sequence-from-timestamp?timestamp=2026-01-01T00:00:00Z` -> `{"sequence":60559443,"timestamp":1767225596,"date":"2025-12-31T23:59:56.000Z"}`.
* Unix input: `1767225596` -> 60559443; `1767225595` -> 60559442 (`timestamp 1767225591`); `1767225597` -> 60559443. Exact-equal returns that ledger.
* `.../ledger/timestamp-from-sequence?sequence=60559443` -> same object; `sequence=1` -> `{"sequence":1,"timestamp":0,"date":"1970-01-01T00:00:00.000Z"}` (ledger 1 is not in the lake; ledger 2 is).
* `.../explorer/testnet/ledger/sequence-from-timestamp?timestamp=2026-01-01T00:00:00Z` -> sequence 246457 (testnet resets).
* `timestamp=2099-01-01T00:00:00Z` -> HTTP 400 `{"error":"Bad request. Invalid parameter: \"timestamp\".","status":400}`. (The P019 screen saw "Cannot resolve ledgers from the timestamp in the future" for a nearer-future value; message text varies, treat any 400 as `E_TIME_FUTURE`.)
* Latency: 10.7 s on the first call, then 0.73-1.2 s on 8 sequential calls. Response headers: `access-control-allow-origin: *`, served by Cloudflare. No rate-limit headers seen. Quota, SLA, terms of use: [U] (HAL-004, HAL-025).

### S-HUBBLE-1: Hubble silver tables [P, stellar-docs commit `700ed32d` of 2026-10-22]

`docs/data/analytics/hubble/data-catalog/data-dictionary/silver/`: `trustlines-snapshot.mdx`, `accounts-snapshot.mdx`, `liquidity-pools-snapshot.mdx`, `contract-data-snapshot.mdx`, `evicted-keys-snapshot.mdx`, and `*-current` tables including `claimable-balances-current.mdx` (**no claimable-balances snapshot**). `index.mdx`: snapshots are SCD2 and "run on a daily basis ... not multiple changes that occur within the same day". Dataset path in the example SQL: `crypto-stellar.snapshots.trustlines_snapshot`. Columns: `trustlines_snapshot.balance` FLOAT, `accounts_snapshot.balance` FLOAT, `liquidity_pools_snapshot.asset_a_amount/asset_b_amount` FLOAT, `contract_data_snapshot.balance` STRING with `balance_holder`. [U] Whether the BigQuery dataset actually contains these tables today (no query run; needs a login).

### S-SEP41: SEP-41 [P, stellar-protocol master `62a67297`, file last changed `4db3e802` 2026-09-15]

v0.5.2 (updated 2026-08-24), Draft. Events `approve`, `transfer`, `burn`, `mint`, `clawback`; single-value vs map data formats; `to_muxed_id`; no `total_supply` function; "a mint action that emits a mint event must increase total supply"; clawback is a burn with no separate event.

### S-SEP57: SEP-57 [P, same master; file last changed `2b45c64e` 2026-09-09]

v0.4.0 (updated 2026-09-08), Draft. Used here only for `total_supply()` (line ~241) and the frozen-token events (`address_frozen`, `tokens_frozen`, `tokens_unfrozen`).

### S-CONCORD-1: Concord docs [P, repo `useconcord/concord` commit `433d7a84` of 2026-10-26, MIT]

`docs/history-and-baselines.md`: classic assets use "baseline mode" from Horizon `GET /accounts?asset=` (current state) then CAP-67 events forward from RPC; "opening baseline ... omits liquidity pools, claimable balances, smart contracts via SAC"; contract tokens use "window mode" starting inside the RPC retention window (~7 days). `docs/corporate-actions.md`: the snapshot is frozen once, with ledger number, time and every holder's units. Issue #822 "Show and download the record-date snapshot holders of an action" open, 0 comments, updated 2026-10-16.

### S-WB-1: SDF wallet-backend token tracking [P, doc `docs/architecture/token-tracking.md` read 2026-10-31]

Balance kinds native/classic trustline/SAC/SEP-41/LP; SAC rows `["Balance", holder]` with instance confirming a SAC; "On an empty database, live ingestion first loads the ledger-entry balances from the history archive's latest checkpoint" (relevant to HAL-012 option b); SEP-41 only kind built from events. Issue #676 (total supply) open.

### S-NOTE-P015 (secondary, from the discovery note, repo evidence not re-read)

Hubble dbt `int_account_balances__contracts.sql`, seed `contract_token_balance_sources.csv`, stellar-etl#467 non-conforming tokens, discussion #1843 (classic events may change retroactively), discussion #1857.

## External repos and licences (as read; re-check before copying, G-LICENCE)

| Repo | Licence | Use |
|---|---|---|
| stellar/stellar-etl | Apache-2.0 | ideas for `get_ledger_range_from_times`; not copied |
| stellar/wallet-backend | Apache-2.0 | token-tracking ideas; not copied |
| useconcord/concord | MIT | comparison target |
| plimsoll-protocol/plimsoll-indexer | Apache-2.0 | pattern: hashed breakdown posted on-chain |

## Dependencies chosen at scaffold (crates.io versions resolved 2026-10-31)

`serde`, `serde_json`, `sha2` 0.10.9, `hex`, `thiserror` 2, `clap` 4; dev: `jsonschema` 0.30.0 (default features off; Draft 2020-12). See `Cargo.lock` after first build.

## Added 2026-11-03 (A1 build session)

### S-RPC-1: mainnet RPC [P, 2026-11-03]

* `POST https://mainnet.sorobanrpc.com` `getLatestLedger` -> `protocolVersion: 29`, `sequence: 65289600`, `closeTime: 1793734039` (read at the start of the session). Used read-only for `getLedgerEntries` (upstream for untouched keys, tip comparison HAL-042), paced to <= 2 req/s.
* `getLedgerEntries` with a TTL key returns error `-32602 "ledger ttl entries cannot be queried directly"` [P, 2026-11-04]; TTLs come back as `liveUntilLedgerSeq` on the data/code entry instead.
* `getLedgerEntries` request/response members mirrored by `serve`: `keys`, `xdrFormat`; `entries[].{key, xdr, lastModifiedLedgerSeq, liveUntilLedgerSeq, extXdr}`, `latestLedger` (as observed in the HAL-042 capture, `fixtures/state/`).

### S-LAKE-2: lake head and bandwidth [P, 2026-11-03]

* Newest partition `FC1BE7FF--65280000-65343999`; newest key at 2026-11-03 ~21:40Z: ledger 65,290,615 (listing).
* One object (ledger 65,290,615) is 156,450 bytes; it took 9.9 s (15.8 KB/s); four parallel GETs took 35.7 s in total (~5.5-16 KB/s each). The link was shared with other build agents, so this is a floor for this machine, not a property of the bucket [P: curl timings].
* `fixtures/lake/slice-001`: ledgers 65,290,000-65,290,019, 3,188,244 bytes (`slice.provenance.json`).

### S-XDR-1: decoder and snapshot format [P, crates read from the local cargo registry 2026-11-03]

* `stellar-xdr` 28.0.0 (Apache-2.0): `LedgerCloseMeta` V0/V1/V2, `TransactionMeta` V0-V4, `LedgerEntryChange::{Created, Updated, Removed, State, Restored}`, `LedgerCloseMetaV1/V2.evicted_keys`, `TransactionResultMetaV1.post_tx_apply_fee_processing`. soroban-env-common 29.0.1 and 29.0.2 pin `stellar-xdr =28.0.0`; crates.io lists stellar-xdr 30.0.0 (2026-10-08) for protocol 30.
* `soroban-ledger-snapshot` 29.0.1 (Apache-2.0) `src/lib.rs`: `LedgerSnapshot { protocol_version, sequence_number, timestamp, network_id (hex), base_reserve, min_persistent_entry_ttl, min_temp_entry_ttl, max_entry_ttl, ledger_entries }`; `ledger_entries` serialises as the "V2" form `[{entry, live_until}]` and also reads the "V1" form `[[key, [entry, live_until]]]`.
* SAC ids: `stellar contract id asset` (CLI 25.2.0) for native, USDC (GA5Z...KZVN) and EURC (GDHU...NPP2) equal `hal_sources::decode::sac_contract_id` (`scripts/check-sac-id.sh`, 2026-11-03).

### S-ORDER-1: apply order found by the pre-image check [P, 2026-11-04, `holders-at-ledger key-changes`]

* Ledger 65,293,159, account GAQ6...ZVF2: the operation pre-image of tx 334 already carries the sequence bump of tx 352 (Soroban); ledgers 65,293,160 and 65,293,162: a Soroban tx's bump pre-image follows a classic tx's operation. Hence SPEC 14.1 step 2 (classic phase, then Soroban bumps, then Soroban operations).
* Ledger 65,290,624: transactions 129 and 145 both extend one TTL from 65,809,010 to 65,809,024 with the same pre-image (parallel clusters), hence the max rule in SPEC 14.2.

### S-DECODE-1: decode and index measurements

See README "Measured" (HAL-043). Numbers there are [P] measurements on this machine with the stated window; anything beyond the window is [E] with the method stated.

## Dependencies added 2026-11-03

`stellar-xdr` =30.0.0 (Apache-2.0), `zstd` =0.13.3 (BSD-3-Clause; libzstd BSD/GPLv2 dual, used under BSD), `ureq` 2 (MIT OR Apache-2.0, rustls), `redb` 2.6 (MIT OR Apache-2.0), `base64` 0.22 (MIT OR Apache-2.0). Dev/test only: `soroban-sdk` =29.0.1 with `testutils` in the separate `fork-test/` workspace (Apache-2.0). No code copied (G-LICENCE); licence list goes to the `docs/THIRD_PARTY.md` cross-project request.

## Not verified

* Stellar Expert quota/terms/SLA; when the endpoints were added.
* Any Hubble query result (login required).
* Native Rust decode cost; size of a history-archive checkpoint.
* Whether SDF or others host a ledger-time index (searched GitHub only, see PRIOR-ART).

## Testnet lake and protocol 30 (2026-12-03) [P]

* `https://aws-public-blockchain.s3.amazonaws.com/v1.1/stellar/ledgers/testnet/2025-12-18/`: same partition and key layout as pubnet, one ledger per object, Test SDF passphrase in `.config.json`; head about 6,047,750. The dated prefix changes at a testnet reset.
* Testnet RPC `getVersionInfo`: protocol 30, stellar-core 30.0.0. `stellar-xdr` 28.0.0 fails on these ledgers (`LedgerCloseMetaBatch: xdr value invalid`); 30.0.0 decodes ledgers 6,046,838-6,047,752 with 120,507 pre-image checks and 0 mismatches.
* OpenZeppelin `stellar-tokens` 0.7.1 `src/fungible/storage.rs`: `FungibleStorageKey::{Meta, TotalSupply}` in instance storage, `Balance(Address)` persistent `i128`.
