// SPDX-License-Identifier: Apache-2.0
// What a signer pins before it starts. Nothing here is ever read from a request or from the message being checked.
import { hash } from "@stellar/stellar-sdk";
import type { Address, Hex } from "viem";
import { chainWord, evmWord, stellarParts, type Message } from "./message.ts";

export interface Deployment {
  stellar: { passphrase: string; rail: string; token: string };
  evm: { chainId: number; rail: Address; token: Address };
}

export type Side = "stellar" | "evm";

export const stellarNetwork = (passphrase: string): Hex => `0x${Buffer.from(hash(Buffer.from(passphrase))).toString("hex")}`;

/** The six fields that are the same for every transfer in one direction. */
export function route(d: Deployment, source: Side): Pick<Message, "sourceNetwork" | "destNetwork" | "sourceRail" | "destRail" | "burnToken" | "mintToken"> {
  const s = { network: stellarNetwork(d.stellar.passphrase), rail: stellarParts(d.stellar.rail).raw, token: stellarParts(d.stellar.token).raw };
  const e = { network: chainWord(d.evm.chainId), rail: evmWord(d.evm.rail), token: evmWord(d.evm.token) };
  const [from, to] = source === "stellar" ? [s, e] : [e, s];
  return { sourceNetwork: from.network, destNetwork: to.network, sourceRail: from.rail, destRail: to.rail, burnToken: from.token, mintToken: to.token };
}
