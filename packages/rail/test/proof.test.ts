// SPDX-License-Identifier: Apache-2.0
// The contract is the judge of a proof (contracts/rail-evm/test/StellarVerifier.t.sol). These tests are about building one.
import assert from "node:assert/strict";
import { generateKeyPairSync, sign, type KeyObject } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { gzipSync } from "node:zlib";
import { Networks } from "@stellar/stellar-sdk";
import { decodeAbiParameters, parseAbiParameters } from "viem";
import { buildProof, checkpointOf, edX, encodeProof, outcomeBytes, readCheckpoint, sha256, testnetTrust, type Ledger, type Trust } from "../src/index.ts";

const u32 = (n: number) => {
  const b = Buffer.alloc(4);
  b.writeUInt32BE(n);
  return b;
};
const outcome = outcomeBytes(u32(1), [Buffer.from("event-xx")]);
const pair = (outcomeHash: Buffer) => Buffer.concat([Buffer.alloc(32, 7), Buffer.alloc(8), u32(0), u32(1), u32(0), u32(24), u32(0), outcomeHash, u32(0)]);
const results = Buffer.concat([u32(2), pair(Buffer.alloc(32, 1)), pair(sha256(outcome))]);

const keys = [1, 2, 3].map(() => generateKeyPairSync("ed25519"));
const raw = (k: KeyObject) => k.export({ format: "der", type: "spki" }).subarray(-32);
const trust: Trust = { networkId: sha256(Buffer.from("test")), validators: keys.map((k) => raw(k.publicKey)), threshold: 2 };

function ledger(txSetSize: number, signers = [0, 1, 2], kind = 2): Ledger {
  const txSet = Buffer.concat([u32(1), Buffer.alloc(txSetSize)]);
  const statement = Buffer.concat([Buffer.alloc(8), u32(kind), u32(1), u32(32), sha256(txSet), u32(1), Buffer.alloc(32)]);
  const votes = signers.map((i) => {
    const node = Buffer.from(raw(keys[i]!.publicKey));
    return { node, statement, signature: sign(null, Buffer.concat([trust.networkId, u32(1), u32(0), node, statement]), keys[i]!.privateKey) };
  });
  return { header: Buffer.alloc(100, txSetSize % 256), txSet, results, votes };
}
const burn = { ledger: 10, outcome, eventIndex: 0 };

test("a proof needs a later ledger, and picks the smallest one in reach", () => {
  assert.equal(buildProof(new Map([[10, ledger(50)]]), burn, trust), null);
  const p = buildProof(new Map([[10, ledger(50)], [11, ledger(9000)], [12, ledger(100)], [13, ledger(80)]]), burn, trust)!;
  assert.equal(p.resultIndex, 1n);
  assert.equal(p.headers.length, 2); // ledger 12: one more header costs more than ledger 13 saves
  assert.equal(p.txSet.length, 2 + 2 * 104);
  // a gap cannot be bridged
  assert.equal(buildProof(new Map([[10, ledger(50)], [12, ledger(100)]]), burn, trust), null);
});

test("only good votes from known validators count", () => {
  const with_ = (l: Ledger) => buildProof(new Map([[10, ledger(50)], [11, l]]), burn, trust);
  assert.deepEqual(with_(ledger(60, [2, 0]))!.votes.map((v) => v.validator), [0n, 2n]);
  assert.equal(with_(ledger(60, [1])), null);
  assert.equal(with_(ledger(60, [0, 1, 2], 1)), null); // confirmed is not externalized
  const forged = ledger(60);
  forged.votes[0]!.signature = Buffer.alloc(64, 1);
  assert.deepEqual(with_(forged)!.votes.map((v) => v.validator), [1n, 2n]);
  forged.votes[1]!.node = Buffer.alloc(32, 9);
  assert.equal(with_(forged), null);
  assert.throws(() => buildProof(new Map([[10, ledger(50)], [11, ledger(60)]]), { ...burn, outcome: Buffer.from("other") }, trust), /does not hold/);
});

test("the saved proof of a real burn is in the form the contract reads", () => {
  const f = JSON.parse(readFileSync(new URL("../../../fixtures/rail/proof.testnet.json", import.meta.url), "utf8"));
  const t = testnetTrust(Networks.TESTNET);
  assert.deepEqual(f.validators, t.validators.map((v) => `0x${Buffer.from(v).toString("hex")}`));
  assert.deepEqual(f.edX.map(BigInt), t.validators.map(edX));
  const [p] = decodeAbiParameters(parseAbiParameters(["EventProof proof", "struct Vote { uint256 validator; bytes statement; bytes32 r; bytes32 s; }", "struct EventProof { Vote[] votes; bytes txSet; bytes[] headers; bytes results; uint256 resultIndex; bytes outcome; uint256 eventIndex; }"]), f.proof);
  assert.equal(encodeProof({ ...p, votes: [...p.votes], headers: [...p.headers] }), f.proof);
  assert.equal(sha256(Buffer.from(p.txSet.slice(2), "hex")).toString("hex"), p.votes[0]!.statement.slice(2 + 40, 2 + 104));
});

test("an unpublished checkpoint is waited for, and a broken archive is an error", async () => {
  assert.deepEqual([0, 63, 64, 6456239].map(checkpointOf), [63, 63, 127, 6456255]);
  const answer = (status: number, body = gzipSync(Buffer.alloc(0))) => (async () => new Response(status === 200 ? body : null, { status })) as unknown as typeof fetch;
  assert.equal(await readCheckpoint("https://a.example", 63, answer(404)), null);
  await assert.rejects(readCheckpoint("https://a.example", 63, answer(500)), /500/);
  assert.equal((await readCheckpoint("https://a.example", 63, answer(200)))!.size, 0);
});
