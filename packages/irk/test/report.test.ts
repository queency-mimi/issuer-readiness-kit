// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { Keypair } from "@stellar/stellar-sdk";
import { checkBehaviour } from "../src/asset/behaviour.ts";
import { ENDPOINTS, type AssetReport } from "../src/asset/inspect.ts";
import { MAX_LISTED, readHolders } from "../src/asset/holders.ts";
import { recorder, renderAssetHtml, seal, verifyAssetReport, type ReportBody } from "../src/asset/report.ts";

const key = (n: number) => Keypair.fromRawEd25519Seed(Buffer.alloc(32, n)).publicKey();
const [ISSUER, A, B] = [key(1), key(2), key(3)];
const asset = { network: "testnet" as const, code: "ACME", issuer: ISSUER };
const HORIZON = ENDPOINTS.testnet.horizon;
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });

function horizon(opts: { accounts?: number; balances?: [string, string][]; contracts?: string; next?: string } = {}) {
  const balances = opts.balances ?? [[A, "75.0000000"], [B, "15.0000000"]];
  const seen: string[] = [];
  const fake = (async (input: string) => {
    const url = String(input);
    seen.push(url);
    if (url.includes("/assets?")) {
      return json({ _embedded: { records: [{ accounts: { authorized: opts.accounts ?? balances.length, authorized_to_maintain_liabilities: 0, unauthorized: 0 }, balances: { authorized: "90.0000000", authorized_to_maintain_liabilities: "0.0000000", unauthorized: "0.0000000" }, num_contracts: 1, contracts_amount: opts.contracts ?? "10.0000000", num_liquidity_pools: 0, liquidity_pools_amount: "0.0000000", num_claimable_balances: 0, claimable_balances_amount: "0.0000000" }] } });
    }
    const records = balances.map(([id, balance]) => ({ id, balances: [{ asset_code: "ACME", asset_issuer: ISSUER, balance }] }));
    return json({ _embedded: { records }, _links: { next: { href: opts.next ?? `${HORIZON}/accounts?cursor=x` } } });
  }) as typeof fetch;
  return { fake, seen };
}

describe("who holds it now", () => {
  it("adds up supply, names what sits outside accounts, and gives shares without addresses", async () => {
    const { holders, someHolder } = await readHolders(asset, horizon().fake);
    assert.equal(holders.supply.total, "100.0000000");
    assert.equal(holders.supply.inContracts, "10.0000000");
    assert.deepEqual(holders.listed, { status: "complete", result: "pass", detail: holders.listed.detail, withBalance: 2, largest: "75.00%", largestTen: "90.00%" });
    assert.equal(someHolder, A);
    assert.doesNotMatch(JSON.stringify(holders), new RegExp(`${A}|${B}`));
  });
  it("does not pass a list that fails to add up", async () => {
    const { holders } = await readHolders(asset, horizon({ balances: [[A, "75.0000000"]] }).fake);
    assert.equal(holders.listed.result, "not-checked");
    assert.match(holders.listed.detail, /differ/);
    assert.equal(holders.listed.largest, undefined);
  });
  it("does not list an asset with too many holders", async () => {
    const { fake, seen } = horizon({ accounts: MAX_LISTED + 1 });
    const { holders, someHolder } = await readHolders(asset, fake);
    assert.equal(holders.listed.status, "too-many");
    assert.equal(someHolder, A);
    assert.equal(seen.length, 2);
  });
  it("never follows a next link away from Horizon", async () => {
    const full = Array.from({ length: 200 }, (_, i): [string, string] => [i === 0 ? A : B, "0.4500000"]);
    const { fake, seen } = horizon({ balances: full, next: "https://elsewhere.example.com/accounts" });
    const { holders } = await readHolders(asset, fake);
    assert.equal(holders.listed.result, "not-checked");
    assert.ok(seen.every((u) => u.startsWith(HORIZON)));
  });
});

