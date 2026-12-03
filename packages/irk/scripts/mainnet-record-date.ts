// SPDX-License-Identifier: Apache-2.0
// M17: turn local holders-at-ledger mainnet snapshots into the committed summaries. The holder lists stay in
// the git-ignored .cache/: they name investors' accounts, and the hashes let anyone check a re-run.
//   node packages/irk/scripts/mainnet-record-date.ts   (after the commands in fixtures/mainnet/README.md)
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { assertNoSecrets } from "@sik/preflight-harness";
import { summarise } from "../src/mainnet/record-date.ts";
import { MAINNET_TARGETS } from "../src/mainnet/targets.ts";

const repo = fileURLToPath(new URL("../../../", import.meta.url));
for (const target of MAINNET_TARGETS) {
  const snapshot = JSON.parse(readFileSync(`${repo}.cache/mainnet/snap/${target.id}.json`, "utf8"));
  const text = JSON.stringify(summarise(snapshot), null, 2) + "\n";
  assertNoSecrets(text, target.id);
  writeFileSync(`${repo}fixtures/mainnet/${target.id}/record-date.json`, text);
  process.stdout.write(`${target.code}: ${snapshot.reconciliation.status}\n`);
}
