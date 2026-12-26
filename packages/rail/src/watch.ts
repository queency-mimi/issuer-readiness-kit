// SPDX-License-Identifier: Apache-2.0
// Watches both chains and says when a mint has no burn behind it. Two independent checks:
//   1. every mint seen must match the burn recorded on the other chain, byte for byte;
//   2. the EVM supply must never exceed what left Stellar and has not come back.
// The second also catches a mint the first did not see. It holds at every moment, because Stellar counts
// an outbound transfer before the EVM chain mints it, and a return only after the EVM chain burned it.
import type { Hex } from "viem";
import type { Side } from "./deployment.ts";

export interface Mint {
  /** The chain it was minted on. */
  on: Side;
  nonce: bigint;
  digest: Hex;
}

export interface View {
  evmSupply(): Promise<bigint>;
  outstanding(): Promise<bigint>;
  /** Mints since the last call. Repeats are fine. */
  newMints(): Promise<Mint[]>;
  /** Digest of a burn recorded on `side`, or null when this source does not have it. */
  burnDigest(side: Side, nonce: bigint): Promise<Hex | null>;
}

const other = (s: Side): Side => (s === "stellar" ? "evm" : "stellar");

export interface Watch {
  /** One round. Returns what is wrong, or null. Throws when a source does not answer. */
  check(): Promise<string | null>;
}

/**
 * `patience` is how many rounds in a row a missing burn or a supply gap must last before it counts. One
 * provider being a few seconds behind the other looks the same as theft for that long. A burn that exists
 * with other contents counts at once.
 */
export function makeWatch(view: View, patience = 3): Watch {
  const unmatched = new Map<string, { mint: Mint; misses: number }>();
  const matched = new Set<string>();
  let gaps = 0;
  return {
    async check() {
      for (const mint of await view.newMints()) {
        const id = `${mint.on}:${mint.nonce}:${mint.digest}`;
        if (!matched.has(id) && !unmatched.has(id)) unmatched.set(id, { mint, misses: 0 });
      }
      for (const [id, entry] of unmatched) {
        const { on, nonce, digest } = entry.mint;
        const burn = await view.burnDigest(other(on), nonce);
        if (burn === digest) {
          unmatched.delete(id);
          matched.add(id);
        } else if (burn !== null) {
          return `mint ${nonce} on ${on} differs from the burn recorded on ${other(on)}`;
        } else if (++entry.misses >= patience) {
          return `mint ${nonce} on ${on} has no burn on ${other(on)}`;
        }
      }
      // Supply is read on both sides of `outstanding`, so a return that completes in between is not a gap.
      const before = await view.evmSupply();
      const outstanding = await view.outstanding();
      const after = await view.evmSupply();
      const supply = before < after ? before : after;
      gaps = supply > outstanding ? gaps + 1 : 0;
      return gaps >= patience ? `EVM supply ${supply} is more than the ${outstanding} that left Stellar` : null;
    },
  };
}
