// SPDX-License-Identifier: Apache-2.0
// Argument encoding for the Stellar rail contract.
import { nativeToScVal, xdr } from "@stellar/stellar-sdk";
import type { Hex } from "viem";

export const bytesVal = (hex: Hex): xdr.ScVal => nativeToScVal(Buffer.from(hex.slice(2), "hex"), { type: "bytes" });

/** 65-byte `r || s || v` signatures as the contract's `Vec<Signature>`. */
export function signaturesVal(signatures: readonly Hex[]): xdr.ScVal {
  return xdr.ScVal.scvVec(
    signatures.map((s) => {
      if (!/^0x[0-9a-f]{130}$/.test(s)) throw new Error("a signature must be 65 bytes");
      const v = Number(`0x${s.slice(130)}`);
      if (v !== 27 && v !== 28) throw new Error("unexpected recovery id");
      return nativeToScVal({ recovery_id: v - 27, rs: Buffer.from(s.slice(2, 130), "hex") }, { type: { recovery_id: ["symbol", "u32"], rs: ["symbol", "bytes"] } });
    }),
  );
}

export interface RailConfig {
  signers: readonly Hex[];
  threshold: number;
  cap: bigint;
  window: bigint;
}

export function configVal(c: RailConfig): xdr.ScVal {
  const field = (name: string, val: xdr.ScVal) => new xdr.ScMapEntry({ key: xdr.ScVal.scvSymbol(name), val });
  return xdr.ScVal.scvMap([
    field("cap", nativeToScVal(c.cap, { type: "i128" })),
    field("signers", xdr.ScVal.scvVec(c.signers.map(bytesVal))),
    field("threshold", nativeToScVal(c.threshold, { type: "u32" })),
    field("window", nativeToScVal(c.window, { type: "u64" })),
  ]);
}
