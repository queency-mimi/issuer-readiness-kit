// SPDX-License-Identifier: Apache-2.0
// The public record of the shared testnet demo token (fixtures/testnet/demo-token.json) and where its
// throwaway keys live locally. Reading the record needs no network and no keys.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

export const RECORD_PATH = fileURLToPath(new URL("../../../fixtures/testnet/demo-token.json", import.meta.url));
/** Git-ignored (.cache/). Secret seeds of the testnet-only demo accounts; never committed or logged. */
export const KEYS_PATH = fileURLToPath(new URL("../../../.cache/testnet/demo-token.keys.json", import.meta.url));

export type Role = "operator" | "alice" | "bob" | "carol" | "mallory";
export const ROLES: readonly Role[] = ["operator", "alice", "bob", "carol", "mallory"];

export interface DemoTransaction {
  purpose: string;
  hash: string;
  ledger: number;
}

export interface DemoTokenRecord {
  schema: "sik.demo-token/1";
  disclaimer: string;
  network: "testnet";
  networkPassphrase: string;
  rpcUrl: string;
  capturedAt: string;
  script: string;
  containsSecrets: false;
  token: { contractId: string; name: string; symbol: string; decimals: number; wasm: string; wasmSha256: string; deployLedger: number; standard: string };
  registry: { contractId: string; wasm: string; wasmSha256: string; deployLedger: number; role: string };
  accounts: Record<Role, { address: string; purpose: string }>;
  /** Read back from the ledger at `ledger`, right after setup. */
  state: { ledger: number; totalSupply: string; holders: { role: Role; balance: string; verified: boolean; frozen: boolean }[] };
  transactions: DemoTransaction[];
}

export function readDemoToken(path: string = RECORD_PATH): DemoTokenRecord {
  const doc = JSON.parse(readFileSync(path, "utf8")) as DemoTokenRecord;
  if (doc.schema !== "sik.demo-token/1" || doc.network !== "testnet") throw new Error(`${path}: not a testnet demo-token record`);
  return doc;
}
