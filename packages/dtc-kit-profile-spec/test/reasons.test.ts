// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { test } from "node:test";
import { loadBundledProfile, resolveProfile } from "../src/index.ts";
import { DTC_REASONS } from "../src/reasons.ts";

const generic = resolveProfile(loadBundledProfile("dtc-generic"));
const stellar = resolveProfile(loadBundledProfile("dtc-stellar"));

test("every reason code maps to at least one profile row, in the right profile", () => {
  for (const [code, r] of Object.entries(DTC_REASONS)) {
    assert.match(code, /^DTC_[A-Z_]+$/);
    assert.ok(r.rows.length + r.stellarRows.length > 0, `${code}: no row`);
    assert.ok(r.checkedBy.length > 0, `${code}: nothing reports it`);
    for (const row of r.rows) assert.ok(generic.rows.has(row), `${code}: ${row} is not a dtc-generic row`);
    for (const row of r.stellarRows) {
      assert.ok(stellar.rows.has(row) && !generic.rows.has(row), `${code}: ${row} is not a Stellar-only row`);
    }
  }
});

test("meanings are distinct, so no two codes say the same thing", () => {
  const meanings = Object.values(DTC_REASONS).map((r) => r.meaning);
  assert.equal(new Set(meanings).size, meanings.length);
});
