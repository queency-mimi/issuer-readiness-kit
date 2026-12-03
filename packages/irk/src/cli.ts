#!/usr/bin/env node
// SPDX-License-Identifier: Apache-2.0
// irk readiness: the five checks for one token, written as one sealed evidence pack. Reads files only.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { parseArgs } from "node:util";
import { assertNoSecrets } from "@sik/preflight-harness";
import { TOKEN_IDS, buildPack, verifyPack } from "./pack/build.ts";
import { renderHtml } from "./pack/html.ts";

const USAGE = `irk (issuer readiness kit)

  irk readiness [--token ${TOKEN_IDS.join("|")}] [--out DIR] [--generated-at ISO]
  irk verify PACK.json

Exit: 0 ok; 1 the pack has discrepancies (readiness) or does not verify; 2 usage error.`;

export async function run(argv: string[]): Promise<number> {
  const { values, positionals } = parseArgs({ args: argv, allowPositionals: true, options: { token: { type: "string" }, out: { type: "string" }, "generated-at": { type: "string" }, help: { type: "boolean" } } });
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
  if (command === "verify" && file) {
    const problems = verifyPack(JSON.parse(readFileSync(resolve(file), "utf8")));
    process.stdout.write(problems.length ? `${problems.join("\n")}\n` : "ok: the pack and its evidence files are unchanged\n");
    return problems.length ? 1 : 0;
  }
  process.stderr.write(`${USAGE}\n`);
  return 2;
}

if (import.meta.main) process.exitCode = await run(process.argv.slice(2));
