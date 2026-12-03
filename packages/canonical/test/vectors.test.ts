// SPDX-License-Identifier: Apache-2.0
// The shared vectors that crates/canonical is held to as well.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { CanonicalError, canonicalBytes, canonicalHash, canonicalize } from "../src/index.ts";

const vectors = JSON.parse(readFileSync(new URL("../../../fixtures/canonical/vectors.json", import.meta.url), "utf8")) as {
  valid: { name: string; input: string; canonical: string; sha256: string }[];
  invalid: { name: string; json: string }[];
};

test("every valid vector gives the expected bytes and hash", () => {
  assert.ok(vectors.valid.length >= 20);
  for (const v of vectors.valid) {
    const value: unknown = JSON.parse(v.input);
    assert.equal(canonicalize(value), v.canonical, v.name);
    assert.deepEqual(canonicalBytes(value), new TextEncoder().encode(v.canonical), v.name);
    assert.equal(canonicalHash(value), v.sha256, v.name);
  }
});

test("every invalid vector is refused", () => {
  assert.ok(vectors.invalid.length >= 5);
  for (const v of vectors.invalid) assert.throws(() => canonicalize(JSON.parse(v.json)), CanonicalError, v.name);
});

test("values JSON cannot carry are refused with their path", () => {
  const hole = [1, , 3];
  for (const bad of [undefined, 1n, NaN, Infinity, () => 0, Symbol("s"), new Date(0), new Map(), "\ud800", "\udc00", hole, { a: undefined }, { [Symbol("s")]: 1 }]) {
    assert.throws(() => canonicalize(bad), CanonicalError);
  }
  assert.throws(() => canonicalize({ a: [1, 1.5] }), (e) => e instanceof CanonicalError && e.path === "/a/1");
});
