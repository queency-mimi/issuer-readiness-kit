// SPDX-License-Identifier: Apache-2.0
// Captures the SEP-57 cases from the kit's shared testnet demo token (fixtures/testnet/demo-token.json).
//   pnpm --filter @sik/preflight-harness run capture:demo-token
// The captures are read-only. The one exception is sep57.paused: the token is paused with the operator key
// from the git-ignored .cache/, captured, and unpaused again. Testnet only.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { setDefaultResultOrder } from "node:dns";
import { setDefaultAutoSelectFamily } from "node:net";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { Keypair } from "@stellar/stellar-sdk";
import { KEYS_PATH, readDemoToken } from "@sik/demo-token";
import type { Role } from "@sik/demo-token";
import { address, invoke, testnetServer } from "@sik/demo-token/chain";
import { CASE_CATALOGUE, DEMO_TOKEN_CASES } from "../src/fixtures/catalogue.ts";
import { captureSnapshot } from "../src/fixtures/capture.ts";
import { assertNoSecrets, loadCaseDir } from "../src/fixtures/load.ts";
import { TESTNET } from "../src/fixtures/seed.ts";
import type { CaseFile, GroundTruth, Provenance } from "../src/types.ts";

setDefaultResultOrder("ipv4first");
setDefaultAutoSelectFamily(false);

const SCRIPT = "scripts/capture-demo-token.ts";
const root = fileURLToPath(new URL("../../../fixtures/preflight-harness/cases", import.meta.url));
const record = readDemoToken();
const token = record.token.contractId;
const registry = record.registry.contractId;
const who = (r: Role) => record.accounts[r].address;

const PLAN: Record<string, Role> = { "sep57.ready": "bob", "sep57.address-frozen": "carol", "sep57.identity-unverified": "mallory", "sep57.paused": "bob" };
for (const id of DEMO_TOKEN_CASES) if (!(id in PLAN)) throw new Error(`no capture plan for ${id}`);

const write = (dir: string, name: string, value: unknown) => {
  const text = JSON.stringify(value, null, 2) + "\n";
  assertNoSecrets(text, name);
  writeFileSync(join(dir, name), text);
};

async function capture(caseId: string, role: Role, notes: string): Promise<void> {
  const entry = CASE_CATALOGUE.find((e) => e.caseId === caseId)!;
  const sender = who("alice");
  const dest = who(role);
  const amount = "10"; // the token has 0 decimals: 10 units
  const { snapshot, provenance } = await captureSnapshot({
    network: "testnet",
    horizonUrl: TESTNET.horizonUrl,
    rpcUrl: TESTNET.rpcUrl,
    accounts: [sender, dest],
    contracts: [token, registry],
    sacHolders: [],
    reads: [
      ...["decimals", "name", "symbol", "paused", "identity_verifier", "compliance"].map((fn) => ({ contractId: token, fn, args: [] })),
      ...["is_frozen", "get_frozen_tokens", "balance"].map((fn) => ({ contractId: token, fn, args: [dest] })),
    ],
    simulate: [
      { contractId: token, fn: "transfer", args: [sender, dest, 10n], source: sender },
      { contractId: registry, fn: "verify_identity", args: [dest], source: sender },
    ],
    script: SCRIPT,
    notes,
  });
  const transfer = snapshot.simulations[0]!.result;
  const truth: GroundTruth = transfer.ok
    ? { kind: "simulation", outcome: "ok", note: `simulateTransaction succeeded at ledger ${snapshot.ledger}.` }
    : { kind: "simulation", outcome: "contract-error", ...(transfer.contractErrorCode !== undefined ? { contractErrorCode: transfer.contractErrorCode } : {}), note: `simulateTransaction failed with Error(Contract, #${transfer.contractErrorCode}) at ledger ${snapshot.ledger}.` };
  if (truth.kind === "simulation" && truth.outcome !== entry.truth.expectedValue) throw new Error(`${caseId}: expected ${entry.truth.expectedValue}, the ledger says ${truth.outcome}`);
  const testCase: CaseFile = {
    schema: "sik.case/1",
    caseId,
    title: entry.title,
    tags: entry.tags,
    input: { network: "testnet", destination: dest, asset: { kind: "contract", contractId: token }, amount, sender },
    expected: entry.expected,
    captured: true,
  };
  const truthProvenance: Provenance = {
    fixture: "truth.json",
    capturedAt: provenance.capturedAt,
    script: SCRIPT,
    network: "testnet",
    source: { kind: "captured", urls: [`${TESTNET.rpcUrl} simulateTransaction`] },
    ledger: provenance.ledger,
    readsAreAtomic: false,
    containsSecrets: false,
    notes: "The recorded simulateTransaction outcome in state.json is the ground truth for this contract transfer (unsigned, not submitted).",
  };
  const dir = join(root, caseId);
  mkdirSync(dir, { recursive: true });
  write(dir, "case.json", testCase);
  write(dir, "state.json", snapshot);
  write(dir, "state.provenance.json", provenance);
  write(dir, "truth.json", truth);
  write(dir, "truth.provenance.json", truthProvenance);
  loadCaseDir(dir); // schema, secret and provenance checks
  console.error(`captured ${caseId} at ledger ${snapshot.ledger}: ${transfer.ok ? "transfer ok" : `contract error ${transfer.contractErrorCode}`}`);
}

const READ_ONLY = `Read-only capture of the kit demo token (fixtures/testnet/demo-token.json): Horizon GET, RPC reads and unsigned simulations.`;
for (const [caseId, role] of Object.entries(PLAN)) if (caseId !== "sep57.paused") await capture(caseId, role, READ_ONLY);

const operator = Keypair.fromSecret((JSON.parse(readFileSync(KEYS_PATH, "utf8")) as { operator: string }).operator);
const server = testnetServer();
const paused = await invoke(server, operator, token, "pause", address(operator.publicKey()));
try {
  await new Promise((r) => setTimeout(r, 6000)); // let Horizon and the other RPC nodes catch up
  await capture("sep57.paused", PLAN["sep57.paused"]!, `${READ_ONLY} The token was paused for this capture (tx ${paused.hash}) and unpaused right after.`);
} finally {
  const unpaused = await invoke(server, operator, token, "unpause", address(operator.publicKey()));
  console.error(`unpaused again (tx ${unpaused.hash})`);
}
