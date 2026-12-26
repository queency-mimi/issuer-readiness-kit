// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { Keypair, Networks, StrKey } from "@stellar/stellar-sdk";
import type { Address, Hex } from "viem";
import { privateKeyToAddress } from "viem/accounts";
import { checkMessage, collect, decode, describeAddress, digest, encode, evmWord, KIND, makeSigner, NotYet, Refused, route, stellarParts, type Ask, type Deployment, type Message, type ReadBurn, type Side } from "../src/index.ts";

const contract = (n: number): string => StrKey.encodeContract(Buffer.alloc(32, n));
const evm = (n: number): Address => `0x${n.toString(16).padStart(2, "0").repeat(20)}`;
const key = (n: number): Hex => `0x${n.toString(16).padStart(64, "0")}`;

const D: Deployment = {
  stellar: { passphrase: Networks.TESTNET, rail: contract(1), token: contract(2) },
  evm: { chainId: 10143, rail: evm(0xb1), token: evm(0xb2) },
};
const alice = Keypair.random().publicKey();

function burn(source: Side, nonce = 3n, change: Partial<Message> = {}): Hex {
  const s = stellarParts(alice);
  const onStellar = { kind: s.kind, raw: s.raw };
  const onEvm = { kind: KIND.evm as number, raw: evmWord(evm(0xb3)) };
  const [from, to] = source === "stellar" ? [onStellar, onEvm] : [onEvm, onStellar];
  return encode({ ...route(D, source), nonce, amount: 50n, senderKind: from.kind, sender: from.raw, recipientKind: to.kind, recipient: to.raw, ...change });
}

const says = (m: Hex | null): ReadBurn => async () => m;
const signer = (k: number, stellar: ReadBurn[], e: ReadBurn[] = [says(null)]) => makeSigner({ key: key(k), deployment: D, sources: { stellar, evm: e } });

test("the shared vectors encode, decode and hash to the same bytes", () => {
  const vectors = JSON.parse(readFileSync(new URL("../../../fixtures/rail/vectors.json", import.meta.url), "utf8"));
  assert.equal(vectors.length, 2);
  for (const v of vectors) {
    const m = { ...v.fields, nonce: BigInt(v.fields.nonce), amount: BigInt(v.fields.amount) } as Message;
    assert.equal(encode(m), v.bytes);
    assert.deepEqual(decode(v.bytes), m);
    assert.equal(digest(v.bytes), v.digest);
  }
});

test("values that do not fit are refused instead of cut", () => {
  assert.throws(() => burn("stellar", 2n ** 64n), /nonce/);
  assert.throws(() => burn("stellar", -1n), /nonce/);
  assert.throws(() => burn("stellar", 1n, { amount: 2n ** 128n }), /amount/);
  assert.throws(() => burn("stellar", 1n, { recipient: "0x01" }), /recipient/);
  const good = burn("stellar");
  for (const bad of ["0x", good.slice(0, -2), `${good}00`, good.replace("49", "50"), good.toUpperCase()]) assert.throws(() => decode(bad as Hex));
});

test("addresses survive the trip and a muxed address is refused", () => {
  for (const a of [alice, contract(9)]) {
    const p = stellarParts(a);
    assert.equal(describeAddress(p.kind, p.raw), a);
  }
  const muxed = StrKey.encodeMed25519PublicKey(Buffer.concat([Buffer.alloc(32, 1), Buffer.alloc(8, 7)]));
  assert.throws(() => stellarParts(muxed), /not a Stellar account/);
});

test("a signer signs exactly what the chain recorded, in both directions", async () => {
  const a = await signer(1, [says(burn("stellar"))]).attest("stellar", 3n);
  assert.equal(a.message, burn("stellar"));
  const b = await signer(1, [says(null)], [says(burn("evm"))]).attest("evm", 3n);
  assert.equal(b.message, burn("evm"));
});

