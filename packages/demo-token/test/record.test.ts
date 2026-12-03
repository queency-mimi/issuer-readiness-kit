// SPDX-License-Identifier: Apache-2.0
// Offline checks of the committed demo-token record. No network, no keys.
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { StrKey } from "@stellar/stellar-sdk";
import { readDemoToken, RECORD_PATH, ROLES } from "../src/index.ts";

const record = readDemoToken();
const root = new URL("../../../", import.meta.url);

test("the record names two testnet contracts built from the committed wasm", () => {
  for (const c of [record.token, record.registry]) {
    assert.ok(StrKey.isValidContract(c.contractId), c.contractId);
    assert.equal(createHash("sha256").update(readFileSync(new URL(c.wasm, root))).digest("hex"), c.wasmSha256, c.wasm);
    assert.ok(c.deployLedger > 0);
  }
  assert.equal(record.networkPassphrase, "Test SDF Network ; September 2015");
});

test("balances read back after setup sum to total supply, with the intended states", () => {
  const { holders, totalSupply } = record.state;
  assert.equal(holders.reduce((s, h) => s + BigInt(h.balance), 0n), BigInt(totalSupply));
  assert.deepEqual(
    holders.map((h) => [h.role, h.balance, h.verified, h.frozen]),
    [["alice", "900", true, false], ["bob", "600", true, false], ["carol", "250", true, true], ["mallory", "0", false, false]],
  );
});

test("every role has a public account and the record holds no secret seed", () => {
  for (const r of ROLES) assert.ok(StrKey.isValidEd25519PublicKey(record.accounts[r].address), r);
  const text = readFileSync(RECORD_PATH, "utf8");
  assert.equal(record.containsSecrets, false);
  for (const word of text.match(/[A-Z2-7]{56}/g) ?? []) assert.ok(!StrKey.isValidEd25519SecretSeed(word), "secret seed in the record");
});
