// SPDX-License-Identifier: Apache-2.0
// The runner loads packs written by other tools (token-invariants, preflight-harness).
import assert from "node:assert/strict";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { loadBundledProfile, resolveProfile } from "@sik/dtc-kit-profile-spec";
import { SandboxLedgerAdapter } from "@sik/dtc-kit-sandbox";
import { loadPack, runPack } from "../src/index.ts";

const fixtures = join(import.meta.dirname, "..", "..", "..", "fixtures");

test("the token-invariants pack loads and every line says where it runs", async () => {
  const pack = loadPack(join(fixtures, "token-invariants", "packs", "token-invariants.pack.json"));
  const report = await runPack({ pack, profile: resolveProfile(loadBundledProfile(pack.profile)), adapter: new SandboxLedgerAdapter(), target: "sandbox" });
  assert.equal(report.summary.total, 61);
  assert.equal(report.summary.skipped, 61, "this runner executes none of them and claims no pass");
  for (const r of report.results) assert.match(r.skipReason ?? "", /^runs-in:crates\/token-invariants-subject-(min|oz)\//, r.id);
});

test("the preflight-harness pack loads", () => {
  assert.equal(loadPack(join(fixtures, "preflight-harness", "packs", "preflight-harness-dtc-wallet-readiness.pack.json")).idPrefix, "WR");
});

test("a pack that breaks the format is refused", () => {
  const bad = join(mkdtempSync(join(tmpdir(), "pack-")), "bad.json");
  writeFileSync(bad, JSON.stringify({ packFormat: "2", packId: "x" }));
  assert.throws(() => loadPack(bad), /must have required property/);
});
