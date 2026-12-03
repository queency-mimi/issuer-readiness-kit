// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { ID_PREFIXES, PACK_FORMAT, qualifiedId, scenarioId } from "../src/index.ts";
import type { ScenarioPack } from "../src/index.ts";
import { clashProblems, schemaProblems } from "../src/lint.ts";

const read = (path: string): ScenarioPack => {
  const doc = JSON.parse(readFileSync(new URL(path, import.meta.url), "utf8")) as Record<string, unknown>;
  delete doc["$schema"];
  return doc as unknown as ScenarioPack;
};
const shipped = [
  read("../../dtc-kit-conformance/packs/dtc-kit-readiness.pack.json"),
  read("../../../fixtures/preflight-harness/packs/preflight-harness-dtc-wallet-readiness.pack.json"),
  read("../../../fixtures/token-invariants/packs/token-invariants.pack.json"),
];

test("every shipped pack validates and no two share a namespace or a scenario id", () => {
  for (const p of shipped) assert.deepEqual(schemaProblems(p), [], p.packId);
  assert.deepEqual(clashProblems(shipped), []);
  assert.deepEqual(shipped.map((p) => p.packId).sort(), Object.keys(ID_PREFIXES).sort());
});

const [first, second] = shipped as [ScenarioPack, ScenarioPack, ScenarioPack];
const one = first.scenarios[0]!;

test("ids outside the pack's namespace, repeated ids and borrowed prefixes are refused", () => {
  const base = { ...first, packId: "third-pack", idPrefix: "TP", scenarios: [{ ...one, id: "TP-001" }] };
  assert.deepEqual(schemaProblems(base), []);
  assert.match(schemaProblems({ ...base, scenarios: [{ ...one, id: "SC-001" }] }).join(), /must start with TP-/);
  assert.match(schemaProblems({ ...base, scenarios: [base.scenarios[0], base.scenarios[0]] }).join(), /duplicate id/);
  assert.match(schemaProblems({ ...base, idPrefix: "SC", scenarios: [{ ...one, id: "SC-001" }] }).join(), /belongs to dtc-kit-readiness/);
  assert.match(schemaProblems({ ...second, idPrefix: "ZZ" }).join(), /idPrefix must be WR/);
  assert.notDeepEqual(schemaProblems({ ...base, packFormat: "1" }), []);
});

test("a clash between packs is reported", () => {
  assert.match(clashProblems([first, { ...first, packId: "copy" }]).join(), /idPrefix SC is used by both/);
  assert.equal(PACK_FORMAT, "2");
  assert.equal(scenarioId("WR", 7), "WR-007");
  assert.equal(qualifiedId("p", "WR-007"), "p/WR-007");
});

test("an implemented scenario points at a test file that exists", () => {
  for (const p of shipped.filter((x) => x.packId === "token-invariants")) {
    for (const s of p.scenarios.filter((x) => x.status === "implemented")) {
      assert.ok(s.testFile && existsSync(new URL(`../../../${s.testFile}`, import.meta.url)), `${s.id}: ${s.testFile}`);
    }
  }
});
