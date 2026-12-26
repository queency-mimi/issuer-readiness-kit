// SPDX-License-Identifier: Apache-2.0
// Shared by the scripts: testnet keys, endpoints and the deployment record. Stellar is always testnet (G-VALUE).
// RAIL_PROFILE picks the deployment:
//   testnet (default)  the public demo, Stellar testnet and Monad testnet
//   drill              a throwaway copy on the same networks, where the theft drill runs
//   v1                 the demo before its Monad side checked Stellar's validators, kept for its records
//   local              Stellar testnet with a local anvil node in place of Monad
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { Keypair } from "@stellar/stellar-sdk";
import { TESTNET_PASSPHRASE, TESTNET_RPC } from "@sik/demo-token/chain";
import { createPublicClient, createWalletClient, defineChain, http, type Address, type Hex } from "viem";
import { generatePrivateKey, privateKeyToAccount } from "viem/accounts";
import { evmBurns, makeSigner, stellarBurns, type Deployment, type Signer, type SignerCard } from "../src/index.ts";

const path = (p: string): string => fileURLToPath(new URL(`../../../${p}`, import.meta.url));
export const PROFILE = process.env.RAIL_PROFILE ?? "testnet";
if (!["testnet", "drill", "v1", "local"].includes(PROFILE)) throw new Error(`unknown RAIL_PROFILE ${PROFILE}`);
export const LOCAL = PROFILE === "local";
const KEYS_PATH = path(PROFILE === "testnet" ? ".cache/rail/keys.json" : `.cache/rail/keys.${PROFILE}.json`);
export const RECORD_PATH = path(LOCAL ? ".cache/rail/deployment.local.json" : `fixtures/rail/deployment.${PROFILE}.json`);

export const ROTATION_PATH = path(`.cache/rail/rotation.${PROFILE}.json`);
/** Cards of the signers in use, once they are not simply the three keys made here. */
export const SIGNERS_PATH = path(LOCAL ? ".cache/rail/signers.local.json" : `fixtures/rail/signers.${PROFILE}.json`);
const FIRST_PORT = 7101;

export const STELLAR_ROLES = ["issuer", "owner", "guardian", "relayer", "alice"] as const;
export const EVM_ROLES = ["deployer", "guardian", "alice", "signer1", "signer2", "signer3", "prover"] as const;
export interface Keys {
  stellar: Record<(typeof STELLAR_ROLES)[number], string>;
  evm: Record<(typeof EVM_ROLES)[number], Hex>;
}

/** Testnet keys, generated once, kept in the git-ignored cache with mode 0600 and never printed (G-SECRETS). */
export function keys(): Keys {
  if (!existsSync(KEYS_PATH)) {
    const fresh = {
      stellar: Object.fromEntries(STELLAR_ROLES.map((r) => [r, Keypair.random().secret()])),
      evm: Object.fromEntries(EVM_ROLES.map((r) => [r, generatePrivateKey()])),
    };
    mkdirSync(dirname(KEYS_PATH), { recursive: true, mode: 0o700 });
    writeFileSync(KEYS_PATH, `${JSON.stringify(fresh, null, 2)}\n`, { mode: 0o600 });
  }
  const all = JSON.parse(readFileSync(KEYS_PATH, "utf8")) as Keys;
  // Key files from before a role existed get that role's key now.
  const missing = EVM_ROLES.filter((r) => !all.evm[r]);
  if (missing.length) {
    for (const r of missing) all.evm[r] = generatePrivateKey();
    writeFileSync(KEYS_PATH, `${JSON.stringify(all, null, 2)}\n`, { mode: 0o600 });
  }
  return all;
}

/** Every deployment issues a new asset: the previous one has already given its mint right to the previous rail. */
export function freshIssuer(): Keypair {
  const issuer = Keypair.random();
  const all = keys();
  all.stellar.issuer = issuer.secret();
  writeFileSync(KEYS_PATH, `${JSON.stringify(all, null, 2)}\n`, { mode: 0o600 });
  return issuer;
}

