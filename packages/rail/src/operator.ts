// SPDX-License-Identifier: Apache-2.0
// What an outside operator hands to the owner: an address, where to reach the signer, and proof of holding the key.
// Never the key. The owner checks the card before proposing it: a wrong address in the signer set cannot sign, and
// two of those would stop every transfer.
import { isAddress, recoverAddress, recoverMessageAddress, type Address, type Hex } from "viem";
import { privateKeyToAccount } from "viem/accounts";
import type { Ask } from "./collect.ts";
import type { Deployment, Side } from "./deployment.ts";
import { digest } from "./message.ts";
import { checkMessage } from "./signer.ts";

export interface SignerCard {
  schema: "irk.rail-signer/1";
  /** Who runs it, in their own words. Shown to people, trusted by nothing. */
  operator: string;
  address: Address;
  url: string;
  proof: Hex;
}

/** Signed with the EIP-191 prefix, so it can never double as an approval of a transfer. */
const statement = (d: Deployment, operator: string, url: string): string =>
  ["I hold this signer key for the Issuer Readiness Kit rail.", `Stellar rail: ${d.stellar.rail}`, `EVM rail: ${d.evm.rail.toLowerCase()} on chain ${d.evm.chainId}`, `Operator: ${operator}`, `URL: ${url}`].join("\n");

export async function makeCard(key: Hex, d: Deployment, operator: string, url: string): Promise<SignerCard> {
  const account = privateKeyToAccount(key);
  return { schema: "irk.rail-signer/1", operator, address: account.address, url, proof: await account.signMessage({ message: statement(d, operator, url) }) };
}

export async function checkCard(c: SignerCard, d: Deployment): Promise<void> {
  if (c.schema !== "irk.rail-signer/1" || !isAddress(c.address)) throw new Error("not a signer card");
  if (!/^https?:$/.test(new URL(c.url).protocol)) throw new Error(`${c.operator}: the URL must be http or https`);
  const by = await recoverMessageAddress({ message: statement(d, c.operator, c.url), signature: c.proof });
  if (by.toLowerCase() !== c.address.toLowerCase()) throw new Error(`${c.operator}: the proof was not made by ${c.address} for this rail`);
}

/**
 * Asks a signer about a burn that really happened on each chain and checks the answer completely. No answer is asked
 * for again, as in a real transfer, because public providers are slow at times. A wrong answer fails at once.
 */
export async function rehearse(ask: Ask, address: Address, d: Deployment, burns: Record<Side, bigint>, tries = 6, waitMs = 1_000): Promise<void> {
  for (const side of ["stellar", "evm"] as const) {
    let a: Awaited<ReturnType<Ask>> = null;
    let why = "it says the burn is not there";
    for (let i = 0; i < tries && !a; i++) {
      if (i > 0) await new Promise((r) => setTimeout(r, waitMs));
      a = await ask(side, burns[side]).catch((e: Error) => ((why = e.message), null));
    }
    if (!a) throw new Error(`${address} gave no answer about ${side} burn ${burns[side]}, which is final: ${why}`);
    checkMessage(d, side, burns[side], a.message);
    const by = await recoverAddress({ hash: digest(a.message), signature: a.signature });
    if (by.toLowerCase() !== address.toLowerCase()) throw new Error(`the signer at this URL is ${by}, not ${address}`);
  }
}

/** The most signers any one operator holds, compared with the threshold. Names are claims; this is a reminder, not a proof. */
export function control(cards: readonly Pick<SignerCard, "operator">[], threshold: number): { alone: string | null; most: number } {
  const count = new Map<string, number>();
  for (const { operator } of cards) count.set(operator.trim().toLowerCase(), (count.get(operator.trim().toLowerCase()) ?? 0) + 1);
  const [name, most] = [...count].sort((a, b) => b[1] - a[1])[0] ?? ["", 0];
  return { alone: most >= threshold ? name : null, most };
}
