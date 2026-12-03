# holders-at-ledger: SPEC (normative)

Status: scaffold, schema version 1.0.0 (2026-10-31). Words MUST / SHOULD follow RFC 2119. Fact tags: [P] primary source read by the scaffold agent on the stated date, [S] secondary, [V] vendor, [I] inference, [E] estimate, [U] unverified (a spike ticket is named). Primary-source evidence is in `SOURCES.md`.

## 0. What this is, and is not

`holders-at-ledger` (HAL) produces a **HoldersSnapshot**: the complete list of holders of one Stellar asset, with exact balances, as of the ledger state after ledger N (or the ledger current at time T), reconciled against total supply, with a deterministic hash so a third party can re-run it and get byte-identical output.

It is a library plus CLI. It is **not** a service, not a payout engine, holds no keys, writes nothing to any chain. Consumers: `dtc-kit/reconciliation` (participant-side reconciliation) and Concord (external) per `docs/ARCHITECTURE.md` "Cross-project contracts".

Out of scope for v1 (section 12): look-through of contracts that hold for others (vaults, AMM pairs, lending pools), entitlement/payout math, tax/withholding, identity of holders, SEP-8 approvals, testnet lake layout, history before ledger 2.

## 1. Inputs

| Input | Form | Notes |
|---|---|---|
| asset | `native` \| `CODE:G...` \| `C...` | Parsed by `AssetId::parse`; canonical string is round-trip stable. A `C...` may be a SAC or a custom token (classified, HAL-018). |
| point in time | `ledger:N` \| `@<unix>` \| `YYYY-MM-DDTHH:MM:SSZ` | Date-only input is **rejected** (`E_INVALID_ARGUMENT`): it hides a close-of-business choice. |
| baseline | Hubble-derived CSV + sidecar (7.1), or `none` with `--from-ledger` | `none` is valid only when the asset has no state before `--from-ledger` (7.4). |
| lake | public Galexie lake (5.1) or a local mirror | Read-only, anonymous. |

**Point-in-time semantics.** For a ledger N, the snapshot is the ledger state after N closed (equivalently, as of the `ledgerHeader` closing N). For an instant T, N is the **greatest ledger whose close time is <= T** (section 6). A ledger closing exactly at T is included. [P: matches Stellar Expert behaviour measured 2026-10-31, SOURCES S-SE-1]

## 2. Pipeline (informative; modules in ARCHITECTURE.md)

1. Resolve time -> ledger N (`hal-time`).
2. Choose baseline day D-1 (the last full day before N) -> baseline state as of ledger B (`hal-sources`).
3. Replay ledgers B+1..N from the lake, decoding ledger-entry changes (`hal-sources`).
4. Per holder class, fold baseline + changes into holders (`hal-assets`).
5. Reconcile to supply, assemble, canonicalise, hash (`hal-reconcile`, `hal-core`).

## 3. `HoldersSnapshot` document

The JSON Schema (draft 2020-12) is `schemas/holders-snapshot.schema.json`, `$id` `urn:sik:holders-at-ledger:schema:holders-snapshot:1.0.0`. It is authoritative for shape; this section is authoritative for meaning. Members are camelCase. `additionalProperties: false` everywhere except `provenance`.

### 3.1 Versioning

`schemaVersion` is semver. Patch: wording only. Minor: new optional members (a minor bump changes the schema `$id`; consumers pin the major and MUST reject documents with members their pinned schema does not define, because `additionalProperties` is false). Major: breaking. `schemaVersion` is part of the hash preimage, so a document can never be re-labelled.

### 3.2 `network`

`{ "name": "public"|"testnet", "passphrase": "<exact passphrase>" }`. v1 implements `public` only; `testnet` is reserved (HAL-031).

### 3.3 `asset`

| Member | Meaning |
|---|---|
| `type` | `native`, `classic`, `contract` |
| `canonical` | `native`, `CODE:ISSUER`, or `C...` |
| `code`, `issuer` | classic only |
| `contractId` | contract only |
| `decimals` | 7 for native and classic (fixed by the protocol); for contract tokens read from the contract (`decimals()`), recorded, never inferred |

A classic asset and its SAC are the **same asset** here: one snapshot covers trustline holders (`G`) and SAC balance holders (`C`). Asking for the SAC's `C...` address of a classic asset is accepted and canonicalised to the classic form (HAL-018). [I: SAC balances for `G` holders live on trustlines; `C` holders on SAC contract data. SOURCES S-NOTE-P015 item "Classic-asset-as-SAC rules".]

### 3.4 `at`

`{ ledgerSequence, closedAt, closedAtUnix }`. `closedAt` is RFC 3339 UTC with `Z`, whole seconds, and MUST equal `closedAtUnix` rendered. Both come from the ledger header of N, not from the user's request (the request goes in `provenance.requested`).

### 3.5 `holders`

Array of:

```
{ address, holderType, balance, trustlineFlags?, claimants?, poolTotalShares? }
```

