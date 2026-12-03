// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { Keypair, MuxedAccount, Account, StrKey } from "@stellar/stellar-sdk";
import { ENDPOINTS } from "../src/asset/inspect.ts";
import { MAX_ADDRESSES, checkReceivers, parseAddresses } from "../src/asset/receive.ts";

const key = (n: number) => Keypair.fromRawEd25519Seed(Buffer.alloc(32, n)).publicKey();
const [ISSUER, HOLDER] = [key(1), key(2)];
const CONTRACT = StrKey.encodeContract(Buffer.alloc(32, 3));
const asset = { network: "testnet" as const, code: "ACME", issuer: ISSUER, contractStatus: "issuer" as const };

const line = (over: Record<string, unknown> = {}) => ({ asset_type: "credit_alphanum4", asset_code: "ACME", asset_issuer: ISSUER, balance: "5.0000000", limit: "100.0000000", buying_liabilities: "0.0000000", is_authorized: true, is_authorized_to_maintain_liabilities: true, ...over });

interface World {
  account?: { balances?: unknown[]; data?: Record<string, string> } | null;
  horizonStatus?: number;
  deployed?: boolean;
  simulationError?: string;
}

function world(w: World = {}) {
  const seen: string[] = [];
  const fake = (async (input: string, init?: RequestInit) => {
    const url = String(input);
    const method = init?.body ? (JSON.parse(String(init.body)) as { method: string }).method : "GET";
    seen.push(`${method} ${url}`);
    if (method === "getLedgerEntries") return new Response(JSON.stringify({ result: { entries: w.deployed === false ? [] : [{ xdr: "AA==" }] } }));
    if (method === "simulateTransaction") return new Response(JSON.stringify({ result: { latestLedger: 1, ...(w.simulationError ? { error: w.simulationError } : { results: [] }) } }));
    if (w.horizonStatus) return new Response("", { status: w.horizonStatus });
    if (w.account === null) return new Response("{}", { status: 404 });
    return new Response(JSON.stringify({ balances: [line()], data: {}, ...w.account }));
  }) as typeof fetch;
  return { fake, seen };
}

const one = async (address: string, w?: World, over: Partial<Parameters<typeof checkReceivers>[0]> = {}) => (await checkReceivers({ ...asset, ...over, addresses: [address] }, world(w).fake))[0]!;

describe("parseAddresses", () => {
  it("splits on lines, commas and spaces and drops repeats", () => {
    assert.deepEqual(parseAddresses(` ${HOLDER},\n${CONTRACT}  ${HOLDER}\n`), [HOLDER, CONTRACT]);
  });
  it("asks for at least one and at most the limit", () => {
    assert.throws(() => parseAddresses("  \n "), /at least one/);
    assert.throws(() => parseAddresses(Array.from({ length: MAX_ADDRESSES + 1 }, (_, i) => `x${i}`).join(" ")), /at most/);
  });
});

describe("account addresses", () => {
  it("can receive with an authorised line that has room", async () => {
    assert.equal((await one(HOLDER)).answer, "yes");
  });
  it("gives the reason for each refusal", async () => {
    const cases: [World, RegExp][] = [
      [{ account: null }, /does not exist/],
      [{ account: { balances: [] } }, /not added this asset/],
      [{ account: { balances: [line({ asset_issuer: HOLDER })] } }, /not added this asset/],
      [{ account: { balances: [line({ is_authorized: false, is_authorized_to_maintain_liabilities: false })] } }, /not approved/],
      [{ account: { balances: [line({ is_authorized: false })] } }, /limited/],
      [{ account: { balances: [line({ balance: "99.0000000", buying_liabilities: "1.0000000" })] } }, /limit is full/],
    ];
    for (const [w, reason] of cases) {
      const r = await one(HOLDER, w);
      assert.equal(r.answer, "no", String(reason));
      assert.match(r.detail, reason);
    }
  });
  it("mentions a required memo", async () => {
    assert.match((await one(HOLDER, { account: { data: { "config.memo_required": "MQ==" } } })).detail, /memo/);
  });
  it("knows the issuer needs no line", async () => {
    const r = await one(ISSUER, { account: { balances: [] } });
    assert.equal(r.answer, "yes");
    assert.match(r.detail, /issuer/);
  });
  it("checks the account behind a muxed address", async () => {
    const muxed = new MuxedAccount(new Account(HOLDER, "0"), "7").accountId();
    const { fake, seen } = world();
    const [r] = await checkReceivers({ ...asset, addresses: [muxed] }, fake);
    assert.equal(r!.answer, "yes");
    assert.match(r!.detail, new RegExp(HOLDER));
    assert.deepEqual(seen, [`GET ${ENDPOINTS.testnet.horizon}/accounts/${HOLDER}`]);
  });
  it("is not checked, not refused, when the read fails", async () => {
    assert.equal((await one(HOLDER, { horizonStatus: 429 })).answer, "unknown");
  });
});

describe("contract addresses", () => {
  it("asks the ledger by simulation, and only reads", async () => {
    const { fake, seen } = world();
    const [r] = await checkReceivers({ ...asset, addresses: [CONTRACT] }, fake);
    assert.equal(r!.answer, "yes");
    assert.deepEqual(seen.map((s) => s.split(" ")[0]), ["getLedgerEntries", "simulateTransaction"]);
  });
  it("reports a contract that is not approved", async () => {
    assert.equal((await one(CONTRACT, { simulationError: "HostError: Error(Contract, #11)" })).answer, "no");
  });
  it("does not call an unexplained refusal a no", async () => {
    const r = await one(CONTRACT, { simulationError: "HostError: Error(Storage, MissingValue)" });
    assert.equal(r.answer, "unknown");
    assert.match(r.detail, /MissingValue/);
  });
  it("does not say yes to an address with no contract behind it", async () => {
    assert.equal((await one(CONTRACT, { deployed: false })).answer, "unknown");
  });
  it("is not checked when the asset has no contract form", async () => {
    const { fake, seen } = world();
    const [r] = await checkReceivers({ ...asset, contractStatus: "not-deployed", addresses: [CONTRACT] }, fake);
    assert.equal(r!.answer, "unknown");
    assert.equal(seen.length, 0);
  });
});

describe("anything else", () => {
  it("is not checked and never sent anywhere", async () => {
    const { fake, seen } = world();
    const [r] = await checkReceivers({ ...asset, addresses: ["SAAAA"] }, fake);
    assert.equal(r!.answer, "unknown");
    assert.match(r!.detail, /not a Stellar address/);
    assert.equal(seen.length, 0);
  });
});
