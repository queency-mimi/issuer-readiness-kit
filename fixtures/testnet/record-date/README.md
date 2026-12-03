# Record-date snapshot of the demo token (testnet, M16)

`holders-2026-12-02.json` is the holders-at-ledger snapshot of the demo token ([`demo-token.json`](../demo-token.json)) as of 2026-12-03T01:00:00Z, which is 20:00 in New York on the record date 2026-12-02 (the DTC capture time; that profile row is `inferred`). It is ledger 6047190: closed 00:59:57Z, with ledger 6047191 closing after the instant. Status `exact`: the three balances add up to the token's own `TotalSupply`, 1750.

Source: SDF's public testnet ledger lake. Testnet only; nothing was signed to make it. A testnet reset removes these ledgers, after which this file can be checked but not reproduced.

## Reproduce

```bash
cargo build --release -p sik-holders-at-ledger-cli
H=target/release/holders-at-ledger
$H index --db .cache/testnet/hal/index.redb --network testnet --from 6046838 --to 6047752 --cache-dir .cache/testnet/hal/lake
$H snapshot --asset CBT7H3OLUBJA4K35J2OHDTCRE7X6FFE3EGPVJ77VC6TVJLDJXKOFPYS7 --at 2026-12-03T01:00:00Z \
  --index .cache/testnet/hal/index.redb --cache-dir .cache/testnet/hal/lake --out snapshot.json
$H verify snapshot.json
python3 -I scripts/holders-at-ledger/verify-snapshot.py snapshot.json
```

The window starts before the token was deployed (ledger 6046841), which is what makes `exact` provable.

## What consumes it

`packages/dtc-kit-reconciliation/test/record-date.test.ts` checks both hashes, captures positions at the DTC instant and reconciles a consolidated credit against client sub-ledgers. The participant books, the credit and the DTC balance export there are synthetic.