* `address`: `G` (account), `C` (contract), `B` (claimable balance id, SEP-23 strkey), `L` (liquidity pool id, SEP-23 strkey). Muxed `M...` never appears: balances belong to the base `G`.
* `holderType`: `account` | `contract` | `claimable_balance` | `liquidity_pool`.
* `balance`: decimal string, base units, **> 0** (zero balances omitted; a trustline with 0 balance is not a holder).
* `trustlineFlags` (account holders of a classic asset only): raw flags, 1 authorized, 2 authorized-to-maintain-liabilities, 4 clawback-enabled. Absent for native. Unauthorised trustlines (flags 0) **are** listed: they hold balance; consumers decide eligibility.
* `claimants` (claimable balance only): destination `G` and base64 XDR of the `ClaimPredicate` for each claimant, in ledger order. HAL does not evaluate predicates.
* `poolTotalShares` (liquidity pool only): total shares outstanding at N.

**Ordering and uniqueness.** `holders` MUST be sorted ascending by `address` compared as byte strings (ASCII), and addresses MUST be unique. (`E_DUPLICATE_HOLDER`.) Since the leading character is part of the address, the effective order is `B`, `C`, `G`, `L`.

**What "holder" means per class** (the holder-completeness rule, 5):

| holderType | What it is | Why it is a holder |
|---|---|---|
| account | `G` account with a trustline (or, for native, an account) | balance in the trustline entry, including amounts reserved by open DEX offers (liabilities do not reduce `balance`) |
| contract | `C` address with a SAC or token balance | SAC contract-data `Balance` entry, or custom-token storage/events |
| claimable_balance | an entry holding the asset | the asset is out of circulation in a trustline but in supply; the entitled party is undetermined (claimants hold a conditional right) |
| liquidity_pool | pool `L` holding the asset as reserve | the asset in a pool's reserve is in supply; pool-share holders are *not* holders of the asset (they hold `pool_share` trustlines of a different asset) |

### 3.6 `coverage` and `reconciliation`

`coverage` has one entry per holder class (`account`, `contract`, `claimableBalance`, `liquidityPool`): `{ included, count, sum, reason? }`. `count` and `sum` are derived from `holders` and MUST match them (`E_SCHEMA_VIOLATION` otherwise). `included: false` requires a `reason` and means the class was **not resolved** in this run.

`reconciliation`: `{ status, holdersSum, referenceSupply?, referenceMethod?, delta?, checks[] }`.

* `holdersSum` = sum of all `holders[].balance`.
* `referenceSupply` = the independent total supply chosen by priority: `contract_total_supply` (10.3, RC-04) > `event_delta` (10.2, RC-03) > `external_current` (10.5, RC-05). `referenceMethod` names which.
* `delta` = `holdersSum - referenceSupply`, signed decimal string.
* `status`:
  * `exact`: a reference supply exists, `delta == "0"`, **every class is included**, and no check has status `fail`;
  * `mismatch`: a reference exists and either `delta != 0` or a check failed;
  * `unreconciled`: no reference supply, or any class excluded.
* **Invariant (schema-enforced):** an excluded class can never produce `exact`; `exact` requires `referenceSupply`, `referenceMethod` and `delta == "0"`.
* `checks`: `{ id, status }` with `id` in `RC-01..RC-06` (section 10), sorted by id; `status` in `pass|fail|skipped`. No free text here: diagnostics go to `provenance` so the hashed content stays method-independent.

### 3.7 `lookThrough` (optional derived view)

When requested (`--look-through`), the reserves held by liquidity pools are apportioned to pool-share holders using rule `pro-rata-floor-largest-remainder/1` (implemented and tested in `hal-assets`): each shareholder gets `floor(reserve * shares / totalShares)`; the leftover units go one each to the holders with the largest remainder `(reserve*shares) mod totalShares`, ties to the byte-wise smaller address; the result sums to `reserve` exactly. Shape: `{ method, pools: [{ poolId, reserve, totalShares, shareholders: [{ address, shares, amount }] }] }`, pools sorted by `poolId`, shareholders by `address`. It is part of the hash when present. `holders` stays the exact-custody view and reconciles without it. [I: record-date entitlement usually wants look-through; custody accounting wants the pool as holder; v1 gives both without conflating them.]

### 3.8 Hash members

`holdersHash` and `snapshotHash`: section 4. Both are required in the schema; the CLI `seal` fills them.

### 3.9 `provenance` (not hashed)

Free-form object. Recommended members: `generator {name, version}`, `generatedAt`, `requested {kind, value}`, `resolver {method, endpoint, answer}`, `baseline {source, asOfLedger, asOfDate, query}`, `replay {fromLedger, toLedger, ledgersRead, lakeCoreVersions}`, `diagnostics []`. It MUST NOT influence any hashed member. Two honest runs by different methods differ here and nowhere else.

## 4. Canonical form and hashes

### 4.1 Canonical JSON v1

A subset of RFC 8785 (JCS) sufficient for this schema:

