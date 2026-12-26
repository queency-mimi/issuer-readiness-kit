// SPDX-License-Identifier: Apache-2.0
// Issues a demo asset on Stellar TESTNET, deploys the rail on both chains and links them.
//   pnpm --filter @sik/rail run deploy [--force]      (RAIL_PROFILE: see env.ts)
import { createHash, randomBytes } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { Address as StellarAddress, Asset, AuthClawbackEnabledFlag, AuthRevocableFlag, Contract, Keypair, nativeToScVal, Operation, TransactionBuilder, type xdr } from "@stellar/stellar-sdk";
import { address, fund, invoke, send, testnetServer, TESTNET_PASSPHRASE } from "@sik/demo-token/chain";
import { formatEther, parseEther, toHex, type Address, type Hex } from "viem";
import { bytesVal, configVal, edX, RAIL_ABI, route, testnetTrust, type Deployment } from "../src/index.ts";
import { chain, evmAddress, evmClient, evmWallet, freshIssuer, keys, PROFILE, RECORD_PATH, STELLAR_ROLES, type Record_ } from "./env.ts";

const CODE = "RAIL";
const UNIT = 10_000_000n;
const THRESHOLD = 2;
const CAP = 10_000n * UNIT;
const WINDOW = 3_600n;
// Demo value; a real issuer would use days. Shorter only on a throwaway copy, to test changing the signers.
const DELAY = PROFILE === "testnet" ? 3_600n : BigInt(process.env.RAIL_DELAY ?? 3_600);

if (existsSync(RECORD_PATH) && !process.argv.includes("--force")) throw new Error(`${RECORD_PATH} exists; pass --force to replace it`);
const root = new URL("../../../", import.meta.url);
const wasm = readFileSync(new URL("contracts/rail/target/wasm32v1-none/release/irk_rail.wasm", root));
const evmArtifact = (name: string) => JSON.parse(readFileSync(new URL(`contracts/rail-evm/out/${name}.sol/${name}.json`, root), "utf8"));
const artifact = evmArtifact("Rail");
const verifierArtifact = evmArtifact("StellarVerifier");
const PROTOCOL = 30; // the Stellar protocol whose layouts the verifier was written for

freshIssuer();
const k = keys();
const s = Object.fromEntries(STELLAR_ROLES.map((r) => [r, Keypair.fromSecret(k.stellar[r])])) as Record<(typeof STELLAR_ROLES)[number], Keypair>;
const deployer = evmWallet(k.evm.deployer);
const signers = [k.evm.signer1, k.evm.signer2, k.evm.signer3].map(evmAddress).sort((a, b) => (a.toLowerCase() < b.toLowerCase() ? -1 : 1));
const lower = signers.map((a) => a.toLowerCase() as Hex);

const balance = await evmClient.getBalance({ address: deployer.account.address });
if (balance === 0n) throw new Error(`the EVM deployer ${deployer.account.address} has no MON on ${chain.name}`);
console.log(`EVM deployer has ${formatEther(balance)} MON`);

const transactions: Record_["transactions"] = [];
const note = (purpose: string, on: "stellar" | "evm", hash: string) => {
  transactions.push({ purpose, chain: on, hash });
  console.log(`${on.padEnd(7)} ${purpose} ${hash}`);
};
const mined = async (purpose: string, hash: Hex) => {
  const r = await evmClient.waitForTransactionReceipt({ hash });
  if (r.status !== "success") throw new Error(`${purpose} failed: ${hash}`);
  note(purpose, "evm", hash);
  return r;
};

// First, while the deployer has nothing else in flight: Monad limits how far a small balance may drop then.
for (const [who, amount] of [["alice", "0.5"], ["guardian", "0.3"], ["prover", "1"]] as const) {
  const to = evmAddress(k.evm[who]);
  if ((await evmClient.getBalance({ address: to })) < parseEther(amount) / 2n) {
    await mined(`gas money for ${who}`, await deployer.sendTransaction({ to, value: parseEther(amount) }));
  }
}

const server = testnetServer();
await Promise.all(STELLAR_ROLES.map((r) => fund(server, s[r].publicKey())));

// The asset, with the flags a freeze and a clawback need. They must be set before anyone holds it.
const asset = new Asset(CODE, s.issuer.publicKey());
const token = asset.contractId(TESTNET_PASSPHRASE);
const alice = s.alice.publicKey();
note(
  "allow freeze and clawback, then issue 100000 to alice",
  "stellar",
  await sendClassic([s.issuer, s.alice], [
    Operation.setOptions({ setFlags: (AuthRevocableFlag | AuthClawbackEnabledFlag) as never }),
    Operation.changeTrust({ asset, source: alice }),
    Operation.payment({ destination: alice, asset, amount: "100000" }),
  ]),
);
if (!(await server.getLedgerEntries(new Contract(token).getFootprint())).entries.length) {
  note("deploy the asset contract", "stellar", (await send(server, s.issuer, Operation.createStellarAssetContract({ asset }))).hash);
}

