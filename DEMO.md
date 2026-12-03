# Demo

About five minutes. Everything below runs from a clean checkout with Node.js 22.18 or later and pnpm 10.22.0. No keys, no accounts. Steps 1 to 3 need no network after install; step 4 reads Stellar testnet. **DTC-shaped, not DTC-certified.** Not an audit, not legal advice.

The console is also hosted at <https://queency-mimi.github.io/issuer-readiness-kit/>. A one-minute recording of it: [`docs/media/demo.mp4`](docs/media/demo.mp4).

## 0. Your own asset

Open the [page](https://queency-mimi.github.io/issuer-readiness-kit/), paste `CODE:ISSUER`, press **Check**. Add a few wallet addresses, then **Save page**. The same from a terminal, on a testnet asset:

```sh
pnpm irk asset USDC:GBBD47IF6LWK7P7MDEVSCWR7DPUWV3NY3DTQEVFL4NAT4AQH3ZLLFLA5 --network testnet
```

The recording below predates this step.

## 1. One command

```sh
pnpm install
pnpm irk readiness
```

```
SIK Demo Security (SIKD), demo token: 50 pass, 6 fail, 52 not checked
  FAIL RCV-02 Wallet carol (GBYU...BLXS) can receive the token
  FAIL RCV-03 Wallet mallory (GDJV...L5N6) can receive the token
  FAIL IV-S41-21 Muxed destination credits the base address
  FAIL CTL-03 Every administrative operation on the token has an approval record
  FAIL CTL-04 The token itself stops a forced transfer to an unverified address
  FAIL token.interface The token interface on Stellar is SEP-41 (transfer, balance, allowance, burn).
```

The exit code is 1 because there are failures. Open `out/readiness/demo/pack.html`.

What to say:

- Carol is frozen and mallory was never verified, so neither can receive. That is the token working, shown before a payment fails.
- Only 4 of 44 administrative operations have an approval record. The rest are setup and test runs signed with the operator key. The pack does not hide them.
- A forced transfer to an unverified address succeeds on this token. The rule has to be enforced by approval policy before the call.
- 52 lines are not checked. They are open questions, never counted as passes.

## 2. Change one byte

```sh
cp out/readiness/demo/pack.json /tmp/altered.json
sed -i 's/"result": *"fail"/"result": "pass"/' /tmp/altered.json
pnpm irk verify out/readiness/demo/pack.json   # ok: the pack and its evidence files are unchanged
pnpm irk verify /tmp/altered.json              # the pack was altered after it was sealed
```

The seal shows that a file changed after it was written. It is a hash, not a signature: it does not prove who wrote the pack.

## 3. The console

```sh
pnpm web
```

| Screen | Point |
|---|---|
| Overview | Failed, passed and not checked, per question |
| Wallets | Which wallets are refused, with the contract error and ledger |
| Controls | Approvals with the people, ledger and transaction; the 40 operations without one |
| Record date | 900 + 600 + 250 = 1750, equal to the token's own total supply |
| DTC requirements | Every row says whether the requirement is published, inferred or unknown |
| Evidence pack | Download it; press "Check seal" |

Switch the token to USDY, BENJI or CETES for read-only observations of public mainnet state. They imply no affiliation and are not assessments of any issuer.

## 4. Ask testnet now

In the console, open **Live testnet** and press **Frozen holder**, then **Verified holder**. The page simulates a transfer; it holds no key and sends nothing. After a testnet reset the demo token is gone until `pnpm demo-token:deploy --force`.
