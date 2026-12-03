# Read-only results on public mainnet tokens (M17)

Recorded 2026-12-03 (mainnet, protocol 30) against BENJI, USDY and CETES. Only Horizon `GET` and RPC simulation were used: there is no key, and nothing was signed or sent.

These are observations of public ledger state at one moment. They are not an assessment of any issuer, product or company, and the kit has no affiliation with them. Look-alike assets use the same codes, so each file records what ties the issuer account to its home domain; for BENJI that link is one-sided.

| Per token | What is in it |
|---|---|
| `receive.json` | The captured state, three destinations (the issuer, an address that never existed, an account with no line for the token), what simulating the transfer said, and what each receive library said. No investor accounts are used |
| `probes.json` | The `sep41-core` invariants observable without writing, run on the asset's Stellar Asset Contract: USDY and CETES 6 pass, 16 not checked; BENJI 5 pass, 17 not checked (it needs issuer authorisation, so the balance check is never reached). Each skipped one says why |
| `record-date.json` | A holders-at-ledger run over ledgers 65,795,578-65,795,697: status `unreconciled`. Summary only; holder lists are not committed |

## What these results do not show

* **No record-date holder list.** These assets are older than the indexed window and no baseline was loaded, so completeness cannot be proven. A baseline (a Hubble export for the day before the window) is needed; obtaining one needs an account the kit does not have.
* **No write behaviour.** Transfers, freezes and clawback are not exercised on mainnet.
* Stellar-Preflight was not run (it needs opt-in), and stellar-check does not assess payments that involve the issuer.

`packages/irk/test/mainnet.test.ts` replays the libraries offline over the captured state.

## Re-run

```bash
pnpm --filter @sik/irk run mainnet          # receive.json and probes.json
cargo build --release -p sik-holders-at-ledger-cli
H=target/release/holders-at-ledger
N=$($H lake-head)
$H index --db .cache/mainnet/index.redb --from $((N-119)) --to $N --cache-dir .cache/mainnet/lake
mkdir -p .cache/mainnet/snap
for t in benji:BENJI:GBHNGLLIE3KWGKCHIKMHJ5HVZHYIK7WTBE4QF5PLAKL4CJGSEU7HZIW5 \
         usdy:USDY:GAJMPX5NBOG6TQFPQGRABJEEB2YE7RFRLUKJDZAZGAD5GFX4J7TADAZ6 \
         cetes:CETES:GCRYUGD5NVARGXT56XEZI5CIFCQETYHAPQQTHO2O3IQZTHDH4LATMYWC; do
  $H snapshot --asset "${t#*:}" --at ledger:$N --index .cache/mainnet/index.redb \
    --cache-dir .cache/mainnet/lake --out ".cache/mainnet/snap/${t%%:*}.json" --allow-unreconciled
done
node packages/irk/scripts/mainnet-record-date.ts
```
