// SPDX-License-Identifier: Apache-2.0
// Deploys the kit's shared demo token on TESTNET and records it in fixtures/testnet/demo-token.json.
//
//   pnpm demo-token:deploy            refuses to replace an existing record
//   pnpm demo-token:deploy --force    new keys, new contracts, new record (after a testnet reset)
//
// What it sets up: the SEP-57 token (contracts/rwa-demo, OZ stellar-tokens 0.7.1, 0 decimals) with the
// demo registry as its identity verifier and compliance contract; alice, bob and carol verified and
// holding tokens; carol's address frozen; mallory funded but never verified. Keys are generated here
// and written only to the git-ignored .cache/ with mode 0600.
import { createHash, randomBytes } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { Address, Keypair, nativeToScVal, Operation } from "@stellar/stellar-sdk";
import { address, bool, fund, i128, invoke, read, send, testnetServer, TESTNET_PASSPHRASE, TESTNET_RPC } from "../src/chain.ts";
import { KEYS_PATH, RECORD_PATH, ROLES } from "../src/index.ts";
import type { DemoTokenRecord, DemoTransaction, Role } from "../src/index.ts";

const root = new URL("../../../", import.meta.url);
const TOKEN_WASM = "fixtures/maker-checker/wasm/rwa-demo.wasm";
const REGISTRY_WASM = "fixtures/testnet/wasm/demo-registry.wasm";
const NAME = "SIK Demo Security";
const SYMBOL = "SIKD";
const DECIMALS = 0;
const MINTS: [Role, number][] = [["alice", 1000], ["bob", 500], ["carol", 250]];
const PURPOSE: Record<Role, string> = {
  operator: "Token and registry operator; pays fees",
  alice: "Verified holder",
  bob: "Verified holder",
  carol: "Verified holder whose address is frozen",
  mallory: "Funded account that was never verified",
};

if (existsSync(RECORD_PATH) && !process.argv.includes("--force")) {
  console.error(`${RECORD_PATH} exists; pass --force to deploy a new demo token`);
  process.exit(1);
}

const log = (m: string) => console.error(`[demo-token] ${m}`);
const server = testnetServer();
const keys = Object.fromEntries(ROLES.map((r) => [r, Keypair.random()])) as Record<Role, Keypair>;
mkdirSync(dirname(KEYS_PATH), { recursive: true, mode: 0o700 });
writeFileSync(KEYS_PATH, JSON.stringify(Object.fromEntries(ROLES.map((r) => [r, keys[r].secret()])), null, 2) + "\n", { mode: 0o600 });
const operator = keys.operator;
const transactions: DemoTransaction[] = [];
const note = (purpose: string, t: { hash: string; ledger: number }) => {
  transactions.push({ purpose, hash: t.hash, ledger: t.ledger });
  log(`${purpose} (ledger ${t.ledger})`);
};

for (const r of ROLES) {
  await fund(server, keys[r].publicKey());
  log(`funded ${r} ${keys[r].publicKey()}`);
}

async function deploy(label: string, path: string, constructorArgs: Parameters<typeof Operation.createCustomContract>[0]["constructorArgs"]) {
  const wasm = readFileSync(new URL(path, root));
  const wasmSha256 = createHash("sha256").update(wasm).digest("hex");
  note(`upload ${label} wasm`, await send(server, operator, Operation.uploadContractWasm({ wasm })));
  const done = await send(
    server,
    operator,
    Operation.createCustomContract({ address: new Address(operator.publicKey()), wasmHash: Buffer.from(wasmSha256, "hex"), salt: randomBytes(32), constructorArgs }),
  );
  note(`deploy ${label}`, done);
  return { contractId: String(done.returnValue), wasm: path, wasmSha256, deployLedger: done.ledger };
}

const token = await deploy("token", TOKEN_WASM, [
  address(operator.publicKey()),
  nativeToScVal(DECIMALS, { type: "u32" }),
  nativeToScVal(NAME, { type: "string" }),
  nativeToScVal(SYMBOL, { type: "string" }),
]);
const registry = await deploy("registry", REGISTRY_WASM, [address(operator.publicKey())]);
const op = address(operator.publicKey());
note("set identity verifier to the registry", await invoke(server, operator, token.contractId, "set_identity_verifier", address(registry.contractId), op));
note("set compliance to the registry", await invoke(server, operator, token.contractId, "set_compliance", address(registry.contractId), op));
for (const [role] of MINTS) {
  note(`verify ${role}`, await invoke(server, operator, registry.contractId, "set_verified", address(keys[role].publicKey()), bool(true)));
}
for (const [role, amount] of MINTS) {
  note(`mint ${amount} to ${role}`, await invoke(server, operator, token.contractId, "mint", address(keys[role].publicKey()), i128(amount), op));
}
note("alice transfers 100 to bob", await invoke(server, keys.alice, token.contractId, "transfer", address(keys.alice.publicKey()), address(keys.bob.publicKey()), i128(100)));
note("freeze carol", await invoke(server, operator, token.contractId, "set_address_frozen", address(keys.carol.publicKey()), bool(true), op));

const reader = operator.publicKey();
const holders: DemoTokenRecord["state"]["holders"] = [];
for (const role of ["alice", "bob", "carol", "mallory"] as const) {
  const who = address(keys[role].publicKey());
  holders.push({
    role,
    balance: String(await read(server, reader, token.contractId, "balance", who)),
    verified: Boolean(await read(server, reader, registry.contractId, "is_verified", who)),
    frozen: Boolean(await read(server, reader, token.contractId, "is_frozen", who)),
  });
}
const totalSupply = String(await read(server, reader, token.contractId, "total_supply"));
const latest = await server.getLatestLedger();

const record: DemoTokenRecord = {
  schema: "sik.demo-token/1",
  disclaimer: "DEMO-ONLY testnet token. Not audited, not for value, not DTC-certified. Testnet resets remove it; redeploy with pnpm demo-token:deploy --force.",
  network: "testnet",
  networkPassphrase: TESTNET_PASSPHRASE,
  rpcUrl: TESTNET_RPC,
  capturedAt: new Date().toISOString().slice(0, 19) + "Z",
  script: "packages/demo-token/scripts/deploy.ts",
  containsSecrets: false,
  token: { ...token, name: NAME, symbol: SYMBOL, decimals: DECIMALS, standard: "SEP-57 (OpenZeppelin stellar-tokens 0.7.1 RWAToken + Pausable)" },
  registry: { ...registry, role: "identity verifier and compliance contract of the token (demo stand-in)" },
  accounts: Object.fromEntries(ROLES.map((r) => [r, { address: keys[r].publicKey(), purpose: PURPOSE[r] }])) as DemoTokenRecord["accounts"],
  state: { ledger: latest.sequence, totalSupply, holders },
  transactions,
};
mkdirSync(dirname(RECORD_PATH), { recursive: true });
writeFileSync(RECORD_PATH, JSON.stringify(record, null, 2) + "\n");
log(`token ${token.contractId}; record written to ${RECORD_PATH}`);
