// SPDX-License-Identifier: Apache-2.0
// Writes fixtures/rail/vectors.json. The bytes are assembled here by hand, not with src/message.ts,
// so the three implementations are each compared with something they did not produce.
import { writeFileSync } from "node:fs";
import { keccak256, type Hex } from "viem";

const word = (byte: string): string => byte.repeat(32);
const evm = (byte: string): string => "00".repeat(12) + byte.repeat(20);

const vectors = [
  {
    name: "stellar account to evm",
    sourceNetwork: word("a1"), destNetwork: "00".repeat(30) + "279f", sourceRail: word("a2"), destRail: evm("b1"),
    nonce: "0000000000000000", burnToken: word("a3"), mintToken: evm("b2"), amount: "0000000000000000000000000098967f",
    senderKind: "00", sender: word("a4"), recipientKind: "02", recipient: evm("b3"),
  },
  {
    name: "evm to stellar contract, largest numbers",
    sourceNetwork: "00".repeat(30) + "279f", destNetwork: word("a1"), sourceRail: evm("b1"), destRail: word("a2"),
    nonce: "ffffffffffffffff", burnToken: evm("b2"), mintToken: word("a3"), amount: "ffffffffffffffffffffffffffffffff",
    senderKind: "02", sender: evm("b3"), recipientKind: "01", recipient: word("a5"),
  },
].map(({ name, ...f }) => {
  const bytes: Hex = `0x49524b4d00000001${Object.values(f).join("")}`;
  return {
    name,
    fields: {
      ...Object.fromEntries(Object.entries(f).map(([k, v]) => [k, `0x${v}`])),
      nonce: BigInt(`0x${f.nonce}`).toString(), amount: BigInt(`0x${f.amount}`).toString(),
      senderKind: Number(f.senderKind), recipientKind: Number(f.recipientKind),
    },
    bytes,
    digest: keccak256(bytes),
  };
});

writeFileSync(new URL("../../../fixtures/rail/vectors.json", import.meta.url), `${JSON.stringify(vectors, null, 2)}\n`);