1. UTF-8, no byte-order mark, no insignificant whitespace.
2. Object members sorted by the UTF-16 code units of their names, ascending, no duplicate names.
3. Arrays keep their order (the schema fixes the order of `holders`, `checks`, `pools`, `shareholders`, `claimants`).
4. Numbers are integers only, written in minimal decimal form; no fraction, exponent or `-0`. Amounts are **strings**, never numbers.
5. `null` is not allowed: omit absent members.
6. Strings: escape `"` `\` and C0 controls (`\b \t \n \f \r`, others as `\u00xx` lower-case); everything else literal (no `\u` escaping of non-ASCII or DEL). No Unicode normalisation.

Canonicalisation errors: `E_NON_CANONICAL_VALUE`.

### 4.2 Hash definition

```
digest(x)       = "sha256:" + lowercase_hex( SHA-256( canonical_json(x) ) )
holdersHash     = digest( document.holders )
snapshotHash    = digest( document without the top-level members
                          "provenance", "holdersHash", "snapshotHash" )
```

Everything else, including `schemaVersion`, `network`, `asset`, `at`, `coverage`, `reconciliation` and `lookThrough`, is inside `snapshotHash`. Output files SHOULD be written in canonical form plus a trailing newline for archival, but verification MUST re-canonicalise and never hash raw file bytes.

### 4.3 Test vectors

* `digest({}) = sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a` (SHA-256 of the two bytes `{}`; checked with `sha256sum`).
* `examples/holders-snapshot.example.json`: `snapshotHash = sha256:6259f52a8930543279a7f6339c7d7285643a3e1584493581fdc79b6ae37612bd`, reproduced by the Rust CLI (`holders-at-ledger verify`) **and** by the independent Python verifier `scripts/verify-snapshot.py` (2026-10-31). The example is synthetic; see its `provenance.note`.

## 5. Holder resolution rules

### 5.1 The ledger lake (layout facts) [P, 2026-10-31]

* Bucket `aws-public-blockchain` (AWS Open Data), anonymous HTTPS `https://aws-public-blockchain.s3.amazonaws.com/`. Prefix `v1.1/stellar/ledgers/pubnet/`, `.config.json` = `{"networkPassphrase":"Public Global Stellar Network ; September 2015","version":"1.0","compression":"zstd","ledgersPerBatch":1,"batchesPerPartition":64000}`.
* Object key: `v1.1/stellar/ledgers/pubnet/<PART>--<start>-<end>/<FILE>--<seq>.xdr.zst` where `start = floor(seq/64000)*64000`, `end = start+63999`, `PART = %08X of (0xFFFFFFFF - start)`, `FILE = %08X of (0xFFFFFFFF - seq)`. The reversed numbering makes S3 listings return the newest partition and ledger first. Implemented and tested in `hal-core::lake`.
* First object is ledger **2**; ledgers 0 and 1 return HTTP 404.
* Body: one zstd-compressed `LedgerCloseMetaBatch` per ledger (~100-170 KB compressed). HEAD of an object returns S3 user metadata including `x-amz-meta-start-ledger`, `x-amz-meta-end-ledger`, `x-amz-meta-start-ledger-close-time` and `x-amz-meta-end-ledger-close-time` (unix seconds), `x-amz-meta-protocol-version`, `x-amz-meta-core-version`. **The close time can therefore be read without downloading the body**; this is the basis of the lake bisection resolver (6.3).
* Newest ledger = the first key under the first (newest) partition prefix of a delimiter listing. Observed lag to Horizon: 3 ledgers on one sample (HAL-008 measures it properly) [U: distribution].
* Testnet uses a different, date-prefixed layout (`ledgers/testnet/2025-06-18/...`) and has no root `.config.json`: out of scope (HAL-031) [U].

### 5.2 Classic assets and their SAC

Holders of `CODE:ISSUER` at N:

1. every trustline entry for the asset with balance > 0 (`account`);
2. every SAC contract-data `Balance` entry with amount > 0 whose contract id is the SAC id of the asset (`contract`); the SAC id is derived from the network id and the asset (`HashIdPreimage::ContractId(FromAsset)`; HAL-016);
3. every claimable balance entry whose asset is the asset (`claimable_balance`);
4. every liquidity pool whose reserve A or B is the asset, with that reserve as balance (`liquidity_pool`).

The **issuer is not a holder** (it has no trustline to itself; issuing is not a balance). Total supply of a classic asset is by definition the sum over 1-4. For `native`, replace 1 by account entries (balance includes reserves; HAL reports the entry balance, not spendable). [I]

### 5.3 Trustlines and flags

Include unauthorised and "maintain liabilities" trustlines with their raw `flags`. Amounts reserved by open offers are part of `balance` (the balance is unchanged until a trade executes) so no separate bucket exists; HAL does not report liabilities. [I: matches the Hubble column semantics; to be confirmed against an offer-heavy account in HAL-013.]

### 5.4 Claimable balances

