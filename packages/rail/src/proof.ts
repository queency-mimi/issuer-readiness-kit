// SPDX-License-Identifier: Apache-2.0
// Proves a Stellar burn with the signatures of Stellar's own validators, so nobody has to trust the rail's signers.
//
//   validators sign  ->  transaction set of ledger M  ->  header M-1  ->  ...  ->  header N  ->  results of N  ->  burn
//
// Validators never sign the header of ledger N itself. It is only confirmed by a later ledger, whose transaction set
// names the header before it. A verifier that stops at ledger N can be shown false results.
// Everything here comes from the validators' public archives, or live from live.ts, and is untrusted: the contract
// checks all of it again.
import { createHash, createPublicKey, verify as verifySignature } from "node:crypto";
import { gunzipSync } from "node:zlib";
import { StrKey, xdr } from "@stellar/stellar-sdk";
import { bytesToHex, encodeAbiParameters, parseAbiParameters, type Hex } from "viem";

export interface Vote {
  /** Position of the validator in the verifier's list. */
  validator: bigint;
  /** The signed SCP statement, after the validator's own key. */
  statement: Hex;
  r: Hex;
  s: Hex;
}

export interface BurnProof {
  votes: Vote[];
  /** Transaction set of the ledger the votes are for. */
  txSet: Hex;
  /** Headers from the one that `txSet` names, back to the burn's ledger. */
  headers: Hex[];
  /** Every transaction result of the burn's ledger. */
  results: Hex;
  /** Which of those results is the burn's transaction. */
  resultIndex: bigint;
  /** What that transaction left behind. */
  outcome: Hex;
  /** Which of its events is the burn. */
  eventIndex: bigint;
}

/** Where a burn is: its ledger, what its transaction left behind, and which event it is. */
export interface BurnPlace {
  ledger: number;
  outcome: Uint8Array;
  eventIndex: number;
}

export interface Trust {
  networkId: Uint8Array;
  /** Raw ed25519 keys of the validators, in the verifier's order. */
  validators: Uint8Array[];
  threshold: number;
}

/** From stellar-core/docs/stellar-core_testnet.cfg. All three are run by the Stellar Development Foundation. */
export const TESTNET_VALIDATORS = [
  "GDKXE2OZMJIPOSLNA6N6F2BVCI3O777I2OOC4BV7VOYUEHYX7RTRYA7Y",
  "GCUCJTIYXSOXKBSNFGNFWW5MUQ54HKRPGJUTQFJ5RQXZXNOLNXYDHRAP",
  "GC2V2EFSXN6SQTWVYA5EPJPBWWIMSD2XQNKUOHGEKB535AQE2I6IXV2Z",
];
export const testnetTrust = (passphrase: string): Trust => ({
  networkId: sha256(Buffer.from(passphrase)),
  validators: TESTNET_VALIDATORS.map((g) => Uint8Array.from(StrKey.decodeEd25519PublicKey(g))),
  threshold: 2,
});

export const sha256 = (...parts: Uint8Array[]): Buffer => parts.reduce((h, p) => h.update(p), createHash("sha256")).digest();
const u32 = (n: number): Buffer => {
  const b = Buffer.alloc(4);
  b.writeUInt32BE(n);
  return b;
};

/** What a contract call left behind: its return value, then its events, exactly as Stellar hashes them. */
export const outcomeBytes = (returnValue: Uint8Array, events: Uint8Array[]): Buffer => Buffer.concat([returnValue, u32(events.length), ...events]);

/** One ledger as the archive holds it, cut into the exact bytes that get hashed. */
export interface Ledger {
  header: Buffer;
  txSet: Buffer;
  results: Buffer;
  votes: VoteBytes[];
}

/** One validator's signed SCP statement. */
export interface VoteBytes {
  node: Buffer;
  statement: Buffer;
  signature: Buffer;
}

const records = (b: Buffer): Buffer[] => {
  const out: Buffer[] = [];
  for (let i = 0; i < b.length; ) {
    const n = b.readUInt32BE(i) & 0x7fffffff;
    out.push(b.subarray(i + 4, i + 4 + n));
    i += 4 + n;
  }
  return out;
};

/** Archives are written every 64 ledgers. */
export const checkpointOf = (ledger: number): number => (Math.floor(ledger / 64) + 1) * 64 - 1;

/** Null while the archive has not published that checkpoint yet. */
export async function readCheckpoint(archive: string, checkpoint: number, fetchImpl: typeof fetch = fetch): Promise<Map<number, Ledger> | null> {
  const h = checkpoint.toString(16).padStart(8, "0");
  const files = await Promise.all(
    ["ledger", "transactions", "results", "scp"].map(async (kind) => {
      const r = await fetchImpl(`${archive}/${kind}/${h.slice(0, 2)}/${h.slice(2, 4)}/${h.slice(4, 6)}/${kind}-${h}.xdr.gz`, { signal: AbortSignal.timeout(20_000) });
      if (r.status === 404) return null;
      if (!r.ok) throw new Error(`the archive answered ${r.status}`);
      return records(gunzipSync(Buffer.from(await r.arrayBuffer()), { maxOutputLength: 256 << 20 }));
    }),
  );
  if (files.some((f) => f === null)) return null;
  const [ledgers, transactions, results, scp] = files as Buffer[][];
  const out = new Map<number, Ledger>();
  for (const r of ledgers!) {
    // hash, header, ext
    const seq = xdr.LedgerHeaderHistoryEntry.fromXdr(r).header.ledgerSeq;
    out.set(seq, { header: r.subarray(32, -4), txSet: Buffer.alloc(0), results: Buffer.alloc(0), votes: [] });
  }
  // sequence, an empty old-style set (32 + 4), ext 1, then the set
  for (const r of transactions!) if (r.readUInt32BE(40) === 1) out.get(r.readUInt32BE(0))!.txSet = r.subarray(44);
  for (const r of results!) out.get(r.readUInt32BE(0))!.results = r.subarray(4, -4);
  for (const r of scp!) {
    const entry = xdr.ScpHistoryEntry.fromXdr(r) as unknown as { v0: { ledgerMessages: { ledgerSeq: number; messages: xdr.ScpEnvelope[] } } };
    const { ledgerSeq, messages } = entry.v0.ledgerMessages;
    out.get(ledgerSeq)!.votes = messages.map((e) => {
      const b = Buffer.from(e.toXdr()); // key type, key, statement, signature length, signature
      return { node: b.subarray(4, 36), statement: b.subarray(36, -68), signature: b.subarray(-64) };
    });
  }
  return out;
}

