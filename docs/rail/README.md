# rail: the burn-and-mint bridge

Moves an issuer's own token between Stellar and an EVM chain (Monad testnet today). The token is burned on one chain and minted on the other, so there is no pool of locked tokens to steal and no wrapped copy.

**Testnet only, unaudited, DEMO-ONLY** (gates G-VALUE and G-CRYPTO in [`docs/GATES.md`](../GATES.md)).

## Why

A USDT0 transfer from Stellar to Monad took its sender about 30 minutes, because that route is configured to wait for 320 Stellar confirmations. A closed Stellar ledger is already final, so this bridge acts on the first one. It is not the only fast route: other issuers run burn-and-mint on Stellar today, some with short waits. What is here is a small, readable version an issuer can run and test, with the failure cases shown.

## Measured

Every transfer in [`fixtures/rail/transfers.testnet.json`](../../fixtures/rail/transfers.testnet.json), from submitting the burn to seeing the mint, with everything on one laptop on 26 and 27 December 2026:

| Direction | Transfers | Seconds to arrive | Confirmed by Stellar's validators |
|---|---|---|---|
| Stellar to Monad, votes heard live | 4 | 4.9 to 6.4, and one of 10.4 | 13.2 to 14.8 s after sending |
| Stellar to Monad, votes from the archives | 7 | 3.5 to 5.7, and two of 12.7 and 13.7 | 38 to 334 s after the burn |
| Stellar to Monad, signers switched off | 1 | 104 | the same moment |
| Monad to Stellar | 4 | 5.3 to 7.1 | no, signers only |

In the 10.4 s and 12.7 s transfers a Stellar provider did not answer the signers within three seconds. The first seven had to wait for the validators' archives, which are written about every five minutes. The prover now listens to the validators directly and uses the archives only as a backup. The 14 transfers of the bridge before this, up to 18.8 s, are in [`transfers.v1.json`](../../fixtures/rail/transfers.v1.json). The clock starts when the burn is submitted. Preparing the transaction before that usually takes under a second, and took about six once.

## How it works

1. **Burn.** The holder calls `burn` on the source chain. The contract stores the full message under the next number.
2. **Approve.** Three signers are asked "did burn N happen?", never "sign this". Each looks it up itself, in final state only, checks every field against what it was configured with, and signs. Two signatures are enough.
3. **Mint.** Anyone can deliver the message and signatures. The destination checks the signers, source contract, token, destination and cap, records the number, and mints. A number mints once.
4. **Confirm, Stellar to Monad only.** Seconds later the Monad contract checks the signatures of Stellar's own validators over the same burn. Until then the amount counts against the cap. See [`PROOF.md`](PROOF.md).

| Part | Where |
|---|---|
| Stellar contract | [`contracts/rail/`](../../contracts/rail/) |
| EVM contracts | [`contracts/rail-evm/`](../../contracts/rail-evm/) |
| Message format, signers, relayer, watcher | [`packages/rail/`](../../packages/rail/) |
| Shared test vectors, deployment record, transfers, drill | [`fixtures/rail/`](../../fixtures/rail/) |
| Web page | [`web/src/views/Bridge.tsx`](../../web/src/views/Bridge.tsx) |

The message is 290 bytes, fixed width, hashed with keccak256. Rust, Solidity and TypeScript are tested against the same vectors.

## What stops a theft

| Attack | What happens |
|---|---|
| Replay a transfer | Refused: the number is already minted |
| One signer, or the same signer twice | Refused: two different signers are needed |
| A copycat contract on the other chain | Refused: only the linked contract is accepted, and the link cannot be changed |
| One false Stellar data provider | No signature: every signer needs two providers to agree |
| One false Monad data provider | One signer fooled, which is below the threshold |
| Two stolen signer keys | **Works, up to the cap (10,000 tokens on Monad in total, not per hour), until the watcher pauses both chains** |

The first three, and stolen keys returning more to Stellar than ever left it, are simulated against the live Stellar contract by `pnpm --filter @sik/rail run attack`. The same rules are covered by unit tests on the EVM contract, but the attack script has not been run against the live one.

The last row was tried for real, on a throwaway testnet deployment of the earlier contracts, with our own signer keys: [`fixtures/rail/drill.testnet.json`](../../fixtures/rail/drill.testnet.json). 500 unbacked tokens were minted at 0.6 s, the watcher raised the alarm at 6.6 s, Monad was paused at 9.3 s and Stellar at 13.8 s. One run, not a guarantee.

## What is still weak

- One operator runs all three signers, the relayer and the watcher, on one machine. Separate keys do not help if that machine is taken. A real deployment needs independent operators. The software for that is ready, [`OPERATOR.md`](OPERATOR.md), and the change of signers was rehearsed on a local copy, but nobody outside runs one yet.
- One person also holds the owner key, which can replace the signers after an hour's wait.
- The Monad contract cannot see what left Stellar at the moment it mints. Until the validators confirm, only the cap and the watcher protect it. The Stellar contract has a limit of its own: it never releases more than left.
- Signers trust RPC providers. From Stellar to Monad, the validators' signatures check them afterwards. From Monad to Stellar, nothing does.
- The Stellar Development Foundation runs all three testnet validators.
- If either Stellar provider is down, transfers from Stellar stop.
- No external audit.

## Run it

To run one signer for this bridge, see [`OPERATOR.md`](OPERATOR.md).

```sh
pnpm install
pnpm demo        # http://127.0.0.1:7100
```

With the deployment's keys in `.cache/rail/`, this starts the signers, the watcher, the prover and the page, and the page can send. Without them it shows the recorded transfers and reads both supplies live, and sending is off. The keys are never in the repository.

To run your own deployment, with Foundry, the Stellar CLI and some Monad testnet MON:

```sh
export RAIL_PROFILE=drill                      # a separate copy with its own key file
pnpm --filter @sik/rail run keys               # creates testnet keys, prints the address to fund
(cd contracts/rail && stellar contract build)
(cd contracts/rail-evm && forge build)
pnpm --filter @sik/rail run deploy --force     # replaces the drill record with yours
pnpm --filter @sik/rail run drill              # the theft drill; leaves that copy paused
```

If a transfer stops after the burn, the tokens are not lost: `pnpm --filter @sik/rail run transfer deliver to-evm N` delivers burn `N`.
