// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import type { AddressInfo } from "node:net";
import { test } from "node:test";
import { Keypair, Networks, StrKey } from "@stellar/stellar-sdk";
import type { Address, Hex } from "viem";
import { privateKeyToAddress } from "viem/accounts";
import { checkCard, control, encode, evmWord, httpSigner, KIND, makeCard, makeSigner, rehearse, route, serve, stellarParts, type Deployment, type ReadBurn, type Side } from "../src/index.ts";

const contract = (n: number): string => StrKey.encodeContract(Buffer.alloc(32, n));
const evm = (n: number): Address => `0x${n.toString(16).padStart(2, "0").repeat(20)}`;
const key = (n: number): Hex => `0x${n.toString(16).padStart(64, "0")}`;
const D: Deployment = { stellar: { passphrase: Networks.TESTNET, rail: contract(1), token: contract(2) }, evm: { chainId: 10143, rail: evm(0xb1), token: evm(0xb2) } };
const s = stellarParts(Keypair.random().publicKey());
const burn = (source: Side, nonce: bigint): Hex => {
  const [from, to] = source === "stellar" ? [s, { kind: KIND.evm, raw: evmWord(evm(3)) }] : [{ kind: KIND.evm, raw: evmWord(evm(3)) }, s];
  return encode({ ...route(D, source), nonce, amount: 5n, senderKind: from.kind, sender: from.raw, recipientKind: to.kind, recipient: to.raw });
};
const reads = (side: Side): ReadBurn => async (n) => burn(side, n);
const URL_ = "https://signer.example";

test("a card proves the key, and stops matching when any part of it changes", async () => {
  const card = await makeCard(key(1), D, "Ada", URL_);
  await checkCard(card, D);
  await assert.rejects(checkCard({ ...card, address: privateKeyToAddress(key(2)) }, D), /proof/);
  await assert.rejects(checkCard({ ...card, url: "https://other.example" }, D), /proof/);
  await assert.rejects(checkCard({ ...card, operator: "Bola" }, D), /proof/);
  await assert.rejects(checkCard(card, { ...D, evm: { ...D.evm, rail: evm(0xb9) } }), /proof/);
  await assert.rejects(checkCard(await makeCard(key(1), D, "Ada", "file:///etc/passwd"), D), /http/);
  assert.ok(!JSON.stringify(card).includes(key(1).slice(2)));
});

test("a rehearsal passes only for the signer that was named, with sight of both chains", async () => {
  const good = makeSigner({ key: key(1), deployment: D, sources: { stellar: [reads("stellar")], evm: [reads("evm")] } });
  const burns = { stellar: 0n, evm: 0n };
  await rehearse(good.attest, good.address, D, burns);
  await assert.rejects(rehearse(good.attest, privateKeyToAddress(key(2)), D, burns), /not/);
  await assert.rejects(rehearse(async (side, n) => (side === "evm" ? null : good.attest(side, n)), good.address, D, burns, 2, 1), /no answer about evm/);
  await assert.rejects(rehearse((side) => good.attest(side, 1n), good.address, D, burns), /another burn/);
});

test("a rehearsal asks again when there is no answer, but never after a wrong one", async () => {
  const good = makeSigner({ key: key(1), deployment: D, sources: { stellar: [reads("stellar")], evm: [reads("evm")] } });
  let asked = 0;
  await rehearse(async (side, n) => {
    if (++asked % 2) throw new Error("a source did not answer");
    return good.attest(side, n);
  }, good.address, D, { stellar: 0n, evm: 0n }, 2, 1);
  assert.equal(asked, 4);
  asked = 0;
  await assert.rejects(rehearse((side) => (asked++, good.attest(side, 1n)), good.address, D, { stellar: 0n, evm: 0n }, 5, 1), /another burn/);
  assert.equal(asked, 1);
});

test("one operator under several spellings is still one operator", () => {
  assert.deepEqual(control([{ operator: "Ada" }, { operator: " ada " }, { operator: "Bola" }], 2), { alone: "ada", most: 2 });
  assert.equal(control([{ operator: "Ada" }, { operator: "Bola" }, { operator: "Chidi" }], 2).alone, null);
});

test("a public signer looks each burn up once, and turns callers away when it is busy", async (t) => {
  let lookups = 0;
  let open!: () => void;
  const gate = new Promise<void>((r) => (open = r));
  const slow: ReadBurn = async (n) => {
    lookups++;
    await gate;
    return burn("stellar", n);
  };
  const server = serve(makeSigner({ key: key(1), deployment: D, sources: { stellar: [slow], evm: [reads("evm")] } }), 0, () => {});
  t.after(() => server.close());
  await new Promise((r) => server.once("listening", r));
  const base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  const waiting = Array.from({ length: 8 }, (_, i) => fetch(`${base}/attest/stellar/${i}`));
  while (lookups < 8) await new Promise((r) => setTimeout(r, 5));
  assert.equal((await fetch(`${base}/attest/stellar/99`)).status, 429);
  open();
  assert.deepEqual((await Promise.all(waiting)).map((r) => r.status), Array(8).fill(200));
  assert.ok(await httpSigner(base)("stellar", 3n));
  assert.equal((await fetch(`${base}/attest/stellar/003`)).status, 200);
  assert.equal(lookups, 8);
});
