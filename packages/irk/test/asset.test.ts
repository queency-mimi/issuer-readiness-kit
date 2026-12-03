// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { Address, Keypair, StrKey, xdr } from "@stellar/stellar-sdk";
import { ENDPOINTS, inspectAsset, parseAsset, type Power } from "../src/asset/inspect.ts";

const ISSUER = Keypair.fromRawEd25519Seed(Buffer.alloc(32, 1)).publicKey();
const OTHER = Keypair.fromRawEd25519Seed(Buffer.alloc(32, 2)).publicKey();
const ADMIN_CONTRACT = StrKey.encodeContract(Buffer.alloc(32, 3));

interface World {
  flags?: Partial<Record<"auth_required" | "auth_revocable" | "auth_immutable" | "auth_clawback_enabled", boolean>>;
  thresholds?: [number, number, number];
  signers?: { key: string; weight: number; type?: string }[];
  homeDomain?: string;
  toml?: string | null;
  admin?: string | null | "rpc-down";
  noAsset?: boolean;
}

/** A fake Horizon, RPC and issuer website, recording every request. */
function world(w: World = {}) {
  const seen: { url: string; method: string; rpc?: string }[] = [];
  const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });
  const fake = (async (input: string, init?: RequestInit) => {
    const url = String(input);
    const rpc = init?.body ? (JSON.parse(String(init.body)) as { method: string }).method : undefined;
    seen.push({ url, method: init?.method ?? "GET", ...(rpc ? { rpc } : {}) });
    if (url.endsWith("/.well-known/stellar.toml")) return w.toml == null ? new Response("", { status: 404 }) : new Response(w.toml);
    if (rpc) {
      if (w.admin === "rpc-down") return new Response("", { status: 503 });
      if (w.admin === null) return json({ result: { latestLedger: 9, entries: [] } });
      return json({ result: { latestLedger: 9, entries: [{ xdr: instance(w.admin ?? ISSUER) }] } });
    }
    if (url.includes("/ledgers?")) return json({ _embedded: { records: [{ sequence: 123 }] } });
    if (url.includes("/assets?")) return json({ _embedded: { records: w.noAsset ? [] : [{ asset_code: "ACME" }] } });
    if (url.includes(`/accounts/${ISSUER}`)) {
      const [low, med, high] = w.thresholds ?? [0, 0, 0];
      return json({
        home_domain: w.homeDomain,
        flags: { auth_required: false, auth_revocable: false, auth_immutable: false, auth_clawback_enabled: false, ...w.flags },
        thresholds: { low_threshold: low, med_threshold: med, high_threshold: high },
        signers: (w.signers ?? [{ key: ISSUER, weight: 1 }]).map((s) => ({ type: "ed25519_public_key", ...s })),
      });
    }
    return json({}, 404);
  }) as typeof fetch;
  return { fake, seen };
}

/** A Stellar Asset Contract instance entry holding only an admin. */
function instance(admin: string): string {
  const X = xdr as any; // eslint-disable-line
  const storage = [new X.ScMapEntry({ key: xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("Admin")]), val: new Address(admin).toScVal() })];
  const val = X.ScVal.scvContractInstance(new X.ScContractInstance({ executable: X.ContractExecutable.contractExecutableStellarAsset(), storage }));
  const entry = new X.ContractDataEntry({ ext: X.ExtensionPoint.v0(), contract: new Address(ADMIN_CONTRACT).toScAddress(), key: X.ScVal.scvLedgerKeyContractInstance(), durability: X.ContractDataDurability.persistent, val });
  return X.LedgerEntryData.contractData(entry).toXDR("base64");
}

const inspect = (w?: World) => inspectAsset({ network: "mainnet", code: "ACME", issuer: ISSUER }, world(w).fake);
const power = (powers: Power[], id: Power["id"]) => powers.find((p) => p.id === id)!;
const answers = (powers: Power[]) => Object.fromEntries(powers.map((p) => [p.id, p.answer]));

describe("parseAsset", () => {
  it("accepts CODE:ISSUER and the explorer form", () => {
    assert.deepEqual(parseAsset(` ACME:${ISSUER} `), { code: "ACME", issuer: ISSUER });
    assert.deepEqual(parseAsset(`ACME-${ISSUER}-1`), { code: "ACME", issuer: ISSUER });
  });
  it("explains what is wrong", () => {
    for (const bad of ["", "ACME", "XLM", `ACME:${ISSUER.slice(0, -1)}A`, `TOOLONGASSETCODE:${ISSUER}`]) {
      assert.throws(() => parseAsset(bad), /CODE:ISSUER/, bad);
    }
  });
});

