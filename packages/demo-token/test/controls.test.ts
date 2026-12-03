// SPDX-License-Identifier: Apache-2.0
// The recorded control run stays self-consistent: audit chain, hash, state restored.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { verifyEntries } from "@sik/maker-checker";
import type { AuditEntry } from "@sik/maker-checker";
import { readDemoToken } from "../src/index.ts";

const file = (name: string) => readFileSync(new URL(`../../../fixtures/testnet/controls/${name}`, import.meta.url), "utf8");
const run = JSON.parse(file("maker-checker-run.json"));

test("controls record: the exported audit log verifies and matches the run", () => {
  const jsonl = file("audit.jsonl");
  const entries = jsonl.trim().split("\n").map((l) => JSON.parse(l) as AuditEntry);
  const v = verifyEntries(entries);
  assert.ok(v.ok);
  assert.deepEqual([v.entries, v.head, createHash("sha256").update(jsonl).digest("hex")], [run.audit.entries, run.audit.head, run.audit.sha256]);
  const submitted = entries.filter((e) => e.type === "request.submitted").map((e) => e.data["txHash"]);
  assert.deepEqual(submitted, run.actions.map((a: { txHash: string }) => a.txHash));
});

test("controls record: for the demo token, and every change was undone", () => {
  assert.equal(run.token, readDemoToken().token.contractId);
  assert.deepEqual(run.stateAfter, run.stateBefore);
  assert.deepEqual(run.actions.map((a: { title: string }) => a.title.split(" ")[0]), ["Freeze", "Forced", "Unfreeze", "Forced"]);
});
