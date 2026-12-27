// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { test } from "node:test";
import type { Hex } from "viem";
import { makeWatch, type Mint, type Side, type View } from "../src/index.ts";

const h = (n: number): Hex => `0x${n.toString(16).padStart(64, "0")}`;

function world() {
  const w = { supply: 100n, out: 100n, mints: [] as Mint[], burns: new Map<string, Hex>(), onRead: () => {} };
  const view: View = {
    evmSupply: async () => w.supply,
    outstanding: async () => {
      w.onRead();
      return w.out;
    },
    newMints: async () => w.mints,
    burnDigest: async (side: Side, nonce) => w.burns.get(`${side}:${nonce}`) ?? null,
  };
  return { w, watch: makeWatch(view, 3) };
}
const rounds = async (watch: { check(): Promise<string | null> }, n: number) => {
  const out: (string | null)[] = [];
  for (let i = 0; i < n; i++) out.push(await watch.check());
  return out;
};

test("honest transfers in both directions raise nothing, in flight or done", async () => {
  const { w, watch } = world();
  w.out = 150n; // 50 left Stellar and has not arrived
  assert.deepEqual(await rounds(watch, 4), [null, null, null, null]);
  w.supply = 150n;
  w.mints = [{ on: "evm", nonce: 1n, digest: h(1) }, { on: "stellar", nonce: 1n, digest: h(2) }];
  w.burns.set("stellar:1", h(1)).set("evm:1", h(2));
  assert.deepEqual(await rounds(watch, 4), [null, null, null, null]);
});

test("a mint without a burn is caught on either chain, even when the supply looks fine", async () => {
  for (const on of ["evm", "stellar"] as const) {
    const { w, watch } = world();
    w.out = 10_000n;
    w.mints = [{ on, nonce: 7n, digest: h(1) }];
    const [a, b, c] = await rounds(watch, 3);
    assert.deepEqual([a, b], [null, null]);
    assert.match(c!, /mint 7 .* has no burn/);
  }
});

test("a mint that differs from its burn is caught in the first round", async () => {
  const { w, watch } = world();
  w.mints = [{ on: "evm", nonce: 7n, digest: h(1) }];
  w.burns.set("stellar:7", h(2));
  assert.match((await watch.check())!, /differs/);
});

test("a second mint reusing a matched nonce is still checked", async () => {
  const { w, watch } = world();
  w.burns.set("stellar:7", h(1));
  w.mints = [{ on: "evm", nonce: 7n, digest: h(1) }];
  assert.equal(await watch.check(), null);
  w.mints = [{ on: "evm", nonce: 7n, digest: h(9) }];
  assert.match((await watch.check())!, /differs/);
});

test("a provider that is briefly behind does not stop the rail", async () => {
  const { w, watch } = world();
  w.mints = [{ on: "evm", nonce: 7n, digest: h(1) }];
  w.supply = 120n;
  assert.deepEqual(await rounds(watch, 2), [null, null]);
  w.burns.set("stellar:7", h(1));
  w.out = 120n;
  assert.deepEqual(await rounds(watch, 5), [null, null, null, null, null]);
  w.supply = 121n; // the count starts again from zero
  assert.deepEqual(await rounds(watch, 2), [null, null]);
});

test("extra supply is caught without having seen the mint", async () => {
  const { w, watch } = world();
  w.supply = 101n;
  const got = await rounds(watch, 3);
  assert.match(got[2]!, /EVM supply 101 is more than the 100/);
});

test("a return that completes during the reads is not mistaken for a gap", async () => {
  const { w, watch } = world();
  w.onRead = () => {
    w.supply -= 5n;
    w.out -= 5n;
  };
  assert.deepEqual(await rounds(watch, 5), [null, null, null, null, null]);
});

test("a source that does not answer is an error, never an all-clear", async () => {
  const { w, watch } = world();
  w.onRead = () => {
    throw new Error("timeout");
  };
  await assert.rejects(watch.check(), /timeout/);
});
