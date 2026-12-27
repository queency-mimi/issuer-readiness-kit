// SPDX-License-Identifier: Apache-2.0
// One signer. It is asked "did burn N happen?", never "please sign this". It looks the burn up in its
// own sources, checks every field against what it pinned at start, and signs only what the chain recorded.
import { createServer, type Server } from "node:http";
import type { Address, Hex } from "viem";
import { privateKeyToAccount } from "viem/accounts";
import type { ReadBurn } from "./chains.ts";
import { route, type Deployment, type Side } from "./deployment.ts";
import { decode, describeAddress, digest, encode, KIND } from "./message.ts";

export interface Attestation {
  signer: Address;
  message: Hex;
  signature: Hex;
}

/** The burn is not final or not there yet. Asking again later is fine. */
export class NotYet extends Error {}
/** Something is wrong. Nothing gets signed, and a person should look. */
export class Refused extends Error {}

/** Throws `Refused` unless `bytes` is exactly the burn this deployment would have recorded for `nonce`. */
export function checkMessage(d: Deployment, source: Side, nonce: bigint, bytes: Hex): void {
  let m;
  try {
    m = decode(bytes);
  } catch (e) {
    throw new Refused((e as Error).message);
  }
  if (encode(m) !== bytes) throw new Refused("message does not re-encode to the same bytes");
  for (const [field, expected] of Object.entries(route(d, source))) {
    if (m[field as keyof typeof m] !== expected) throw new Refused(`${field} is not the one this signer trusts`);
  }
  if (m.nonce !== nonce) throw new Refused("the source returned another burn");
  if (m.amount <= 0n || m.amount > 2n ** 63n - 1n) throw new Refused("amount out of range");
  const toStellar = source === "evm";
  if ((m.recipientKind === KIND.evm) === toStellar) throw new Refused("recipient is on the wrong chain");
  if ((m.senderKind === KIND.evm) !== toStellar) throw new Refused("sender is on the wrong chain");
  try {
    describeAddress(m.senderKind, m.sender);
    describeAddress(m.recipientKind, m.recipient);
  } catch (e) {
    throw new Refused((e as Error).message);
  }
}

export interface SignerOptions {
  key: Hex;
  deployment: Deployment;
  /** Every source for a chain must answer, and all answers must match. A missing source is never skipped. */
  sources: Record<Side, ReadBurn[]>;
}

export function makeSigner({ key, deployment, sources }: SignerOptions) {
  const account = privateKeyToAccount(key);
  for (const side of ["stellar", "evm"] as const) {
    if (sources[side].length === 0) throw new Error(`no ${side} source configured`);
  }
  return {
    address: account.address,
    async attest(source: Side, nonce: bigint): Promise<Attestation> {
      const answers = await Promise.all(sources[source].map((read) => read(nonce)));
      if (answers.some((a) => a === null)) throw new NotYet(`burn ${nonce} is not final in every source`);
      const message = answers[0]!;
      if (answers.some((a) => a !== message)) throw new Refused("sources disagree about this burn");
      checkMessage(deployment, source, nonce, message);
      return { signer: account.address, message, signature: await account.sign({ hash: digest(message) }) };
    },
  };
}

export type Signer = ReturnType<typeof makeSigner>;

const MAX_BUSY = 8;

/**
 * `GET /attest/{stellar|evm}/{nonce}`. The caller chooses which burn to ask about and nothing else. A signed burn never
 * changes, so its answer is kept, and only a few lookups run at once: a stranger cannot use up the operator's providers.
 */
export function serve(signer: Signer, port: number, log: (line: string) => void = console.log, host = "127.0.0.1"): Server {
  const signed = new Map<string, Attestation>();
  let busy = 0;
  const server = createServer(async (req, res) => {
    const reply = (status: number, body: unknown) => {
      res.writeHead(status, { "content-type": "application/json" });
      res.end(JSON.stringify(body));
    };
    const match = /^\/attest\/(stellar|evm)\/(\d{1,20})$/.exec(req.url ?? "");
    if (req.method !== "GET" || !match || BigInt(match[2]!) >= 2n ** 64n) return reply(404, { error: "GET /attest/{stellar|evm}/{nonce}" });
    const id = `${match[1]}/${BigInt(match[2]!)}`;
    const known = signed.get(id);
    if (known) return reply(200, known);
    if (busy >= MAX_BUSY) return reply(429, { error: "busy, ask again" });
    busy++;
    try {
      const answer = await signer.attest(match[1] as Side, BigInt(match[2]!));
      if (signed.size >= 1_000) signed.delete(signed.keys().next().value!);
      signed.set(id, answer);
      reply(200, answer);
    } catch (e) {
      if (e instanceof NotYet) return reply(425, { error: e.message });
      if (e instanceof Refused) {
        log(`REFUSED ${match[1]} burn ${match[2]}: ${e.message}`);
        return reply(409, { error: e.message });
      }
      log(`source error on ${match[1]} burn ${match[2]}: ${(e as Error).message}`);
      reply(503, { error: "a source did not answer; nothing was signed" });
    } finally {
      busy--;
    }
  });
  server.listen(port, host);
  return server;
}
