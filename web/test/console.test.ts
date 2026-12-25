// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { nativeToScVal } from "@stellar/stellar-sdk";
import { TESTNET_RPC, askCertificate, askToken } from "../src/live.ts";
import { href, parseRoute } from "../src/route.ts";
import { readFileSync } from "node:fs";

const demo = JSON.parse(readFileSync(new URL("../../fixtures/testnet/demo-token.json", import.meta.url), "utf8"));
const input = { token: demo.token.contractId, sender: demo.accounts.alice.address, destination: demo.accounts.carol.address };

/** A fake RPC answering in call order: supply, balance, frozen, transfer. */
function rpc(transferError?: string) {
  const seen: string[] = [];
  const values = [nativeToScVal(1750n, { type: "i128" }), nativeToScVal(250n, { type: "i128" }), nativeToScVal(true)];
  const fake = (async (url: string, init: RequestInit) => {
    seen.push(`${url} ${(JSON.parse(String(init.body)) as { method: string }).method}`);
    const next = values.shift();
    const result = next ? { latestLedger: 7, results: [{ xdr: next.toXDR("base64") }] } : { latestLedger: 8, ...(transferError ? { error: transferError } : { results: [] }) };
    return new Response(JSON.stringify({ result }));
  }) as typeof fetch;
  return { fake, seen };
}

describe("live testnet tab", () => {
  it("reports a refusal in words, using only simulations against testnet", async () => {
    const { fake, seen } = rpc("HostError: Error(Contract, #302)\nlog");
    assert.deepEqual(await askToken(input, fake), { ledger: 8, canReceive: false, reason: "The destination address is frozen.", balance: "250", frozen: true, totalSupply: "1750" });
    assert.deepEqual([...new Set(seen)], [`${TESTNET_RPC} simulateTransaction`]);
    assert.equal(seen.length, 4);
  });

  it("reports success, and keeps an unknown refusal verbatim", async () => {
    assert.equal((await askToken(input, rpc().fake)).canReceive, true);
    assert.equal((await askToken(input, rpc("HostError: Error(Contract, #999)").fake)).reason, "HostError: Error(Contract, #999)");
  });

  it("refuses something that is not an address before any request", async () => {
    const { fake, seen } = rpc();
    await assert.rejects(() => askToken({ ...input, destination: "SAB" }, fake), /G\.\.\./);
    assert.equal(seen.length, 0);
  });
});

describe("routes", () => {
  it("falls back to a known token and view", () => {
    const tokens = ["demo", "usdy"];
    assert.deepEqual(parseRoute("#/usdy/pack", tokens), { token: "usdy", view: "pack" });
    assert.deepEqual(parseRoute("#/nope/nowhere", tokens), { token: "demo", view: "overview" });
    assert.equal(href(parseRoute("#/demo/check", tokens)), "#/demo/overview");
  });

  it("starts on the asset check, and a link to a checked asset survives a round trip", () => {
    const tokens = ["demo"];
    assert.deepEqual(parseRoute("", tokens), { token: "demo", view: "check", network: "mainnet" });
    assert.equal(href(parseRoute("", tokens)), "#/check");
    const link = "#/check/testnet/ACME:GABC";
    assert.deepEqual(parseRoute(link, tokens), { token: "demo", view: "check", network: "testnet", asset: "ACME:GABC" });
    assert.equal(href(parseRoute(link, tokens)), link);
    assert.equal(parseRoute("#/check/mainnet/%E0%A4%A", tokens).asset, "%E0%A4%A");
  });
});

describe("signed certificate", () => {
  const record = JSON.parse(readFileSync(new URL("../../fixtures/testnet/readiness-certificate.json", import.meta.url), "utf8"));
  const answers = (...results: object[]) =>
    (async () => new Response(JSON.stringify({ result: { latestLedger: 9, ...results.shift() } }))) as unknown as typeof fetch;
  const certificate = nativeToScVal(
    { expires_at: 1_900_000_000n, failed: 6, issued_at: 1n, not_checked: 52, report: Buffer.alloc(32, 7), revoked: false },
    { type: { expires_at: ["symbol", "u64"], failed: ["symbol", "u32"], issued_at: ["symbol", "u64"], not_checked: ["symbol", "u32"], report: ["symbol", "bytes"], revoked: ["symbol"] } },
  ).toXDR("base64");

  it("reads the certificate and says in words why a market refuses", async () => {
    const a = await askCertificate(record, answers({ results: [{ xdr: certificate }] }, { error: "HostError: Error(Contract, #4)\nlog" }, { results: [] }));
    assert.deepEqual([a.certificate.report, a.certificate.failed, a.certificate.notChecked], [`sha256:${"07".repeat(32)}`, 6, 52]);
    assert.match(a.strictMarket ?? "", /more failures/);
    assert.equal(a.testMarket, null);
  });

  it("says so when testnet has no certificate", async () => {
    await assert.rejects(() => askCertificate(record, answers({ results: [] })), /may have been reset/);
  });
});