describe("what the issuer can do", () => {
  it("an ordinary one-key issuer can create supply and change settings, not freeze", async () => {
    const r = await inspect();
    assert.deepEqual(answers(r.powers), { freeze: "no", "take-back": "no", approve: "no", create: "yes", change: "yes" });
    assert.equal(r.oneKeyAlone, true);
    assert.equal(r.ledger, 123);
  });

  it("reads the flags", async () => {
    const r = await inspect({ flags: { auth_required: true, auth_revocable: true, auth_clawback_enabled: true } });
    assert.deepEqual(answers(r.powers), { freeze: "yes", "take-back": "yes", approve: "yes", create: "yes", change: "yes" });
  });

  it("a locked issuer can do nothing, whatever the flags say", async () => {
    const r = await inspect({ flags: { auth_revocable: true, auth_clawback_enabled: true }, signers: [{ key: ISSUER, weight: 0 }] });
    assert.deepEqual(answers(r.powers), { freeze: "no", "take-back": "no", approve: "no", create: "no", change: "no" });
    assert.equal(r.oneKeyAlone, false);
    assert.deepEqual(r.levels.map((l) => l.reach), ["no", "no", "no"]);
  });

  it("needs two keys when the thresholds say so", async () => {
    const r = await inspect({ thresholds: [2, 2, 2], signers: [{ key: ISSUER, weight: 1 }, { key: OTHER, weight: 1 }] });
    assert.equal(r.oneKeyAlone, false);
    assert.equal(power(r.powers, "create").answer, "yes");
    assert.deepEqual(r.levels.map((l) => [l.needed, l.oneKeyAlone]), [[2, false], [2, false], [2, false]]);
  });

  it("does not call an account locked while a pre-authorised transaction is waiting", async () => {
    const r = await inspect({ signers: [{ key: ISSUER, weight: 0 }, { key: "T".padEnd(56, "A"), weight: 1, type: "preauth_tx" }] });
    assert.equal(power(r.powers, "create").answer, "unknown");
  });

  it("says when another party administers the contract form", async () => {
    const r = await inspect({ admin: ADMIN_CONTRACT, signers: [{ key: ISSUER, weight: 0 }] });
    assert.deepEqual(r.contract, { id: r.contract.id, status: "other", admin: ADMIN_CONTRACT });
    assert.equal(power(r.powers, "create").answer, "unknown");
    assert.match(power(r.powers, "create").detail, new RegExp(ADMIN_CONTRACT));
  });

  it("does not claim a locked issuer ends supply when the contract could not be read", async () => {
    const r = await inspect({ admin: "rpc-down", signers: [{ key: ISSUER, weight: 0 }] });
    assert.equal(r.contract.status, "unknown");
    assert.equal(power(r.powers, "create").answer, "unknown");
  });

  it("treats a missing contract as nothing extra", async () => {
    const r = await inspect({ admin: null, signers: [{ key: ISSUER, weight: 0 }] });
    assert.equal(r.contract.status, "not-deployed");
    assert.equal(power(r.powers, "create").answer, "no");
  });
});

describe("identity", () => {
  const listed = `[[CURRENCIES]]\ncode = "ACME"\nissuer = "${ISSUER}"\n`;
  const result = async (w: World) => (await inspect(w)).identity.result;
  it("passes only when the website lists the account", async () => {
    assert.equal(await result({ homeDomain: "acme.example.com", toml: listed }), "pass");
    assert.equal(await result({ homeDomain: "acme.example.com", toml: `ACCOUNTS = ["${ISSUER}"]` }), "pass");
    assert.equal(await result({ homeDomain: "acme.example.com", toml: `ACCOUNTS = ["${OTHER}"]` }), "fail");
  });
  it("is not checked when there is nothing to read", async () => {
    assert.equal(await result({}), "not-checked");
    assert.equal(await result({ homeDomain: "acme.example.com", toml: null }), "not-checked");
    assert.equal(await result({ homeDomain: "acme.example.com", toml: "not = = toml" }), "not-checked");
  });
  it("never fetches a home domain that is not a plain host name", async () => {
    for (const homeDomain of ["localhost", "127.0.0.1", "evil.example.com/path", "a.example.com:8080"]) {
      const { fake, seen } = world({ homeDomain, toml: listed });
      const r = await inspectAsset({ network: "mainnet", code: "ACME", issuer: ISSUER }, fake);
      assert.equal(r.identity.result, "not-checked", homeDomain);
      assert.equal(seen.some((s) => s.url.includes("stellar.toml")), false, homeDomain);
    }
  });
});

describe("requests", () => {
  it("only reads, from the chosen network", async () => {
    const { fake, seen } = world({ homeDomain: "acme.example.com", toml: "" });
    await inspectAsset({ network: "testnet", code: "ACME", issuer: ISSUER }, fake);
    for (const s of seen) {
      if (s.rpc) assert.deepEqual([s.url, s.rpc], [ENDPOINTS.testnet.rpc, "getLedgerEntries"]);
      else {
        assert.equal(s.method, "GET");
        assert.ok(s.url.startsWith(ENDPOINTS.testnet.horizon) || s.url === "https://acme.example.com/.well-known/stellar.toml", s.url);
      }
    }
  });
  it("says so when the asset is not there", async () => {
    await assert.rejects(() => inspect({ noAsset: true }), /No asset ACME from this issuer/);
  });
});
