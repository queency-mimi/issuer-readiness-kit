// SPDX-License-Identifier: Apache-2.0
// SEP-8 discovery over synthetic answers (no network). The approval server must never be contacted.
import assert from "node:assert/strict";
import { test } from "node:test";
import { Keypair } from "@stellar/stellar-sdk";
import { discoverSep8 } from "../src/sep8/discover.ts";

const issuer = Keypair.random().publicKey();
const asset = { code: "REG", issuer };
const toml = (extra: string) => `VERSION="2.7.0"\n[[CURRENCIES]]\ncode="REG"\nissuer="${issuer}"\n${extra}`;
const regulated = toml('regulated=true\napproval_server="https://approve.example.invalid/tx"\napproval_criteria="KYC"\n');

function world(options: { domain?: string; flags?: Record<string, boolean>; toml?: string }) {
  const calls: { url: string; method: string }[] = [];
  const fetchImpl = (async (url: string, init: RequestInit) => {
    calls.push({ url, method: init.method ?? "GET" });
    if (url.includes("/accounts/")) return Response.json({ home_domain: options.domain, flags: options.flags ?? {} });
    return options.toml === undefined ? new Response("", { status: 404 }) : new Response(options.toml);
  }) as unknown as typeof fetch;
  return { calls, run: () => discoverSep8(asset, { network: "testnet", fetchImpl }) };
}

const sep8Flags = { auth_required: true, auth_revocable: true };

test("a regulated asset is reported from two GETs and nothing else", async () => {
  const w = world({ domain: "issuer.example.com", flags: sep8Flags, toml: regulated });
  const r = await w.run();
  assert.equal(r.status, "regulated");
  assert.equal(r.approvalServer, "https://approve.example.invalid/tx");
  assert.deepEqual(w.calls.map((c) => c.method), ["GET", "GET"]);
  assert.ok(w.calls.every((c) => !c.url.startsWith("https://approve.")), "the approval server was contacted");
  assert.match(r.notes.join(" "), /does not identify who the issuer is/);
});

test("regulated without what SEP-8 requires is incomplete", async () => {
  const noFlags = await world({ domain: "issuer.example.com", toml: regulated }).run();
  assert.equal(noFlags.status, "incomplete");
  assert.match(noFlags.notes.join(" "), /AUTH_REQUIRED.*AUTH_REVOCABLE/);
  const noServer = await world({ domain: "issuer.example.com", flags: sep8Flags, toml: toml("regulated=true\n") }).run();
  assert.equal(noServer.status, "incomplete");
});

test("listed without the mark, not listed, no domain, odd domain, no toml", async () => {
  assert.equal((await world({ domain: "issuer.example.com", toml: toml("") }).run()).status, "not-regulated");
  for (const o of [
    { domain: "issuer.example.com", toml: `[[CURRENCIES]]\ncode="REG"\nissuer="${Keypair.random().publicKey()}"\nregulated=true\n` },
    { toml: regulated },
    { domain: "evil.example.com/path?x=", toml: regulated },
    { domain: "issuer.example.com" },
    { domain: "issuer.example.com", toml: "not = = toml" },
  ]) assert.equal((await world(o).run()).status, "undetermined", JSON.stringify(o).slice(0, 60));
});

test("a malformed asset is refused before any request", async () => {
  await assert.rejects(discoverSep8({ code: "REG", issuer: "GNOT" }, { network: "testnet", fetchImpl: (() => assert.fail("requested")) as unknown as typeof fetch }), /CODE:G/);
});