Hubble has **no claimable-balance snapshot table**, only `claimable_balances_current` [P: stellar-docs silver listing, SOURCES S-HUBBLE-1]. Therefore a claimable balance created before the baseline date and still open at N cannot come from the baseline. Resolution: HAL-012/HAL-014 decide between (a) deriving claimable balances from the lake across the asset's life, (b) a one-time per-asset claimable index export, (c) accepting `unreconciled` with the class excluded. Until decided, the class is **excluded with a reason** and the snapshot cannot be `exact`.

### 5.5 Liquidity pools

Reserves come from the `LiquidityPoolEntry` (`reserveA`, `reserveB`, `totalPoolShares`). Pool share holders are trustlines with a `liquidityPoolId` asset; they are only used for `lookThrough` (3.7).

### 5.6 Contract tokens (SEP-41 / SEP-57)

* A custom token has no standard storage layout. SEP-41 specifies **events**, not storage; it has no `total_supply` [P: SEP-41 v0.5.2 text, SOURCES S-SEP41]. HAL therefore supports two derivations per token, selected by a **token profile** (HAL-017):
  * `storage`: read the contract's balance entries from `ContractData` using a profile of key shape and value shape (profiles for the OZ `Balance(Address)` layout and the `soroban-sdk` token example first);
  * `events`: sum signed deltas from `transfer`, `mint`, `burn`, `clawback` events, honouring both the single-value and map data formats and muxed `to_muxed_id`.
