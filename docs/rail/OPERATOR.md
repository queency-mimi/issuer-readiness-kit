# Run one of the three signers

The bridge moves a token only when two of its three signers each find the burn themselves. Today one person runs all three. This page is for someone else who is willing to run one.

**Testnet only, unaudited.** The tokens have no value. You need no wallet and no coins, and you never pay a fee: a signer only reads both chains and signs.

## What you do

You need Node 24, pnpm and a machine that stays on.

```sh
git clone https://github.com/queency-mimi/issuer-readiness-kit && cd issuer-readiness-kit
pnpm install
OPERATOR="Your name" PUBLIC_URL=https://signer.example.org pnpm signer
```

It makes a key on your machine, starts listening on `127.0.0.1:7104`, and writes `signer-card.json`. Send that file to the bridge's owner. It holds your name, your signer's address, its URL and a signature proving you hold the key.

**Never send the `key` file, to anyone, including the owner.** If someone else has it, your signer is no longer independent. If you lose it, the owner has to replace your signer.

`PUBLIC_URL` must reach your machine from the internet. Put an HTTPS proxy or tunnel in front of port 7104. It is part of what you sign, so a new URL needs a new card.

| Setting | Default | Use |
|---|---|---|
| `RAIL_STELLAR_RPCS` | two public providers | Comma-separated. **Use your own.** All must agree before you sign |
| `RAIL_EVM_RPCS` | public providers | The first two are used, and both must agree |
| `SIGNER_DIR` | `.cache/rail/operator` | Where the key and the card are kept |
| `PORT`, `HOST` | `7104`, `127.0.0.1` | Where it listens |

Signers that share providers can be fooled together, so your own providers matter as much as your own key. If all three signers keep the defaults, one slow provider also delays every transfer.

## What your signer accepts

One question: `GET /attest/{stellar|evm}/{number}`, "did this burn happen?". It looks the burn up, checks every field against the public deployment record, and signs or refuses. It cannot be given something to sign. Each burn is looked up once and only eight lookups run at a time.

## What the owner does

```sh
pnpm --filter @sik/rail run rotate check   a.json b.json c.json
pnpm --filter @sik/rail run rotate propose a.json b.json c.json
pnpm --filter @sik/rail run rotate apply                          # after the waiting period, one hour here
```

`check` writes nothing. It proves each signer holds its key, asks each about a real burn on both chains, and warns if one operator would hold enough signers to approve a transfer alone. `apply` checks again first. If it is cut short between the two chains, run it again. `rotate cancel` stops a proposed change.

## What this does not fix

- **The names on the cards are claims.** Nothing here can prove that two operators are different people.
- **The owner can still replace the signers** after the waiting period, and today one person holds the owner and guardian keys. Independent signers stop a thief who takes one operator's machine. They do not stop the owner.