const EVM_CHAIN_ID = 10143; // Monad testnet; the local node is started with the same id
const urls = (name: string, fallback: string[]): string[] => process.env[name]?.split(",") ?? fallback;
export const STELLAR_RPCS = urls("RAIL_STELLAR_RPCS", [TESTNET_RPC, "https://soroban-rpc.testnet.stellar.gateway.fm"]);
export const EVM_RPCS = LOCAL
  ? ["http://127.0.0.1:8545"]
  : urls("RAIL_EVM_RPCS", ["https://testnet-rpc.monad.xyz", "https://rpc.ankr.com/monad_testnet", "https://monad-testnet.drpc.org"]);

export const chain = defineChain({
  id: EVM_CHAIN_ID,
  name: LOCAL ? "local anvil" : "Monad Testnet",
  nativeCurrency: { name: "MON", symbol: "MON", decimals: 18 },
  rpcUrls: { default: { http: [EVM_RPCS[0]!] } },
});
export const evmClient = createPublicClient({ chain, transport: http(), pollingInterval: 250 });
export const evmWallet = (key: Hex) => createWalletClient({ chain, transport: http(), account: privateKeyToAccount(key) });

export interface Record_ extends Deployment {
  schema: "irk.rail-deployment/1";
  disclaimer: string;
  asset: string;
  createdAt: string;
  threshold: number;
  signers: Address[];
  /** Light client of Stellar that the EVM rail asks. Older deployments have none. */
  verifier?: Address;
  accounts: { issuer: string; owner: string; alice: string; evmOwner: Address; evmAlice: Address };
  transactions: { purpose: string; chain: "stellar" | "evm"; hash: string }[];
}

export const record = (): Record_ => {
  if (!existsSync(RECORD_PATH)) throw new Error(`no deployment at ${RECORD_PATH}; run the deploy script first`);
  return JSON.parse(readFileSync(RECORD_PATH, "utf8"));
};

/**
 * The signers whose keys are on this machine and that the deployment still trusts, each with its port. With two Stellar
 * providers, every signer needs both to agree, so one false provider gets no signature at all. With three EVM
 * providers, each signer uses its own: one false provider fools one signer, which is below the threshold, and one
 * that is down does not stop transfers.
 */
export function localSigners(d: Record_): { signer: Signer; port: number }[] {
  const k = keys();
  const trusted = new Set(d.signers.map((s) => s.toLowerCase()));
  return ([k.evm.signer1, k.evm.signer2, k.evm.signer3] as const)
    .map((key, i) => ({
      port: FIRST_PORT + i,
      signer: makeSigner({
        key,
        deployment: d,
        sources: {
          stellar: STELLAR_RPCS.map((url) => stellarBurns(url, TESTNET_PASSPHRASE, d.stellar.rail)),
          evm: [evmBurns(EVM_RPCS[i % EVM_RPCS.length]!, d.evm.chainId, d.evm.rail)],
        },
      }),
    }))
    .filter(({ signer }) => trusted.has(signer.address.toLowerCase()));
}

/** Where to ask each signer. */
export function signerUrls(): string[] {
  if (existsSync(SIGNERS_PATH)) return (JSON.parse(readFileSync(SIGNERS_PATH, "utf8")) as SignerCard[]).map((c) => c.url);
  return [0, 1, 2].map((i) => `http://127.0.0.1:${FIRST_PORT + i}`);
}

export const evmAddress = (key: Hex): Address => privateKeyToAccount(key).address;

/** Whether this machine holds the demo accounts of the deployment. Never creates any key. */
export const hasKeys = (d: Record_): boolean => existsSync(KEYS_PATH) && evmAddress(keys().evm.deployer).toLowerCase() === d.accounts.evmOwner.toLowerCase();
