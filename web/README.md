# Console

One page for the five checks, plus the evidence pack and a live testnet tab.

```sh
pnpm web          # development server
pnpm web:build    # typecheck and build to web/dist (static files, any host)
```

| View | Shows |
|---|---|
| Overview | Passed, failed and not checked, per question |
| Wallets, Token behaviour, Controls, Record date, DTC requirements | Every line of that section with its evidence file |
| Evidence pack | Discrepancies, evidence file hashes, downloads, and a seal check run in the browser |
| Live testnet | Asks the demo token whether an address can receive it, now |

Everything except the live tab is bundled at build time from `fixtures/packs/*/pack.json`, so it works
without a network and shows what `pnpm irk readiness` wrote. Rebuild after regenerating a pack.

The live tab sends only `simulateTransaction` requests to `https://soroban-testnet.stellar.org`. It has
no key, no wallet and no way to submit a transaction. A testnet reset removes the demo token.

Design tokens and components under `src/ui/kit/` and `src/styles/kit/` are copies from the parent kit's
design system. Bundled third-party licences are in `public/licenses/`.
