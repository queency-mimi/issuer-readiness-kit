// SPDX-License-Identifier: Apache-2.0
// The same evidence as the archives in proof.ts, without the wait of up to five minutes for them:
//   the ledgers come from any RPC provider's getLedgers, seconds after they close, but without the validators' votes;
//   the votes come from the validators, over the peer protocol they use among themselves.
// We join as an ordinary peer that only listens. Nothing here is trusted: each vote's own signature is checked, each
// ledger is checked against its hashes, and the contract checks all of it again.
import { createHmac, createPublicKey, diffieHellman, generateKeyPairSync, randomBytes, sign, type KeyObject } from "node:crypto";
import { connect, type Socket } from "node:net";
import { xdr } from "@stellar/stellar-sdk";
import { isExternalize, sha256, type Ledger, type Trust, type VoteBytes } from "./proof.ts";

export const TESTNET_PEERS = [1, 2, 3].map((n) => `core-testnet${n}.stellar.org:11625`);

// Stellar-overlay.x. A peer with another protocol version is turned away, and the archives still work then.
const OVERLAY_VERSION = 43;
const OVERLAY_MIN = 41;
const MSG = { error: 0, auth: 2, transaction: 8, scp: 11, getScpState: 12, hello: 13, floodAdvert: 18, floodDemand: 19, sendMore: 20 } as const;
const FLOODED: number[] = [MSG.transaction, MSG.scp, MSG.floodAdvert, MSG.floodDemand];
const ENVELOPE_TYPE_AUTH = 3;
const FLOW_CONTROL_IN_BYTES = 200;
const WINDOW = { messages: 500, bytes: 3_000_000 };
const LONGEST = 32 << 20;
const KEEP = 256; // ledgers

const u32 = (n: number): Buffer => {
  const b = Buffer.alloc(4);
  b.writeUInt32BE(n);
  return b;
};
const u64 = (n: bigint): Buffer => {
  const b = Buffer.alloc(8);
  b.writeBigUInt64BE(n);
  return b;
};
const padded = (n: number): number => Math.ceil(n / 4) * 4;
const opaque = (b: Buffer): Buffer => Buffer.concat([u32(b.length), b, Buffer.alloc(padded(b.length) - b.length)]);
const hmac = (key: Buffer, ...parts: Buffer[]): Buffer => parts.reduce((h, p) => h.update(p), createHmac("sha256", key)).digest();
const rawKey = (k: KeyObject): Buffer => k.export({ format: "der", type: "spki" }).subarray(-32);
const x25519 = (raw: Buffer): KeyObject => createPublicKey({ key: Buffer.concat([Buffer.from("302a300506032b656e032100", "hex"), raw]), format: "der", type: "spki" });

/** One connection. `heard` gets every consensus message as it arrived, unchecked. */
export function joinPeer(address: string, networkId: Uint8Array, heard: (envelope: Buffer) => void, closed: (why: string) => void): Socket {
  const [host, port] = address.split(":") as [string, string];
  const net = Buffer.from(networkId);
  const identity = generateKeyPairSync("ed25519"); // new each time; it stands for nobody
  const session = generateKeyPairSync("x25519");
  const nonce = randomBytes(32);
  const socket = connect(Number(port), host);
  let why = "closed";
  let key: Buffer | null = null;
  let sequence = 0n;
  let buffer = Buffer.alloc(0);
  let read = { messages: 0, bytes: 0 };

  const send = (...parts: Buffer[]) => {
    const message = Buffer.concat(parts);
    const n = u64(key ? sequence++ : 0n);
    const body = Buffer.concat([u32(0), n, message, key ? hmac(key, n, message) : Buffer.alloc(32)]);
    socket.write(Buffer.concat([u32((body.length | 0x80000000) >>> 0), body]));
  };
  const receive = (m: Buffer) => {
    const type = m.readUInt32BE(0);
    if (type === MSG.error) {
      why = `refused with code ${m.readUInt32BE(4)}`;
    } else if (type === MSG.hello && !key) {
      const version = padded(m.readUInt32BE(48));
      const theirs = m.subarray(52 + version + 4 + 36).subarray(0, 32); // after the port and the peer's own key
      const shared = hmac(Buffer.alloc(32), diffieHellman({ privateKey: session.privateKey, publicKey: x25519(theirs) }), rawKey(session.publicKey), theirs);
      key = hmac(shared, Buffer.from([0]), nonce, m.subarray(-32), Buffer.from([1]));
      send(u32(MSG.auth), u32(FLOW_CONTROL_IN_BYTES));
    } else if (type === MSG.auth) {
      send(u32(MSG.sendMore), u32(WINDOW.messages), u32(WINDOW.bytes));
      send(u32(MSG.getScpState), u32(0));
    } else if (type === MSG.scp) {
      heard(m.subarray(4));
    }
    if (!FLOODED.includes(type)) return;
    read = { messages: read.messages + 1, bytes: read.bytes + m.length };
    if (read.messages < 40) return;
    send(u32(MSG.sendMore), u32(read.messages), u32(read.bytes));
    read = { messages: 0, bytes: 0 };
  };

  socket.setTimeout(30_000, () => socket.destroy(new Error("silent for 30 seconds")));
  socket.on("connect", () => {
    const expires = u64(BigInt(Math.floor(Date.now() / 1000) + 3_600));
    const mine = rawKey(session.publicKey);
    const signature = sign(null, sha256(net, u32(ENVELOPE_TYPE_AUTH), expires, mine), identity.privateKey);
    send(u32(MSG.hello), u32(0), u32(OVERLAY_VERSION), u32(OVERLAY_MIN), net, opaque(Buffer.from("listener")), u32(11625), u32(0), rawKey(identity.publicKey), mine, expires, opaque(signature), nonce);
  });
  socket.on("data", (d) => {
    buffer = Buffer.concat([buffer, d]);
    try {
      while (buffer.length >= 4) {
        const length = buffer.readUInt32BE(0) & 0x7fffffff;
        if (length > LONGEST || length < 48) throw new Error("a message of an impossible size");
        if (buffer.length < 4 + length) return;
        const message = buffer.subarray(16, 4 + length - 32); // after version and sequence, before the MAC
        buffer = buffer.subarray(4 + length);
        receive(message);
      }
    } catch (e) {
      socket.destroy(e as Error);
    }
  });
  socket.on("error", (e) => (why = e.message));
  socket.on("close", () => closed(why));
  return socket;
}

