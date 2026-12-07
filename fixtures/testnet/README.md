# Testnet demo token

> Part of the [Issuer Readiness Kit](../../README.md). Run the commands from the repository root.

All five checks are meant to run against one token. It is a SEP-57 token (OpenZeppelin `stellar-tokens` 0.7.1) with 0 decimals and a deliberately minimal identity and compliance registry, recorded in [`fixtures/testnet/demo-token.json`](demo-token.json): holders, one frozen address, one never-verified account.

```sh
pnpm demo-token:deploy --force   # new keys and contracts, e.g. after a testnet reset
```

Keys are generated at run time and kept only in the git-ignored `.cache/`. Demo only: not audited, not for value.

```sh
bash scripts/token-invariants/live-demo.sh   # SEP-41 and SEP-57 invariants against the deployed token
```

```sh
pnpm demo-token:controls   # maker-checker approvals, adapter plans, override behaviour; undoes every change
```

The record date: who held the token at 20:00 New York time on 2026-12-02, 900 + 600 + 250 adding up to the token's own supply of 1750, reconciled against a (synthetic) cash credit with no breaks. Recorded, with the commands to reproduce it, in [`fixtures/testnet/record-date/`](record-date/README.md).

Recorded 2026-12-03 in [`fixtures/testnet/controls/`](controls/README.md): freeze, forced transfer and unfreeze approved by three people and executed, with the audit log; the DTC adapter's own plans submitted; and one thing to know: on this token the forced transfer also works **to an unverified address**, so that rule has to be enforced before the call.

Last recorded invariant run ([report](token-invariants-run.json)): 36 pass, 1 fail, 9 not checked, each with its reason. The failure is real: OpenZeppelin 0.7.1 drops the muxed id from the transfer event (IV-S41-21).
