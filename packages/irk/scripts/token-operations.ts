// SPDX-License-Identifier: Apache-2.0
// Records every administrative operation the demo token's events point to, so the evidence pack can ask
// whether each one has an approval. Read-only (getEvents, getTransaction); testnet RPC keeps only recent
// history, which is why the answer is recorded.
//   node packages/irk/scripts/token-operations.ts
import { writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { Networks, TransactionBuilder, scValToNative, xdr } from "@stellar/stellar-sdk";
import { readDemoToken } from "@sik/demo-token";
import { ADMIN_FUNCTIONS, type TokenOperations } from "../src/pack/operations.ts";

const RPC = "https://soroban-testnet.stellar.org";
const record = readDemoToken();
const token = record.token.contractId;
const X = xdr as any; // eslint-disable-line

async function rpc(method: string, params: unknown): Promise<any> { // eslint-disable-line
  const res = await fetch(RPC, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }) });
  const body = (await res.json()) as { result?: unknown; error?: { message: string } };
  if (!body.result) throw new Error(`${method}: ${body.error?.message ?? res.status}`);
  return body.result;
}

const from = record.token.deployLedger;
const hashes = new Map<string, number>();
const filters = [{ type: "contract", contractIds: [token] }];
let page = await rpc("getEvents", { startLedger: from, filters, pagination: { limit: 200 } });
let to = page.latestLedger as number;
for (;;) {
  for (const e of page.events as { txHash: string; ledger: number }[]) hashes.set(e.txHash, e.ledger);
  const cursorLedger = Number(BigInt(String(page.cursor).split("-")[0]!) >> 32n);
  if (page.events.length === 0 && cursorLedger >= to) break;
  const next = await rpc("getEvents", { filters, pagination: { cursor: page.cursor, limit: 200 } });
  if (next.cursor === page.cursor) break;
  page = next;
}

const operations: TokenOperations["operations"] = [];
for (const [hash, ledger] of [...hashes].sort((a, b) => a[1] - b[1] || a[0].localeCompare(b[0]))) {
  const tx = await rpc("getTransaction", { hash });
  if (tx.status !== "SUCCESS") throw new Error(`${hash}: ${tx.status} (outside the RPC's retention?)`);
  const parsed = TransactionBuilder.fromXDR(tx.envelopeXdr as string, Networks.TESTNET);
  const inner = "innerTransaction" in parsed ? parsed.innerTransaction : parsed;
  for (const op of inner.operations as any[]) { // eslint-disable-line
    if (op.type !== "invokeHostFunction") continue;
    const call = X.HostFunction.fromXDR(op.func.toXDR("base64"), "base64").invokeContract;
    if (!call) continue;
    const fn = String(scValToNative(X.ScVal.scvSymbol(call.functionName)));
    if (ADMIN_FUNCTIONS.includes(fn)) operations.push({ hash, ledger, function: fn });
  }
}

const out: TokenOperations = { schema: "sik.token-operations/1", network: "testnet", token, rpcUrl: RPC, fromLedger: from, toLedger: to, transactionsWithEvents: hashes.size, capturedAt: new Date().toISOString(), operations };
writeFileSync(fileURLToPath(new URL("../../../fixtures/testnet/controls/token-operations.json", import.meta.url)), JSON.stringify(out, null, 2) + "\n");
const counts = operations.reduce<Record<string, number>>((m, o) => ({ ...m, [o.function]: (m[o.function] ?? 0) + 1 }), {});
process.stdout.write(`${hashes.size} transactions with events, ledgers ${from}-${to}; admin: ${JSON.stringify(counts)}\n`);