* When both are available HAL computes both and fails a check (RC-03) on disagreement; the disagreeing token goes into the exception corpus (HAL-033). Tokens that emit no events or emit non-conforming events (the CHFD/GYEN class, stellar-etl#467 [V]) are `E_UNSUPPORTED_ASSET_CLASS` unless a storage profile exists.
* SEP-57 frozen tokens remain in the holder's balance; whether to expose the frozen part is open (HAL-032, schema minor bump).
* Classic CAP-67 events for classic assets may have been changed retroactively [V: discussion #1843], so events are a cross-check for classic assets, never the primary source (entries are).

### 5.7 Native XLM

Supported for completeness (account entries). A native snapshot lists every funded account (~millions) and is expected to be very large; implemented last (HAL-035).

### 5.8 Atomicity

Within one ledger, changes are applied in meta order (transaction apply order, then operation order, then the ledger's upgrade/fee changes). The final state after the last change of N is the snapshot. Entries removed during replay are removed from the fold.

## 6. Time resolution

### 6.1 Contract

`ledger_at_or_before(T)` returns the greatest ledger with `close_time <= T`. `T` before the first available ledger -> `E_TIME_BEFORE_GENESIS`; `T` after the newest ledger the source knows -> `E_TIME_FUTURE` (message states that the source may lag).

### 6.2 Primary: Stellar Expert [P, 2026-10-31]

`GET https://api.stellar.expert/explorer/public/ledger/sequence-from-timestamp?timestamp=<unix|RFC3339>` -> `{"sequence":60559443,"timestamp":1767225596,"date":"2025-12-31T23:59:56.000Z"}`. `timestamp=1767225596` -> 60559443; `1767225595` -> 60559442; `1767225597` -> 60559443 (so "at or before", inclusive). Inverse: `.../ledger/timestamp-from-sequence?sequence=N`. The `testnet` network path also answers. Future timestamps return HTTP 400. No documented quota, no SLA, closed source, third-party company [U: limits, terms for commercial use; HAL-004 records]. First call took 10.7 s, later calls 0.7-1.2 s (single sample).

The resolver MUST send a descriptive `User-Agent`, honour `429`/`Retry-After`, cache by `(network, timestamp)`, and cross-check the returned `(sequence, timestamp)` pair against the lake object metadata of that ledger when `--verify-time` is on (default on).

### 6.3 Fallback: lake bisection

`hal_time::bisect_at_or_before(lo, hi, T, closed_at)` is implemented and tested. The lake implementation sets `lo = 2`, `hi = newest ledger` (5.1), and `closed_at(s)` = HEAD of `object_url(s)` reading `x-amz-meta-start-ledger-close-time`. Cost: <= 2 + ceil(log2(hi-lo+1)) HEAD requests (~28 for the current chain), no body download. Alternatives recorded: stellar-etl `get_ledger_range_from_times` logic (Go, SDF) [P per P019 screen], Horizon binary search (history before 2025-09 returns 410) [P].

### 6.4 Disagreement

If both resolvers answer and differ, fail `E_RESOLVER_DISAGREE` with both answers. A mismatch is never silently resolved.

## 7. Sources

### 7.1 Baseline CSV (input to HAL)

File `baseline.csv` (UTF-8, LF, header required) with sidecar `baseline.meta.json`.

Columns: `class,address,asset,balance,flags,last_modified_ledger`

| column | rule |
|---|---|
| `class` | `trustline`, `native_account`, `pool_share`, `pool_reserve`, `contract_balance`, `claimable_balance` |
| `address` | holder address; for `pool_reserve` the pool id (`L...`) |
| `asset` | canonical asset string the row is about |
| `balance` | non-negative integer in base units, no float, no exponent |
| `flags` | integer or empty |
| `last_modified_ledger` | integer |

Sidecar: `{ "asOfLedger": B, "asOfClosedAtUnix": <int>, "source": "hubble-csv"|"hubble-parquet"|"hubble-bigquery", "exportedAt": "...", "query": "<sql or recipe id>" }`. `asOfLedger` is the last ledger whose changes are in the baseline; replay starts at `B+1`. Rows violating the rules -> `E_BASELINE_SCHEMA`.

### 7.2 Hubble facts that shape the baseline [P: stellar-docs, 2026-10-31]

* Dataset `crypto-stellar.snapshots`: `trustlines_snapshot` (columns include `account_id, asset_code, asset_issuer, asset_type, liquidity_pool_id, balance, flags, last_modified_ledger, ledger_sequence, closed_at, valid_from, valid_to, deleted`), `accounts_snapshot`, `liquidity_pools_snapshot` (`asset_a_amount`, `asset_b_amount`), `contract_data_snapshot` (`balance_holder`, `balance` STRING, `key_decoded`, `val_decoded`). All SCD2, **refreshed daily**: "capture inter-day changes, but not multiple changes that occur within the same day". `claimable_balances` exists only as `_current`.
* `balance` is `FLOAT` in `trustlines_snapshot`, `accounts_snapshot` and the pool amounts. A float64 holds integers exactly only up to 2^53 (~9.007e15); balances of 900 million whole units or more (stroops, 7 decimals) can lose the last stroops. The baseline loader MUST detect rows with `balance_stroops > 2^53 - 1` and repair them exactly from the ledger `last_modified_ledger` (HAL-036). Whether `balance` is in stroops or in whole units is [U] (HAL-011).
* Exactly which ledger a `valid_from/valid_to` day boundary corresponds to is [U] (HAL-011): the baseline's `asOfLedger` must be determined, not assumed, from `ledger_sequence`/`closed_at` of the rows and `history_ledgers`.

### 7.3 BigQuery (optional)

Needs a Google Cloud login: **never required**, never used in tests. HAL documents a query recipe producing 7.1 (`docs/hubble-export.md`, HAL-010) and may add a feature-gated `BigQueryBaseline`. Tests use CSV fixtures only.

### 7.4 No-baseline mode

`--baseline none --from-ledger L0` replays from L0 with an empty state. It is correct only if the asset (and its SAC, claimable balances, pool reserves) had no state before L0. HAL records `provenance.baseline.source = "none"` and `provenance.baseline.assertedEmptyBefore = L0`; the user asserts it, and RC-05 (external) helps confirm it when N is near head. This mode makes end-to-end real-data tests possible without BigQuery for recently issued assets (HAL-026).

### 7.5 Replay

For each ledger B+1..N: GET object, zstd-decompress, XDR-decode `LedgerCloseMetaBatch`, extract `LedgerEntryChanges` (V0/V1/V2 meta, fee changes, upgrade changes, Soroban `ContractData`), filter to relevant keys, hand to resolvers. A gap (missing object) -> `E_LAKE_GAP`. Decoding cost is the bottleneck (JS: 4.3-8.2 s per ledger measured in activity-ledger F-6 [P]); HAL decodes in Rust and HAL-024 measures the native cost before any promise is made [U].

## 8. CLI

```
holders-at-ledger resolve-time --at <ledger:N|@unix|RFC3339Z> [--resolver stellar-expert|lake|auto] [--verify-time]
holders-at-ledger snapshot --asset <asset> --at <spec>
                           (--baseline-csv <file> | --baseline none --from-ledger <N>)
                           [--lake-url <url>] [--out <file>] [--look-through]
                           [--head-tolerance <ledgers>] [--allow-unreconciled]
holders-at-ledger verify <snapshot.json>
holders-at-ledger seal <unsealed.json>
holders-at-ledger schema
holders-at-ledger lake-url <sequence>
```

Implemented in the scaffold: `verify`, `seal`, `schema`, `lake-url`, and argument validation for the others, which exit 70 naming their ticket.

Added 2026-11-08 (HAL-048):

```
holders-at-ledger snapshot-batch --plan <file> --index <file> --out-dir <dir>
                                 [--cache-dir <dir>] [--lake-url <url>] [--workers <n>]
```

Plan: `{"items":[{"asset":"CODE:ISSUER"|"native","ledgers":[N,...],"assertNew":false}]}`; the plan is validated before the index is opened (exit 2 on a bad asset, an empty `ledgers` array, or invalid JSON). Output: one canonical document per (asset, ledger) at `<out-dir>/<CODE>-<ISSUER>/<N>.json` (canonical form plus a trailing newline) and `<out-dir>/manifest.json` (`kind: "HoldersSnapshotBatch"`, index window and pre-image counts, one row per item with `status`, `holders`, `snapshotHash` or `error {code, message}`). Unreconciled items are written (as with `--allow-unreconciled`); the command exits 2 if any item failed. Every document is identical to what `snapshot` writes for that item alone.

### 8.4 Exit codes

0 success; 1 runtime error (network, decode, lake gap); 2 invalid argument/address/amount/asset; 3 `E_SUPPLY_MISMATCH` (reconciliation not `exact` and `--allow-unreconciled` not given); 4 `E_HASH_MISMATCH` or `E_SCHEMA_VIOLATION`; 70 `E_NOT_IMPLEMENTED`. Errors print `E_CODE: message` to stderr. Output is written only on exit 0 (or 3 with `--allow-unreconciled`).

## 9. Error codes

`E_INVALID_ARGUMENT`, `E_INVALID_ADDRESS`, `E_INVALID_AMOUNT`, `E_INVALID_ASSET`, `E_NON_CANONICAL_VALUE`, `E_TIME_FUTURE`, `E_TIME_BEFORE_GENESIS`, `E_RESOLVER_UNAVAILABLE`, `E_RESOLVER_DISAGREE`, `E_BASELINE_UNAVAILABLE`, `E_BASELINE_SCHEMA`, `E_LAKE_UNAVAILABLE`, `E_LAKE_GAP`, `E_XDR_DECODE`, `E_UNSUPPORTED_ASSET_CLASS`, `E_NEGATIVE_BALANCE`, `E_DUPLICATE_HOLDER`, `E_SUPPLY_MISMATCH`, `E_HASH_MISMATCH`, `E_SCHEMA_VIOLATION`, `E_NOT_IMPLEMENTED`. Codes are stable; messages are not. Defined in `hal-core::error`.

## 10. Reconciliation checks

Each run records which checks ran in `reconciliation.checks`.

| id | Check | Reference method | Skip when |
|---|---|---|---|
| RC-01 | Structure: holders sorted, unique, balances > 0, all addresses valid for their `holderType` | none | never |
| RC-02 | `holdersSum` equals the sum of `coverage.*.sum` and of `holders` | none | never |
| RC-03 | **Event delta**: (sum of holders at N) - (baseline sum) equals net CAP-67 `mint - burn - clawback` over (B, N] for the asset. Catches replay misses (missed entry changes, claimed balances, pool deposits). Does **not** detect an error inside the baseline | `event_delta` | events unavailable for the range (no-baseline mode uses a baseline sum of 0 and still runs) |
| RC-04 | **Contract total supply**: the token's own supply (OZ `TotalSupply` instance key, SEP-57 `total_supply()` read from contract data at N) equals `holdersSum` | `contract_total_supply` | token has no supply entry |
| RC-05 | **External current supply**: Stellar Expert `/asset/{id}` `supply` equals `holdersSum`, only when `N >= head - head_tolerance` (default 12 ledgers) | `external_current` | N not near head |
| RC-06 | **Spot checks**: K holders (default 20, chosen by a deterministic PRNG seeded from `asset.canonical` and `ledgerSequence`) re-read directly (RPC `getLedgerEntries` when N is inside RPC retention, else lake point reads) | none | N outside retention and no point-read implementation |

[U: whether RC-03 alone is a sufficient independent reference for a classic asset whose baseline came from float columns; HAL-036 and the HAL-011 spike decide whether a second baseline cross-check (Hubble aggregate supply for day D-1) is needed.]

## 11. Determinism requirements

For identical (asset, N, baseline content, lake content): identical `holders`, `coverage`, `reconciliation`, `lookThrough`, `snapshotHash` regardless of resolver, thread count, host, locale or time of day. No floating point anywhere in the pipeline after baseline load. No iteration over hash maps in output paths (use ordered maps). `provenance` is the only place for non-deterministic data. A CI test runs the pipeline twice and compares bytes (HAL-029).

## 12. Out of scope and non-goals

* Entitlement, pro-rata payouts, rounding of distributions, withholding: the snapshot is an input to those (dtc-kit, Concord).
* Contracts holding for others: a `C` that is a vault, AMM pair or lending pool is a holder as-is; no look-through (candidate v2, HAL-adjacent brief).
* Identity or KYC of holders; sanction screening (G-LEGAL).
* Anything that signs or submits a transaction; custody (G-VALUE, G-LEGAL).
* Hosting the snapshot as a service.
* Ledgers before 2 and the pre-2025 history-archive-only era beyond what the lake serves.

## 13. Open items (each has a spike or ticket)

| Item | Ticket |
|---|---|
| Hubble `balance` units and float exactness; the ledger a day boundary maps to | HAL-011 |
| Baseline without BigQuery for old assets | HAL-012 |
| Claimable balance baseline | HAL-014 |
| Native decode cost per ledger | HAL-024 |
| Stellar Expert limits and terms | HAL-004 |
| Lake lag and availability distribution | HAL-008 |
| Testnet lake layout | HAL-031 |
| SEP-57 frozen-token exposure | HAL-032 |
| Token exception corpus (non-conforming tokens) | HAL-033 |

## 14. State at any past ledger (A1, added 2026-11-03)

Idea A1 of `../zero-to-one-discovery/reports/SDF open issues build gaps.md` section 5a (stellar-rpc#375): read ledger entries as of a past ledger N, and fork that state into a Soroban test. Crate `crates/state` (`sik-holders-at-ledger-state`, lib `hal_state`). Prior art and the scope cut are in `PRIOR-ART.md` (re-check 2026-11-03).

### 14.1 Decoding (HAL-009)

`hal_sources::decode` decodes lake objects with `stellar-xdr` **=30.0.0** (checked on recorded protocol-23..29 pubnet ledgers and live protocol-30 testnet ledgers, 2026-12-03; 28.0.0 rejects the protocol-30 ones). The fork export is JSON and still loads in soroban-sdk 29.0.1, which uses 28 (`fork-test/`). Ledger-entry changes are emitted in this order, which the index **verifies** rather than assumes (14.2, pre-image check):

1. `fee_processing` of every transaction (core charges all fees before applying any transaction);
2. LedgerCloseMeta V0/V1: per transaction in `tx_processing` order, `tx_changes_before` (or V1 `tx_changes`), each operation's `changes`, `tx_changes_after`. LedgerCloseMeta V2 (protocol 23+): the **classic phase** first (classic transactions as above, in order), then the **Soroban phase**: the `tx_changes_before` (sequence bumps) of every Soroban transaction (a transaction whose meta has `soroban_meta`), then each Soroban transaction's operation changes and `tx_changes_after`. Derived from the pre-image check on pubnet ledgers 65,293,159, 65,293,160 and 65,293,162 (2026-11-04, `holders-at-ledger key-changes`): a Soroban transaction's sequence bump precedes another Soroban transaction's operation but follows a classic transaction's operation [P: meta; I: the phase model]. Moving every bump first produced 42 and 410 mismatches on two windows; this order produced 0;
3. `post_tx_apply_fee_processing` of every transaction (LedgerCloseMeta V2, protocol 23+ refunds);
4. `upgrades_processing` changes;
5. `evicted_keys` (V1/V2).

Change kinds: CREATED, UPDATED, REMOVED, STATE (pre-image), RESTORED (protocol 23+), and EVICTED (synthetic, from `evicted_keys`).

### 14.2 Index (HAL-040)

A single redb file (`redb` 2.6, MIT/Apache-2.0). Tables: `versions[(LedgerKey XDR, ledger u32)] -> tag || LedgerEntry XDR`, `ledgers[u32] -> header facts`, `meta`. Tags: 0 absent, 1 live, 2 archived (persistent entry evicted to the hot archive; payload = last live entry if seen), 3 unknown.

* The window `[first, last]` is contiguous and grows forward only. `append` refuses a gap (`E_LAKE_GAP`) and refuses a ledger whose `previous_hash` differs from the stored hash of the ledger before it (`E_HASH_MISMATCH`): the indexed range is a verified hash chain.
* For every key changed in the window, a **baseline record** at `base = first - 1` comes from the first change seen for that key: a STATE pre-image (live), CREATED (absent), RESTORED (archived), anything else (unknown; counted). Then one record per ledger in which the key changed, holding its state after that ledger closed (last change in the ledger wins).
* **TTL entries (protocol 23+):** Soroban transactions in different parallel clusters can each extend the TTL of a shared read-only entry from the same stage-start value, so a TTL pre-image may be older than the running state (observed on pubnet ledger 65,290,624: transactions 129 and 145 both moved one TTL from 65,809,010 to 65,809,024 [P: `key-changes`]). Within a ledger the index keeps the **maximum** TTL, and such pre-images are counted as `ttl_stale_preimages`, not as mismatches. [I: matches core keeping the largest extension; the tip check compares the resulting `liveUntilLedgerSeq` with RPC.]
* **Pre-image check:** every STATE pre-image is compared with the running state the index reconstructed (from earlier changes in the same ledger or earlier records). Mismatches are counted in `preimage_mismatches`; a non-zero count means an ordering or decode bug and invalidates the index.
* Queryable ledgers: `[first - 1, last]`.

### 14.3 Resolution of one key at N (HAL-041)

1. A record `<= N` exists: it is the answer (live / absent / archived / unknown).
2. No record (key never changed in `[first, last]`): the state at N equals the state at `last`. With an upstream RPC, an upstream entry with `lastModifiedLedgerSeq < first` is accepted; an upstream entry modified at or after `first` is *unresolved* (index behind upstream, or a missed change); an upstream absence is accepted only if the upstream tip is `<= last`.
3. `liveUntilLedgerSeq` of contract data/code is the TTL entry (key `sha256(LedgerKey XDR)`) resolved by the same rules.

Absent and unknown are never conflated: answers list `absent` keys and `unresolved` keys with reasons separately.

### 14.4 JSON-RPC (HAL-041)

`holders-at-ledger serve --db <file> [--addr 127.0.0.1:8001] [--upstream <rpc url>]`, HTTP/1.1 POST, JSON-RPC 2.0:

* `getLedgerEntries {keys: [base64 LedgerKey] (1..200), ledger?: u32, xdrFormat?: "base64"}` -> `{entries: [{key, xdr, lastModifiedLedgerSeq, liveUntilLedgerSeq?, extXdr, source, archived?}], ledger, latestLedger, oldestLedger, absent: [key], unresolved: [{key, reason}]}`. `entries[]` members `key`, `xdr` (LedgerEntryData), `lastModifiedLedgerSeq`, `liveUntilLedgerSeq`, `extXdr` and the top-level `latestLedger` mirror Stellar RPC; `ledger`, `oldestLedger`, `absent`, `unresolved`, `source`, `archived` are additions. Default `ledger` = `latestLedger` (newest indexed).
* `getLatestLedger {}` -> `{sequence, protocolVersion, closeTime, id}` of the newest indexed ledger.
* `getHealth {}` -> `{status, oldestLedger, latestLedger}`.
* Errors: `-32602` invalid params (bad key, ledger outside the window), `-32601` unknown method, `-32603` internal.

Library: `hal_state::get_ledger_entries(&index, &keys_b64, Option<ledger>, Option<&RpcClient>)`. CLI: `get-entries --db F [--ledger N] [--upstream URL] KEY...` (keys as base64 or `account:G…`, `trustline:G…:CODE:ISSUER`, `instance:C…`), `history --db F KEY`, `index`, `index-info`.

### 14.5 Fork export (HAL-044)

`holders-at-ledger fork --db F --ledger N [--contract C…]* [--account G…]* [--trustline G…:CODE:ISSUER]* [--key K]* [--upstream URL] --out snap.json` writes the soroban-ledger-snapshot 29.0.1 JSON (`protocol_version, sequence_number, timestamp, network_id (hex), base_reserve, min_persistent_entry_ttl, min_temp_entry_ttl, max_entry_ttl, ledger_entries: [{entry, live_until}]`), loadable with `Env::from_ledger_snapshot_file`, and `snap.provenance.json` (source of every key, unresolved keys). Header facts come from the index at N; TTL settings from the `StateArchival` config entry at N. Included: per contract the instance, its Wasm code, every contract-data key of it the index saw change, TTLs; per account the account entry and every trustline of it the index saw change; explicit trustlines and keys. Archived entries are left out (listed as unresolved). Limitation: contract-data keys that never changed in the window are not enumerable from a change log; pass them with `--key`.

### 14.6 Record-date snapshot over the index (HAL-019 path)

`holders-at-ledger snapshot --asset <native|CODE:ISSUER> --at ledger:N --index F [--baseline-csv F] [--cache-dir D] [--out F] [--allow-unreconciled]`:

* candidate keys = every trustline (or account, for native), claimable balance, liquidity pool and SAC contract-data key in the index; each is resolved at N and fed to the `hal_assets` resolvers;
* a baseline CSV must have `asOfLedger == first - 1`; index data supersedes baseline rows key by key;
* without a baseline the classes are `included` only if completeness is proven: the issuer account was created inside the window (its baseline record is absent), so no entry of the asset can predate it. Otherwise all classes are excluded with a reason and the status is `unreconciled`;
* RC-03 `event_delta` = baseline sum + net CAP-67 `mint - burn - clawback` events of the asset's SAC over `[first, N]` (from the lake objects, normally the cache). RC-01/RC-02 are enforced by assembly; RC-05 and RC-06 are `skipped` in this version; RC-04 runs for contract tokens only.
* Contract tokens (`C…`): only the OpenZeppelin `stellar-tokens` v0.7 storage layout is read (instance `Meta` and `TotalSupply`, persistent `Balance(Address) -> i128`); anything else, including a SAC passed by its `C…` id, is `E_UNSUPPORTED_ASSET_CLASS`. Completeness is proven when the contract instance was created inside the window; there is no baseline format. Archived balance entries count (the holder can restore them). RC-04 compares `holdersSum` with `TotalSupply`; RC-03 compares it with net `mint - burn - clawback` events. Per-holder event derivation (5.6) is not implemented.
* The index records its network (`--network public|testnet`) and never mixes two; the snapshot's `network` comes from it.
* A request by instant is recorded as `provenance.requested = {kind: "time", valueUnix, nextLedgerClosedAtUnix?}`, so a reader can check that ledger N was the last one closed at or before the instant.
* `provenance.eventDelta` is present only when RC-03 ran (canonical output has no `null`; fixed 2026-11-08, before that an unreconciled snapshot could not be written).
* The base ledger `first - 1` is queryable per key, but the index stores no header for it, so a snapshot there fails with `E_LAKE_GAP` (no `closedAt`). HAL-049.
* Batch (HAL-048): candidate keys are enumerated once per batch (trustlines grouped by asset) and supply events are scanned once over `[first, max N]` for every SAC whose request can reconcile, with per-ledger nets so RC-03 at any N is a prefix sum (`hal_state::holders::EventDeltas`).
