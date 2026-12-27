# Console

The first page says who this is for and shows check, sign and move with recorded results. Behind it: a check for any classic asset, the signed certificate, the bridge, and the sample report.

```sh
pnpm web          # development server
pnpm web:build    # typecheck and build to web/dist (static files, any host)
```

| View | Shows |
|---|---|
| Home | The signed stub beside a report, which stop matching when a failure is hidden; the two 2027 dates; recorded results of each step. Needs no network |
| Bridge | Sends a small test transfer through the demo server and times it; reads both supplies from the visitor's browser; the theft drill and recorded transfers. Without a server it shows recordings only |
| Check an asset | For any `CODE:ISSUER`: whether its website lists it, what the issuer can do, how many keys that takes, whether addresses you enter can receive it, six behaviour probes, holders now, and a saved report. `#/check/<network>/<CODE:ISSUER>` links to a result |
| Overview (sample report) | Passed, failed and not checked, per question |
| Wallets, Token behaviour, Controls, Record date, DTC requirements | Every line of that section with its evidence file |
| Evidence pack | Discrepancies, evidence file hashes, downloads, and a seal check run in the browser |
| Live testnet | Asks the demo token whether an address can receive it, now |

The asset check sends `GET` requests to Horizon, one `getLedgerEntries` request to Soroban RPC, and fetches
`stellar.toml` from the home domain the issuer account names (only a plain public host name). Its logic is in
`packages/irk/src/asset/inspect.ts`. The wallet check (`receive.ts` beside it) reads each account from
Horizon, and for a contract address reads its ledger entry and simulates a transfer. The address list is kept
out of the link and not stored. Behaviour (`behaviour.ts`) simulates the read-only probes; holders
(`holders.ts`) pages through Horizon and keeps totals only; the saved report (`report.ts`) is built and
sealed in the browser. Nothing is signed, sent or stored.

Everything except the bridge, the asset check and the live tab is bundled at build time from `fixtures/packs/*/pack.json`, so it works
without a network and shows what `pnpm irk readiness` wrote. Rebuild after regenerating a pack.

The live tab sends only `simulateTransaction` requests to `https://soroban-testnet.stellar.org`. It has
no key, no wallet and no way to submit a transaction. A testnet reset removes the demo token.

Design tokens and components under `src/ui/kit/` and `src/styles/kit/` are copies from the parent kit's
design system. Bundled third-party licences are in `public/licenses/`.
