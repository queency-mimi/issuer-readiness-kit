// SPDX-License-Identifier: Apache-2.0
// Deploys the certificate contract and two demo markets on TESTNET, runs the whole story once with the
// kit's demo token, and records it in fixtures/testnet/readiness-certificate.json.
//
//   pnpm certificate:record           refuses to replace an existing record
//   pnpm certificate:record --force   new keys, new contracts, new record (after a testnet reset)
//
// Build the contracts first: (cd contracts/readiness-certificate && stellar contract build && stellar contract build --package sik-demo-listing)
// The reviewer's throwaway key is written only to the git-ignored .cache/ with mode 0600.
import { createHash, randomBytes } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { readDemoToken } from "@sik/demo-token";
import { address, fund, invoke, send, testnetServer } from "@sik/demo-token/chain";
import { Address, Keypair, nativeToScVal, Operation, xdr } from "@stellar/stellar-sdk";
import { RECORD_PATH, REFUSALS, submitRefusedListing, type CertificateRecord, type Deployed } from "../src/certificate/index.ts";
import { verifyPack } from "../src/pack/build.ts";
import type { EvidencePack } from "../src/pack/types.ts";

const root = new URL("../../../", import.meta.url);
const PACK = "fixtures/packs/demo/pack.json";
const VALID_SECS = 90 * 24 * 60 * 60;
const SHORT_SECS = 5;
const keysPath = fileURLToPath(new URL(".cache/testnet/readiness-certificate.keys.json", root));

if (existsSync(RECORD_PATH) && !process.argv.includes("--force")) {
  console.error(`${RECORD_PATH} exists; pass --force to record a new run`);
  process.exit(1);
}

const pack = JSON.parse(readFileSync(new URL(PACK, root), "utf8")) as EvidencePack;
const problems = verifyPack(pack);
if (problems.length) throw new Error(problems.join("; "));
const token = readDemoToken().token.contractId;
if (pack.token.contractId !== token) throw new Error("the pack is about another token");

const server = testnetServer();
const reviewer = Keypair.random();
mkdirSync(dirname(keysPath), { recursive: true, mode: 0o700 });
writeFileSync(keysPath, `${JSON.stringify({ reviewer: reviewer.secret() }, null, 2)}\n`, { mode: 0o600 });
await fund(server, reviewer.publicKey());

async function upload(name: string): Promise<string> {
  const wasm = readFileSync(new URL(`contracts/readiness-certificate/target/wasm32v1-none/release/${name}.wasm`, root));
  await send(server, reviewer, Operation.uploadContractWasm({ wasm }));
  return createHash("sha256").update(wasm).digest("hex");
}
async function create(wasmSha256: string, constructorArgs: xdr.ScVal[]): Promise<Deployed> {
  const op = Operation.createCustomContract({ address: new Address(reviewer.publicKey()), wasmHash: Buffer.from(wasmSha256, "hex"), salt: randomBytes(32), constructorArgs });
  const done = await send(server, reviewer, op);
  return { contractId: String(done.returnValue), wasmSha256 };
}

const certificates = await create(await upload("sik_readiness_certificate"), []);
const marketWasm = await upload("sik_demo_listing");
const market = async (maxFailed: number) => {
  const rules = xdr.ScVal.scvMap(
    [
      ["certificates", address(certificates.contractId)] as const,
      ["max_failed", nativeToScVal(maxFailed, { type: "u32" })] as const,
      ["reviewer", address(reviewer.publicKey())] as const,
    ].map(([key, val]) => new xdr.ScMapEntry({ key: xdr.ScVal.scvSymbol(key), val })),
  );
  return { ...(await create(marketWasm, [rules])), maxFailed };
};
const strictMarket = await market(0);
const testMarket = await market(pack.summary.fail);

const steps: CertificateRecord["steps"] = [];
const note = (title: string, result: string, hash: string) => {
  steps.push({ title, result, hash });
  console.log(`${title}: ${result}\n     ${hash}`);
};
const refused = async (title: string, on: Deployed, expected: number) => {
  const r = await submitRefusedListing(server, reviewer, { certificates, market: on, reviewer: reviewer.publicKey(), token });
  if (r.code !== expected) throw new Error(`${title}: refused with ${r.code}, expected ${expected}`);
  note(title, `Refused: ${REFUSALS[expected]}`, r.hash);
};
const certify = (secs: number) =>
  invoke(
    server,
    reviewer,
    certificates.contractId,
    "certify",
    address(reviewer.publicKey()),
    address(token),
    xdr.ScVal.scvBytes(Buffer.from(pack.packHash.slice("sha256:".length), "hex")),
    nativeToScVal(pack.summary.fail, { type: "u32" }),
    nativeToScVal(pack.summary.notChecked, { type: "u32" }),
    nativeToScVal(secs, { type: "u64" }),
  );

await refused("The token asks for a listing with no certificate", testMarket, 1);
await certify(SHORT_SECS);
await new Promise((r) => setTimeout(r, (SHORT_SECS + 10) * 1000));
await refused("The token asks again with a certificate that has run out", testMarket, 3);
note("The reviewer signs the exact report", `Signed for 90 days, with its ${pack.summary.fail} failures on record`, (await certify(VALID_SECS)).hash);
await refused("A market that accepts no failures", strictMarket, 4);
note("A test market that accepts the known failures", "Listed", (await invoke(server, reviewer, testMarket.contractId, "list", address(token))).hash);
note("The reviewer takes the certificate back", "Revoked", (await invoke(server, reviewer, certificates.contractId, "revoke", address(reviewer.publicKey()), address(token))).hash);
await refused("The same test market, after that", testMarket, 2);
note("The reviewer signs again", "Signed for 90 days", (await certify(VALID_SECS)).hash);

const record: CertificateRecord = {
  schema: "sik.readiness-certificate-run/1",
  disclaimer: "Testnet demonstration. The reviewer is this project, not an independent auditor. Not audited, not an approval.",
  network: "testnet",
  capturedAt: new Date().toISOString(),
  certificates,
  strictMarket,
  testMarket,
  reviewer: { address: reviewer.publicKey(), note: "A throwaway key this project made. No outside reviewer has signed a certificate yet." },
  token,
  report: { path: PACK, hash: pack.packHash, failed: pack.summary.fail, notChecked: pack.summary.notChecked },
  steps,
};
writeFileSync(RECORD_PATH, `${JSON.stringify(record, null, 2)}\n`);
console.log(`wrote ${RECORD_PATH}`);