test("a signer refuses any field that is not the one it trusts", () => {
  const x: Hex = `0x${"cd".repeat(32)}`;
  const changes: Partial<Message>[] = [
    { sourceNetwork: x }, { destNetwork: x }, { sourceRail: x }, { destRail: x }, { burnToken: x }, { mintToken: x },
    { nonce: 4n }, { amount: 0n }, { amount: 2n ** 63n }, { recipientKind: 0 }, { recipientKind: 7 }, { senderKind: 2 }, { recipient: x },
  ];
  for (const change of changes) {
    assert.throws(() => checkMessage(D, "stellar", 3n, burn("stellar", 3n, change)), Refused, JSON.stringify(Object.keys(change)));
  }
  assert.throws(() => checkMessage(D, "stellar", 3n, burn("evm")), Refused);
  assert.throws(() => checkMessage(D, "stellar", 3n, "0x00"), Refused);
  assert.doesNotThrow(() => checkMessage(D, "stellar", 3n, burn("stellar")));
});

test("one lying, missing or failing source is enough to stop a signer", async () => {
  const real = says(burn("stellar"));
  await assert.rejects(signer(1, [real, says(burn("stellar", 3n, { amount: 9999n }))]).attest("stellar", 3n), Refused);
  await assert.rejects(signer(1, [real, says(null)]).attest("stellar", 3n), NotYet);
  const down: ReadBurn = async () => {
    throw new Error("connection refused");
  };
  await assert.rejects(signer(1, [real, down]).attest("stellar", 3n), /connection refused/);
  assert.throws(() => signer(1, []), /no stellar source/);
});

const RAIL_SIGNERS = [1, 2, 3].map((n) => privateKeyToAddress(key(n)));
const options = { signers: RAIL_SIGNERS, threshold: 2, timeoutMs: 40, pollMs: 5 };
const asks = (...s: ReturnType<typeof signer>[]): Ask[] =>
  s.map((x) => async (side, nonce) => {
    try {
      return await x.attest(side, nonce);
    } catch (e) {
      if (e instanceof NotYet) return null;
      throw e;
    }
  });

test("enough matching signatures are returned in the order the contracts need", async () => {
  const m = says(burn("stellar"));
  const got = await collect(asks(signer(3, [m]), signer(1, [m]), signer(2, [m])), "stellar", 3n, options);
  assert.equal(got.message, burn("stellar"));
  assert.equal(got.signatures.length, 2);
  assert.deepEqual(got.signers, [...got.signers].sort());
});

test("a signer fed a false burn cannot get it approved, and does not block the honest ones", async () => {
  const honest = says(burn("stellar"));
  const poisoned = says(burn("stellar", 3n, { amount: 1_000_000n }));
  const got = await collect(asks(signer(1, [poisoned]), signer(2, [honest]), signer(3, [honest])), "stellar", 3n, options);
  assert.equal(decode(got.message).amount, 50n);
  await assert.rejects(collect(asks(signer(1, [poisoned]), signer(2, [honest])), "stellar", 3n, options), /not enough signatures/);
});

test("the same signer twice, or a stranger, does not count towards the threshold", async () => {
  const m = says(burn("stellar"));
  await assert.rejects(collect(asks(signer(1, [m]), signer(1, [m])), "stellar", 3n, options), /not enough signatures/);
  await assert.rejects(collect(asks(signer(1, [m]), signer(9, [m])), "stellar", 3n, options), /not a signer of this rail/);
});

test("a burn that becomes final while waiting is picked up", async () => {
  let calls = 0;
  const late: ReadBurn = async () => (++calls > 4 ? burn("stellar") : null);
  const got = await collect(asks(signer(1, [late]), signer(2, [late])), "stellar", 3n, { ...options, timeoutMs: 2_000 });
  assert.equal(got.signatures.length, 2);
});

test("a signer that hangs does not delay the two that answered", async () => {
  const m = says(burn("stellar"));
  const hangs: Ask = () => new Promise(() => {});
  const started = Date.now();
  const got = await collect([hangs, ...asks(signer(1, [m]), signer(2, [m]))], "stellar", 3n, { ...options, timeoutMs: 5_000 });
  assert.equal(got.signatures.length, 2);
  assert.ok(Date.now() - started < 1_000);
  await assert.rejects(collect([hangs, ...asks(signer(1, [m]))], "stellar", 3n, options), /not enough signatures/);
});
