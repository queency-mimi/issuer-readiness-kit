#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
// irk readiness: the five checks for one built-in token, written as one sealed evidence pack, from files.
// irk asset: any classic asset read from public data now, written as one sealed report. Reads only.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { assertNoSecrets } from "@sik/preflight-harness";
import { readDetails } from "./asset/details.ts";
import { inspectAsset, parseAsset } from "./asset/inspect.ts";
import { checkReceivers, parseAddresses } from "./asset/receive.ts";
import { SCHEMA, recorder, renderAssetHtml, seal, verifyAssetReport } from "./asset/report.ts";
import { retryingFetch } from "./mainnet/rpc.ts";
import { TOKEN_IDS, buildPack, verifyPack } from "./pack/build.ts";
import { renderHtml } from "./pack/html.ts";

const USAGE = `irk (issuer readiness kit)

  irk readiness [--token ${TOKEN_IDS.join("|")}] [--out DIR] [--generated-at ISO]
  irk asset CODE:ISSUER [--network mainnet|testnet] [--wallets "G... C..."] [--out DIR]
  irk verify FILE.json

Exit: 0 ok; 1 discrepancies (readiness), a file that does not verify, or a failed read (asset); 2 usage error.`;

export async function run(argv: string[]): Promise<number> {
  const { values, positionals } = parseArgs({ args: argv, allowPositionals: true, options: { token: { type: "string" }, network: { type: "string" }, wallets: { type: "string" }, out: { type: "string" }, "generated-at": { type: "string" }, help: { type: "boolean" } } });
  const [command, file] = positionals;
  if (values.help || !command) {
    process.stdout.write(`${USAGE}\n`);
    return values.help ? 0 : 2;
  }
  if (command === "readiness") {
    const tokenId = values.token ?? "demo";
    if (!TOKEN_IDS.includes(tokenId)) {
      process.stderr.write(`unknown token ${tokenId}\n${USAGE}\n`);
      return 2;
    }
    const pack = await buildPack(tokenId, { generatedAt: values["generated-at"] ?? new Date().toISOString() });
    const dir = resolve(values.out ?? join("out", "readiness", tokenId));
    mkdirSync(dir, { recursive: true });
    for (const [name, text] of [["pack.json", `${JSON.stringify(pack, null, 2)}\n`], ["pack.html", renderHtml(pack)]] as const) {
      assertNoSecrets(text, name);
      writeFileSync(join(dir, name), text);
    }
    const s = pack.summary;
    process.stdout.write(`${pack.token.label}: ${s.pass} pass, ${s.fail} fail, ${s.notChecked} not checked\n`);
    for (const d of pack.discrepancies) process.stdout.write(`  FAIL ${d.line} ${d.title}\n`);
    process.stdout.write(`${join(dir, "pack.html")}\n${pack.packHash}\n`);
    return s.fail ? 1 : 0;
  }
  if (command === "asset" && file) {
    const network = values.network ?? "mainnet";
    let ref;
    let addresses: string[] = [];
    try {
      if (network !== "mainnet" && network !== "testnet") throw new Error(`unknown network ${network}`);
      ref = parseAsset(file);
      if (values.wallets !== undefined) addresses = parseAddresses(values.wallets);
    } catch (e) {
      process.stderr.write(`${(e as Error).message}\n${USAGE}\n`);
      return 2;
    }
    try {
      const main = recorder(retryingFetch());
      const asset = await inspectAsset({ ...ref, network }, main.fetch);
      const details = await readDetails(asset, main.fetch);
      // Wallet answers name other people's accounts: keep hashes of what was read, not the answers.
      const asked = recorder(retryingFetch(), false);
      const wallets = addresses.length ? await checkReceivers({ ...ref, network, contractStatus: asset.contract.status, addresses }, asked.fetch) : null;
      const report = seal({ asset, ...details, wallets, sources: [...main.sources, ...asked.sources] }, new Date().toISOString());
      const dir = resolve(values.out ?? join("out", "asset", `${ref.code}-${network}`));
      mkdirSync(dir, { recursive: true });
      writeFileSync(join(dir, "report.json"), `${JSON.stringify(report, null, 2)}\n`);
      writeFileSync(join(dir, "report.html"), renderAssetHtml(report));
      process.stdout.write(`${ref.code} on ${network}, ledger ${asset.ledger}\n`);
      process.stdout.write(`  identity: ${asset.identity.result}\n`);
      for (const p of asset.powers) process.stdout.write(`  ${p.question} ${p.label ?? p.answer}\n`);
      process.stdout.write(`  behaviour: ${details.behaviour.status === "run" ? details.behaviour.probes.map((p) => p.status).join(" ") : details.behaviour.reason}\n`);
      process.stdout.write(`  holders: ${details.holders ? `supply ${details.holders.supply.total}, list ${details.holders.listed.status} (${details.holders.listed.result})` : "not read"}\n`);
      process.stdout.write(`${join(dir, "report.html")}\n${report.hash}\n`);
      return 0;
    } catch (e) {
      process.stderr.write(`${(e as Error).message}\n`);
      return 1;
    }
  }
  if (command === "verify" && file) {
    const input = JSON.parse(readFileSync(resolve(file), "utf8"));
    const isReport = input.schema === SCHEMA;
    const problems = isReport ? verifyAssetReport(input) : verifyPack(input);
    process.stdout.write(problems.length ? `${problems.join("\n")}\n` : isReport ? "ok: the report is unchanged\n" : "ok: the pack and its evidence files are unchanged\n");
    return problems.length ? 1 : 0;
  }
  process.stderr.write(`${USAGE}\n`);
  return 2;
}

if (import.meta.main) process.exitCode = await run(process.argv.slice(2));