const EXTERNALIZE = 2;
const signedBytes = (t: Trust, node: Uint8Array, statement: Uint8Array): Buffer => Buffer.concat([t.networkId, u32(1), u32(0), node, statement]);
const isSigned = (t: Trust, node: Uint8Array, statement: Uint8Array, signature: Uint8Array): boolean =>
  verifySignature(null, signedBytes(t, node, statement), createPublicKey({ key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), node]), format: "der", type: "spki" }), signature);

/** A final vote by one of the trusted validators, with a good signature. */
export const isExternalize = (t: Trust, v: VoteBytes): boolean =>
  t.validators.some((k) => v.node.equals(k)) && v.statement.readUInt32BE(8) === EXTERNALIZE && isSigned(t, v.node, v.statement, v.signature);

/** How far past the burn to look for a small transaction set. Each step costs one more header. */
const REACH = 16;

/** Builds the smallest proof the given ledgers allow, or null if the ledger after the burn is not among them yet. */
export function buildProof(ledgers: Map<number, Ledger>, burn: BurnPlace, t: Trust): BurnProof | null {
  const at = ledgers.get(burn.ledger);
  if (!at) return null;
  const outcome = sha256(burn.outcome);
  const index = xdr.TransactionResultSet.fromXdr(at.results).results.findIndex((r) => Buffer.from(r.toXdr()).includes(outcome));
  if (index < 0) throw new Error("that ledger does not hold this burn");
  let best: BurnProof | null = null;
  let bestSize = Infinity;
  const headers: Buffer[] = [at.header];
  for (let m = burn.ledger + 1; m <= burn.ledger + REACH; m++) {
    const l = ledgers.get(m);
    if (!l) break;
    const good = l.votes
      .map((v) => ({ ...v, validator: t.validators.findIndex((k) => v.node.equals(k)) }))
      .filter((v, i, all) => isExternalize(t, v) && all.findIndex((o) => o.validator === v.validator) === i)
      .sort((a, b) => a.validator - b.validator)
      .slice(0, t.threshold);
    const size = l.txSet.length + headers.reduce((n, x) => n + x.length, 0);
    if (good.length === t.threshold && l.txSet.length > 0 && size < bestSize) {
      bestSize = size;
      best = {
        votes: good.map((v) => ({ validator: BigInt(v.validator), statement: bytesToHex(v.statement), r: bytesToHex(v.signature.subarray(0, 32)), s: bytesToHex(v.signature.subarray(32)) })),
        txSet: bytesToHex(l.txSet),
        headers: [...headers].reverse().map((x) => bytesToHex(x)),
        results: bytesToHex(at.results),
        resultIndex: BigInt(index),
        outcome: bytesToHex(burn.outcome),
        eventIndex: BigInt(burn.eventIndex),
      };
    }
    headers.push(l.header);
  }
  return best;
}

const PROOF = parseAbiParameters([
  "EventProof proof",
  "struct Vote { uint256 validator; bytes statement; bytes32 r; bytes32 s; }",
  "struct EventProof { Vote[] votes; bytes txSet; bytes[] headers; bytes results; uint256 resultIndex; bytes outcome; uint256 eventIndex; }",
]);
export const encodeProof = (p: BurnProof): Hex => encodeAbiParameters(PROOF, [p]);

/** The x coordinate of a compressed ed25519 key, which the verifier contract checks rather than works out. */
export function edX(raw: Uint8Array): bigint {
  const p = 2n ** 255n - 19n;
  const mod = (n: bigint) => ((n % p) + p) % p;
  const pow = (b: bigint, e: bigint) => {
    let r = 1n;
    for (b = mod(b); e > 0n; e >>= 1n, b = (b * b) % p) if (e & 1n) r = (r * b) % p;
    return r;
  };
  const le = BigInt(`0x${Buffer.from(raw).reverse().toString("hex")}`);
  const y = le & (2n ** 255n - 1n);
  const d = mod(-121665n * pow(121666n, p - 2n));
  const xx = mod((y * y - 1n) * pow(d * y * y + 1n, p - 2n));
  let x = pow(xx, (p + 3n) / 8n);
  if (mod(x * x - xx) !== 0n) x = mod(x * pow(2n, (p - 1n) / 4n));
  if (mod(x * x - xx) !== 0n) throw new Error("not a point on the curve");
  return (x & 1n) === le >> 255n ? x : p - x;
}
