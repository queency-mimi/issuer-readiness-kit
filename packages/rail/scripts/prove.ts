// SPDX-License-Identifier: Apache-2.0
// Proves burns by hand. `pnpm demo` does it for every burn on its own.
//   prove.ts HASH...     the Stellar transactions of the burns
// Validators publish their signatures every 64 ledgers, about five minutes, so a fresh burn has to wait for them.
import { makeProver } from "./prover.ts";

const prover = makeProver();
for (const hash of process.argv.slice(2)) {
  const b = await prover.find(hash);
  if (await prover.isProven(b.nonce)) {
    console.log(`burn ${b.nonce}  already proven`);
    continue;
  }
  let p = await prover.prove(b);
  if (!p) console.log(`burn ${b.nonce}  in ledger ${b.place.ledger}; waiting for the validators to publish`);
  while (!p) {
    await new Promise((r) => setTimeout(r, 10_000));
    p = await prover.prove(b);
  }
  console.log(`burn ${b.nonce}  proven${p.minted ? " and minted with no signer" : ", as the signers said"}  ${p.tx}
         validators ${p.validators.join(" + ")}, ${Math.round(p.bytes / 1024)} KB, ${p.gas} gas, ${Math.round(Date.now() / 1000 - b.at)} s after the burn`);
}
