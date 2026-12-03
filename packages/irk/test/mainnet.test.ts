// SPDX-License-Identifier: Apache-2.0
// M17, offline: the committed mainnet recordings replay to what they say, and the probes judge a token
// that misbehaves as failing.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";
import { MAINNET_TARGETS, mainnetSimulator, probeSac, replayLibraries, sacId, type Simulate, type Simulated } from "../src/index.ts";

const read = (path: string) => JSON.parse(readFileSync(new URL(`../../../fixtures/mainnet/${path}`, import.meta.url), "utf8"));

describe("recorded mainnet results", () => {
  for (const target of MAINNET_TARGETS) {
    it(`${target.code}: receive verdicts replay from the captured state and agree with the ledger`, async () => {
      const r = read(`${target.id}/receive.json`);
      assert.equal(r.token.contractId, sacId(target));
      for (const c of r.cases) {
        assert.deepEqual(await replayLibraries(target, c.destination, r.sender, r.state), c.libraries);
        for (const l of c.libraries) {
          if (l.verdict !== "unknown") assert.equal(l.verdict === "can_receive", c.ledgerSays.ok, `${l.adapterId} ${c.destination.kind}`);
        }
      }
    });

    it(`${target.code}: the record-date summary names no holder and does not claim completeness`, () => {
      const s = read(`${target.id}/record-date.json`);
      assert.equal(s.network, "public");
      assert.equal(s.status, "unreconciled");
      assert.ok(s.reasons.length > 0);
      assert.doesNotMatch(JSON.stringify({ ...s, asset: "" }), /\b[GC][A-Z2-7]{55}\b/);
    });
  }
});

describe("read-only probes", () => {
  const target = MAINNET_TARGETS[1]!;
  const ok = (value: unknown, extra: Partial<Simulated> = {}): Simulated => ({ ledger: 1, value, authorisers: [], contractEvents: 0, writes: 0, ...extra });
  const refused = (code: number): Simulated => ({ ledger: 1, error: `Error(Contract, #${code})`, contractErrorCode: code, authorisers: [], contractEvents: 0, writes: 0 });
  const honest: Simulate = async (_c, fn, args) => {
    if (fn === "name") return ok(`${target.code}:${target.issuer}`);
    if (fn === "symbol") return ok(target.code);
    if (fn === "decimals") return ok(7);
    if (fn === "balance") return ok(0n);
    if (fn === "approve") return ok(undefined, { authorisers: [target.issuer], writes: 1 });
    return refused((args[2] as bigint) < 0n ? 8 : 10);
  };
  const failed = async (simulate: Simulate) => (await probeSac(target, MAINNET_TARGETS[0]!.issuer, simulate)).filter((p) => p.status === "fail").map((p) => p.id);

  it("a conforming token passes what can be observed; the rest is not checked, with a reason", async () => {
    const probes = await probeSac(target, MAINNET_TARGETS[0]!.issuer, honest);
    assert.deepEqual([probes.filter((p) => p.status === "pass").length, probes.filter((p) => p.status === "fail").length, probes.length], [6, 0, 22]);
    assert.ok(probes.every((p) => p.detail.length > 0));
  });

  it("a refusal for authorisation does not count as the balance check", async () => {
    const gated: Simulate = async (c, fn, args, source) => (fn === "transfer" && (args[2] as bigint) > 0n ? refused(11) : honest(c, fn, args, source));
    const probe = (await probeSac(target, MAINNET_TARGETS[0]!.issuer, gated)).find((p) => p.id === "IV-S41-04")!;
    assert.equal(probe.status, "not-checked");
  });

  it("each misbehaviour fails its own invariant", async () => {
    const but = (name: string, answer: Simulated): Simulate => async (c, fn, args, source) => (fn === name ? answer : honest(c, fn, args, source));
    assert.deepEqual(await failed(but("decimals", ok(6))), ["IV-S41-19"]);
    assert.deepEqual(await failed(but("balance", ok(5n))), ["IV-S41-18"]);
    assert.deepEqual(await failed(but("symbol", ok(target.code, { writes: 1 }))), ["IV-S41-22"]);
    assert.deepEqual(await failed(but("approve", ok(undefined, { authorisers: [] }))), ["IV-S41-17"]);
    assert.deepEqual(await failed(but("transfer", ok(undefined))), ["IV-S41-04", "IV-S41-05"]);
  });

  it("the simulator can only simulate: it sends one RPC read method to one endpoint", async () => {
    const seen: string[] = [];
    const fake = (async (url: string, init: RequestInit) => {
      seen.push(`${init.method} ${url} ${(JSON.parse(String(init.body)) as { method: string }).method}`);
      return new Response(JSON.stringify({ result: { latestLedger: 9, error: "HostError: Error(Contract, #8)\nmore" } }));
    }) as typeof fetch;
    const got = await mainnetSimulator(fake, 0)(sacId(target), "decimals", [], target.issuer);
    assert.equal(got.contractErrorCode, 8);
    assert.deepEqual(seen, ["POST https://mainnet.sorobanrpc.com simulateTransaction"]);
  });
});