export interface Votes {
  /** The final votes heard for a ledger, at most one per validator, each with a good signature. */
  of(ledger: number): VoteBytes[];
  close(): void;
}

/** Stays connected to the validators and remembers their final votes for the last few hundred ledgers. */
export function hearVotes(peers: string[], trust: Trust, log: (line: string) => void = () => {}): Votes {
  const heard = new Map<number, Map<string, VoteBytes>>();
  const sockets = new Set<Socket>();
  let open = true;
  let newest = 0;
  const join = (peer: string, wait: number) => {
    if (!open) return;
    const since = Date.now();
    const socket = joinPeer(
      peer,
      trust.networkId,
      (envelope) => {
        const vote = { node: Buffer.from(envelope.subarray(4, 36)), statement: Buffer.from(envelope.subarray(36, -68)), signature: Buffer.from(envelope.subarray(-64)) };
        const ledger = Number(vote.statement.readBigUInt64BE(0));
        const node = vote.node.toString("hex");
        if (heard.get(ledger)?.has(node) || !isExternalize(trust, vote)) return;
        if (!heard.has(ledger)) heard.set(ledger, new Map());
        heard.get(ledger)!.set(node, vote);
        if (ledger <= newest) return;
        newest = ledger;
        for (const old of heard.keys()) if (old < newest - KEEP) heard.delete(old);
      },
      (why) => {
        sockets.delete(socket);
        if (!open) return;
        log(`${peer.split(".")[0]}: ${why}; joining again`);
        const next = Date.now() - since > 60_000 ? 5_000 : Math.min(wait * 2, 60_000);
        setTimeout(join, next, peer, next).unref();
      },
    );
    sockets.add(socket);
  };
  for (const p of peers) join(p, 2_500);
  return {
    of: (ledger) => [...(heard.get(ledger)?.values() ?? [])],
    close() {
      open = false;
      for (const s of sockets) s.destroy();
    },
  };
}

/** A ledger as getLedgers gives it (`metadataXdr`), with votes from elsewhere. */
export function ledgerFromMeta(meta: Uint8Array, votes: VoteBytes[]): Ledger {
  const m = xdr.LedgerCloseMeta.fromXdr(meta) as unknown as { type: string } & Record<"v1" | "v2", { ledgerHeader: { header: xdr.LedgerHeader }; txSet: xdr.GeneralizedTransactionSet; txProcessing: { result: xdr.TransactionResultPair }[] }>;
  const body = m.v2 ?? m.v1;
  if (!body) throw new Error(`a ledger in an unknown form: ${m.type}`);
  const { header } = body.ledgerHeader;
  const results = Buffer.concat([u32(body.txProcessing.length), ...body.txProcessing.map((t) => t.result.toXdr())]);
  if (!sha256(results).equals(Buffer.from(header.txSetResultHash.toXdr()))) throw new Error(`the results of ledger ${header.ledgerSeq} do not match its header`);
  return { header: Buffer.from(header.toXdr()), txSet: Buffer.from(body.txSet.toXdr()), results, votes };
}
