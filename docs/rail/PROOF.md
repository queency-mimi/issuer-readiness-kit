# Proving a burn with Stellar's own validators

The signers are fast, but you have to trust them. This is the part that does not need them: the Monad contract checks the signatures of Stellar's own validators and decides for itself whether a burn happened.

**Testnet only, unaudited, and one way: Stellar to Monad.** The demo page uses it: `pnpm demo` proves every burn on its own, and the page shows when each one is confirmed. The bridge before this is recorded in [`deployment.v1.json`](../../fixtures/rail/deployment.v1.json).

## Two lanes

| | Fast lane, `mint` | Proof lane, `prove` |
|---|---|---|
| Who vouches for the burn | Two of the rail's three signers | Two of Stellar's three testnet validators |
| Time | Seconds | About 14 seconds. Up to about six minutes if the votes have to come from the archives |
| Limit | 10,000 tokens **in total** until proven | 10,000 per hour |

Every fast transfer is meant to be proven afterwards. What that changes:

- **Stolen signer keys** can mint one cap in total. Before, it was one cap every hour. Waiting does not help the thief, because only a proof frees the limit.
- **Signers that disappear** cannot trap anyone's tokens. The burn can be proven and minted without them.
- **Signers that lie** are caught by the contract. If a proof contradicts what they approved, it pauses itself.

If nobody submits proofs, the fast lane stops once the cap is used. Anyone can submit them, and a false one is refused. The demo's prover has a key that only pays gas. It gives the signers a minute before it mints in their place.

Tried on 26 December 2026, both in [`proofs.testnet.json`](../../fixtures/rail/proofs.testnet.json): 20 tokens arrived through the signers and were proven 120 seconds after the burn. Then all signers were switched off, and 30 tokens were minted by proof alone, 104 seconds after the burn. Each proof was about 55 KB and cost about 1.8 million gas; later ones cost up to 2.6 million. The demo's own prover then confirmed six more transfers without help, 38 to 334 seconds after their burns, waiting for the archives.

On 27 December 2026 the prover began to listen to the validators directly, and four transfers were confirmed 13.2 to 14.8 seconds after they were sent.

## What the contract checks

```text
validators' signatures -> transactions of ledger M -> header M-1 -> ... -> header N -> results of N -> the burn
```

1. Two different known validators signed the same ledger as final.
2. That ledger names the header before it, and so on, back to the burn's ledger. Validators never sign ledger N's results directly. Stopping at N would accept made-up results.
3. The results match that header, and the transaction at the given place is a successful contract call.
4. What the call left behind contains exactly the event the Stellar rail emits for this message.

Results are read from the first byte, in order, and never searched. The sender of an ordinary path payment can choose bytes in Stellar's results that look like a contract call, so a verifier that searches can be fooled. There is a test for that.

There is no ZK proof yet. For a few validators, checking the signatures directly is simpler, and there is no prover to trust or run.

## Where the evidence comes from

- **The ledgers** come from any Stellar RPC provider's `getLedgers`, seconds after they close. That feed has a place for the validators' votes, but it was empty at both providers we asked.
- **The votes** come from the validators. The prover joins the testnet network as an ordinary peer that only listens, and hears each final vote as the ledger closes.
- **The archives** hold the same votes, about five minutes apart. The prover turns to them when nothing was heard within a minute.

None of these is trusted. A wrong ledger or a forged vote makes a proof the contract refuses. If the validators stop accepting such peers, or move to a newer peer protocol, confirmation falls back to minutes.

## What you still trust

- **Stellar's testnet validators.** There are three, and the Stellar Development Foundation runs all of them. Mainnet has far more, run by many organisations, and would need a verifier that counts organisations. This one does not.
- **The owner's list of validators.** Stellar keeps no such list on the ledger, so somebody chooses it. Changing it takes the same waiting period as changing signers.
- **The other direction.** Monad to Stellar still relies on the signers. The Stellar contract does limit it to what left Stellar. We found no public source for the validator certificates a Stellar contract would need.
- **The signature library.** [`vendor/scl`](../../contracts/rail-evm/vendor/scl/README.md) is experimental, by its authors' own words.

A new Stellar protocol version stops the proof lane until a new verifier is deployed, because the record layouts may have changed.

This is not the first light client of Stellar. [Externalize](https://github.com/Externalize-Labs/externalize) and [ipsa](https://github.com/lfdt-ibc/ibc/issues/1596) came earlier, and the ledger N+1 trap is described in Externalize's trust model.

## What comes next

**A ZK prover, for mainnet.** It is not built. Checking every signature directly is fine for three validators and costs more with each one added. A ZK proof would let Monad check one short proof instead. It would not be faster: the validators' signatures are still needed first, and making the proof takes time.

## Try it

```sh
pnpm --filter @sik/rail run signers                 # in another terminal, for the fast lane
pnpm --filter @sik/rail run transfer to-evm 20
pnpm --filter @sik/rail run prove HASH_OF_THE_BURN   # needs no signer; waits for the archives if it was not listening
```

The keys of this copy are not in the repository; `deploy` makes your own. The tests need no keys and run on a real burn and its real signatures: `cd contracts/rail-evm && forge test`.
