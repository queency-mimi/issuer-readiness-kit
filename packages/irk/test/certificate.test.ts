// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { test } from "node:test";
import { differences, hideFailure, readRecord, RECORD_PATH, refusalCode } from "../src/certificate/index.ts";
import { packHash, verifyPack } from "../src/pack/build.ts";
import type { EvidencePack } from "../src/pack/types.ts";

const pack = JSON.parse(readFileSync(new URL("../../../fixtures/packs/demo/pack.json", import.meta.url), "utf8")) as EvidencePack;
const signed = { report: pack.packHash, failed: pack.summary.fail, notChecked: pack.summary.notChecked };

test("the signed report has no differences", () => {
  assert.deepEqual(differences(pack, packHash(pack), signed), []);
});

test("a report with a failure hidden and resealed is not the one that was signed", () => {
  const { pack: doctored } = hideFailure(pack);
  assert.deepEqual(differences(doctored, packHash(doctored), signed), ["this is not the report the reviewer signed", "the report has 5 failures, the certificate says 6"]);
});

test("a certificate that understates the failures is caught", () => {
  assert.match(differences(pack, packHash(pack), { ...signed, failed: 0 }).join(), /6 failures, the certificate says 0/);
});

test("the refusal code is read from the RPC answer, plain or nested in a string", () => {
  assert.equal(refusalCode('{"error":{"contract":4}}'), 4);
  assert.equal(refusalCode('{"x":"{\\"error\\":{\\"contract\\": 1}}"}'), 1);
  assert.equal(refusalCode('{"error":{"budget":"exceeded_limit"}}'), null);
});

test("the recorded run is about the committed report", { skip: !existsSync(RECORD_PATH) }, () => {
  const record = readRecord();
  assert.deepEqual(verifyPack(pack), []);
  assert.equal(record.report.hash, pack.packHash);
  assert.equal(record.token, pack.token.contractId);
  assert.equal(record.report.failed, pack.summary.fail);
  assert.equal(record.steps.filter((s) => s.result.startsWith("Refused")).length, 4);
});