describe("behaviour", () => {
  it("is not checked without a contract form or another account to ask as", async () => {
    const none = (async () => assert.fail("no request expected")) as unknown as typeof fetch;
    for (const input of [{ contractStatus: "not-deployed" as const, otherAccount: A }, { contractStatus: "issuer" as const, otherAccount: undefined }]) {
      const b = await checkBehaviour({ ...asset, ...input }, none);
      assert.equal(b.status, "not-checked");
      assert.deepEqual(b.probes, []);
    }
  });
  it("is not checked, never failed, when the network cannot answer", async () => {
    const down = (async () => new Response("", { status: 503 })) as unknown as typeof fetch;
    const b = await checkBehaviour({ ...asset, contractStatus: "issuer", otherAccount: A }, down);
    assert.equal(b.status, "not-checked");
    assert.match(b.reason!, /503/);
  });
  it("is not checked when the contract itself does not answer", async () => {
    const dead = (async () => json({ result: { latestLedger: 1, error: "HostError: Error(Storage, MissingValue)" } })) as unknown as typeof fetch;
    const b = await checkBehaviour({ ...asset, contractStatus: "unknown", otherAccount: A }, dead);
    assert.equal(b.status, "not-checked");
    assert.match(b.reason!, /MissingValue/);
  });
});

const body: ReportBody = {
  asset: {
    asset: { code: "ACME", issuer: ISSUER }, network: "testnet", ledger: 5, readAt: "2026-12-03T00:00:00.000Z", homeDomain: null,
    identity: { result: "not-checked", detail: "<script>alert(1)</script>" },
    contract: { id: "C", status: "issuer", admin: ISSUER }, keys: 1, levels: [], oneKeyAlone: true, powers: [],
  } satisfies AssetReport,
  behaviour: { status: "not-checked", reason: "none", probes: [], notRead: 16 },
  holders: null,
  wallets: null,
  sources: [{ request: "GET x", status: 200, sha256: "sha256:0", body: "{}" }],
};

describe("saved report", () => {
  it("verifies as sealed and fails when changed", async () => {
    const sources = [{ request: "GET x", status: 200, sha256: (await record("{}", true))[0]!.sha256, body: "{}" }];
    const report = seal({ ...body, sources }, "2026-12-03T00:00:00.000Z");
    assert.deepEqual(verifyAssetReport(report), []);
    assert.match(report.banner, /DTC-shaped, not DTC-certified/);
    assert.match(verifyAssetReport({ ...report, generatedAt: "2027-01-01T00:00:00.000Z" }).join(), /altered/);
    const resealed = seal({ ...body, sources: [{ ...sources[0]!, body: "{ }" }] }, report.generatedAt);
    assert.match(verifyAssetReport(resealed).join(), /GET x/);
  });
  it("escapes everything in the page it renders", () => {
    const html = renderAssetHtml(seal(body, "2026-12-03T00:00:00.000Z"));
    assert.doesNotMatch(html, /<script/);
    assert.match(html, /&lt;script&gt;/);
    assert.match(html, /sha256:/);
  });
});

async function record(text: string, keep: boolean) {
  const r = recorder((async () => new Response(text)) as unknown as typeof fetch, keep);
  assert.equal(await (await r.fetch("https://a.example.com/x")).text(), text);
  return r.sources;
}

describe("recorder", () => {
  it("hands the answer on and keeps it with its hash", async () => {
    const [s] = await record("hello", true);
    assert.equal(s!.request, "GET https://a.example.com/x");
    assert.equal(s!.body, "hello");
    assert.match(s!.sha256, /^sha256:[0-9a-f]{64}$/);
  });
  it("keeps only the hash when the answer names people", async () => {
    assert.equal((await record("hello", false))[0]!.body, undefined);
    const r = recorder((async () => new Response("x")) as unknown as typeof fetch, true);
    await r.fetch(`${HORIZON}/accounts?asset=ACME:${ISSUER}&limit=200`);
    assert.equal(r.sources[0]!.body, undefined);
  });
  it("tries a dropped connection again", async () => {
    let calls = 0;
    const r = recorder((async () => {
      if (++calls < 2) throw new TypeError("fetch failed");
      return new Response("ok");
    }) as unknown as typeof fetch, true);
    assert.equal(await (await r.fetch("https://a.example.com/x")).text(), "ok");
    assert.equal(calls, 2);
  });
});
