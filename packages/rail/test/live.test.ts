// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { createHmac, createPublicKey, diffieHellman, generateKeyPairSync, sign, type KeyObject } from "node:crypto";
import { readFileSync } from "node:fs";
import { createServer, type AddressInfo } from "node:net";
import { test } from "node:test";
import { gunzipSync } from "node:zlib";
import { xdr } from "@stellar/stellar-sdk";
import { hearVotes, ledgerFromMeta, sha256, type Trust } from "../src/index.ts";

const u32 = (n: number) => {
  const b = Buffer.alloc(4);
  b.writeUInt32BE(n);
  return b;
};
const raw = (k: KeyObject) => k.export({ format: "der", type: "spki" }).subarray(-32);
const hmac = (key: Buffer, ...d: Buffer[]) => d.reduce((h, x) => h.update(x), createHmac("sha256", key)).digest();

test("two real ledgers from getLedgers hash to what the next one names", () => {
  const { ledgers } = JSON.parse(gunzipSync(readFileSync(new URL("../../../fixtures/rail/ledgers.testnet.json.gz", import.meta.url))).toString()) as { ledgers: { metadataXdr: string }[] };
  const [burn, next] = ledgers.map((l) => ledgerFromMeta(Buffer.from(l.metadataXdr, "base64"), []));
  const header = xdr.LedgerHeader.fromXdr(next!.header) as unknown as { previousLedgerHash: { toXdr(): Uint8Array }; scpValue: { txSetHash: { toXdr(): Uint8Array } } };
  assert.deepEqual(Buffer.from(header.previousLedgerHash.toXdr()), sha256(burn!.header));
  assert.deepEqual(Buffer.from(header.scpValue.txSetHash.toXdr()), sha256(next!.txSet));
  // the set the validators sign names the header before it, which is what the proof rests on
  assert.ok(next!.txSet.includes(sha256(burn!.header)));
});

test("a listener joins, asks for votes, and keeps only final ones with a good signature", async (t) => {
  const validators = [1, 2, 3].map(() => generateKeyPairSync("ed25519"));
  const trust: Trust = { networkId: sha256(Buffer.from("test")), validators: validators.map((k) => raw(k.publicKey)), threshold: 2 };
  const envelope = (who: number, ledger: number, kind = 2, forge = false) => {
    const node = raw(validators[who]!.publicKey);
    const statement = Buffer.concat([u32(0), u32(ledger), u32(kind), Buffer.alloc(40, who)]);
    const signature = sign(null, Buffer.concat([trust.networkId, u32(1), u32(0), node, statement]), validators[who]!.privateKey);
    if (forge) signature[0]! ^= 1;
    return Buffer.concat([u32(11), u32(0), node, statement, u32(64), signature]);
  };
  const asked: number[] = [];
  const server = createServer((socket) => {
    const session = generateKeyPairSync("x25519");
    let buffer = Buffer.alloc(0);
    let theirKey: Buffer | null = null;
    let count = 0n;
    const send = (m: Buffer) => {
      const body = Buffer.concat([Buffer.alloc(12), m, Buffer.alloc(32)]);
      return Buffer.concat([u32((body.length | 0x80000000) >>> 0), body]);
    };
    socket.on("error", () => {});
    socket.on("data", (d) => {
      buffer = Buffer.concat([buffer, d]);
      while (buffer.length >= 4 && buffer.length >= 4 + (buffer.readUInt32BE(0) & 0x7fffffff)) {
        const end = 4 + (buffer.readUInt32BE(0) & 0x7fffffff);
        const [sequence, m, mac] = [buffer.subarray(8, 16), buffer.subarray(16, end - 32), buffer.subarray(end - 32, end)];
        buffer = buffer.subarray(end);
        const type = m.readUInt32BE(0);
        asked.push(type);
        if (theirKey) {
          assert.equal(sequence.readBigUInt64BE(), count++);
          assert.deepEqual(mac, hmac(theirKey, sequence, m));
        }
        if (type === 13) {
          const at = m.length - 32 - 68 - 8 - 32; // their session key, before expiry, signature and nonce
          const theirs = m.subarray(at, at + 32);
          const nonce = Buffer.alloc(32, 5);
          const mine = raw(session.publicKey);
          const secret = diffieHellman({ privateKey: session.privateKey, publicKey: createPublicKey({ key: Buffer.concat([Buffer.from("302a300506032b656e032100", "hex"), theirs]), format: "der", type: "spki" }) });
          theirKey = hmac(hmac(Buffer.alloc(32), secret, theirs, mine), Buffer.from([0]), m.subarray(-32), nonce, Buffer.from([1]));
          socket.write(send(Buffer.concat([u32(13), u32(30), u32(43), u32(41), trust.networkId, u32(5), Buffer.from("fake!\0\0\0"), u32(1), u32(0), raw(validators[0]!.publicKey), mine, Buffer.alloc(8), u32(64), Buffer.alloc(64), nonce])));
        }
        if (type === 2) socket.write(send(Buffer.concat([u32(2), u32(200)])));
        if (type === 12) {
          const all = Buffer.concat([envelope(0, 70), envelope(0, 70), envelope(1, 70, 2, true), envelope(2, 70, 1), envelope(1, 71)].map(send));
          socket.write(all.subarray(0, 333)); // cut in the middle of a message
          setTimeout(() => socket.write(all.subarray(333)), 20);
        }
      }
    });
  }).listen(0, "127.0.0.1");
  await new Promise((r) => server.once("listening", r));
  const votes = hearVotes([`127.0.0.1:${(server.address() as AddressInfo).port}`], trust);
  t.after(() => (votes.close(), server.close()));
  for (let i = 0; i < 100 && votes.of(71).length === 0; i++) await new Promise((r) => setTimeout(r, 20));
  assert.deepEqual(asked.slice(0, 4), [13, 2, 20, 12]);
  assert.deepEqual(votes.of(70).map((v) => v.node), [raw(validators[0]!.publicKey)]);
  assert.equal(votes.of(71).length, 1);
});
