# fixtures

Fixtures are captured by script, never by hand (docs/CONVENTIONS.md). Each fixture file `X.json` has a sibling `X.provenance.json`:

```json
{
  "script": "scripts/<capture script>",
  "capturedAt": "2026-10-31T16:03:11Z",
  "sources": ["<URL or RPC method>", "..."],
  "network": "public",
  "ledgers": "60559442-60559443",
  "bytes": 12345,
  "notes": "read-only; what was NOT captured"
}
```

Rules: mainnet read-only captures only; no keys; no private data; total size per fixture directory stays small (the lake slice for HAL-009 is about 6 MB and states its ledger range); record the exact ledger numbers.

| Path | Status | Created by |
|---|---|---|
| `time/resolver-vectors.json` | captured 2026-10-31 | `scripts/capture-resolver-vectors.sh` (4 Stellar Expert queries + 4 lake HEAD requests) |
| `schema/valid`, `schema/invalid` | empty | HAL-002 |
| `canonical/vectors.json` | empty | HAL-003 |
| `baseline/` | empty | HAL-007 |
| `lake/slice-001/` | captured 2026-11-03: pubnet ledgers 65,290,000-65,290,019, 3.19 MB, objects stored unmodified under their bucket keys (`slice.provenance.json`) | `scripts/capture-lake-slice.sh 65290000 20 fixtures/lake/slice-001` |
| `baseline/` | synthetic, labelled in the sidecar `query` | `scripts/gen-baseline-fixtures.py` |
| `state/tip-compare.json` | captured 2026-11-08: a fresh 250-ledger index (head 65,375,697, current decoder) vs mainnet RPC `getLedgerEntries` (hashes of XDR, not entries); ingest report `state/tip-index-250.report.json`; the 2026-11-04 capture is in `state/archive/` | `holders-at-ledger compare-tip` (provenance beside it) |
| `state/ingest-1000.report.json` | measured 2026-11-04: ingest of 65,289,616-65,290,615 | `holders-at-ledger index --report` |
| `fork/usdc-sac-65293391.*` | captured 2026-11-04: USDC SAC fork at 65,293,391 + provenance + expectations, read by `fork-test/` | `scripts/capture-fork-fixture.sh` (same `fork` command) |
| `golden/robovac-65290900.json` | captured 2026-11-04: real `exact` HoldersSnapshot | `holders-at-ledger snapshot ... --assert-new` (provenance beside it) |

The example under `examples/` is synthetic and says so inside the file; it is not a fixture.