/** Classic operations are not simulated, so they do not go through `send`. The first key is the source. */
async function sendClassic(by: Keypair[], operations: xdr.Operation[]): Promise<string> {
  if ((await server.getNetwork()).passphrase !== TESTNET_PASSPHRASE) throw new Error("writes run on testnet only (G-VALUE)");
  const b = new TransactionBuilder(await server.getAccount(by[0]!.publicKey()), { fee: "10000", networkPassphrase: TESTNET_PASSPHRASE });
  operations.forEach((o) => b.addOperation(o));
  const tx = b.setTimeout(60).build();
  tx.sign(...by);
  const { hash } = await server.sendTransaction(tx);
  const r = await server.pollTransaction(hash, { attempts: 30 });
  if (r.status !== "SUCCESS") throw new Error(`transaction ${hash}: ${r.status}`);
  return hash;
}

const config = { signers: lower, threshold: THRESHOLD, cap: CAP, window: WINDOW };
note("upload the rail", "stellar", (await send(server, s.owner, Operation.uploadContractWasm({ wasm }))).hash);
const created = await send(
  server,
  s.owner,
  Operation.createCustomContract({
    address: new StellarAddress(s.owner.publicKey()),
    wasmHash: createHash("sha256").update(wasm).digest(),
    salt: randomBytes(32),
    constructorArgs: [address(s.owner.publicKey()), address(s.guardian.publicKey()), address(token), nativeToScVal(DELAY, { type: "u64" }), configVal(config)],
  }),
);
note("deploy the rail", "stellar", created.hash);
const stellarRail = String(created.returnValue);

const trust = testnetTrust(TESTNET_PASSPHRASE);
const verifier = (
  await mined(
    "deploy the light client of Stellar",
    await deployer.deployContract({
      abi: verifierArtifact.abi,
      bytecode: verifierArtifact.bytecode.object,
      args: [toHex(trust.networkId), trust.validators.map((v) => toHex(v)), trust.validators.map(edX), BigInt(trust.threshold), PROTOCOL],
    }),
  )
).contractAddress as Address;

const receipt = await mined(
  "deploy the rail and its token",
  await deployer.deployContract({
    abi: artifact.abi,
    bytecode: artifact.bytecode.object,
    args: [`${CODE} (testnet demo)`, CODE, deployer.account.address, evmAddress(k.evm.guardian), DELAY, config, verifier],
  }),
);
const evmRail = receipt.contractAddress as Address;
const evmToken = await evmClient.readContract({ address: evmRail, abi: RAIL_ABI, functionName: "token" });

const d: Deployment = {
  stellar: { passphrase: TESTNET_PASSPHRASE, rail: stellarRail, token },
  evm: { chainId: chain.id, rail: evmRail, token: evmToken },
};
const out = route(d, "stellar");
note("link the EVM rail", "stellar", (await invoke(server, s.owner, stellarRail, "set_peer", bytesVal(out.destNetwork), bytesVal(out.destRail), bytesVal(out.mintToken))).hash);
await mined("link the Stellar rail", await deployer.writeContract({ address: evmRail, abi: RAIL_ABI, functionName: "setPeer", args: [out.sourceNetwork, out.sourceRail, out.burnToken] }));
note("give the rail the mint right", "stellar", (await invoke(server, s.issuer, token, "set_admin", address(stellarRail))).hash);

const record: Record_ = {
  schema: "irk.rail-deployment/1",
  disclaimer: "DEMO-ONLY. Testnet, not audited, not for value. All three signers are run by one operator.",
  asset: `${CODE}:${s.issuer.publicKey()}`,
  createdAt: new Date().toISOString(),
  ...d,
  threshold: THRESHOLD,
  signers,
  verifier,
  accounts: { issuer: s.issuer.publicKey(), owner: s.owner.publicKey(), alice: s.alice.publicKey(), evmOwner: deployer.account.address, evmAlice: evmAddress(k.evm.alice) },
  transactions,
};
mkdirSync(dirname(RECORD_PATH), { recursive: true });
writeFileSync(RECORD_PATH, `${JSON.stringify(record, null, 2)}\n`);
console.log(`${PROFILE} deployment written to ${RECORD_PATH}`);
