// SPDX-License-Identifier: Apache-2.0
// The theft drill, on a throwaway testnet deployment. It acts as a thief holding enough signer keys, mints tokens
// that no burn paid for, and times how long the watcher needs to stop both chains.
import { Contract, rpc, scValToNative, TransactionBuilder } from "@stellar/stellar-sdk";
import { testnetServer, TESTNET_PASSPHRASE } from "@sik/demo-token/chain";
import { BaseError, ContractFunctionRevertedError } from "viem";
import { privateKeyToAccount } from "viem/accounts";
import { digest, encode, evmWord, KIND, RAIL_ABI, route, stellarParts } from "../src/index.ts";
import { evmClient, evmWallet, keys, PROFILE, record } from "./env.ts";
import { guard } from "./guard.ts";

if (PROFILE === "testnet") throw new Error("the drill leaves its deployment paused with unbacked tokens; run it with RAIL_PROFILE=drill or local");
const d = record();
const k = keys();
let start = Date.now();
const log = (l: string) => console.log(`${((Date.now() - start) / 1000).toFixed(1).padStart(6)}s  ${l}`);

const stolen = [k.evm.signer1, k.evm.signer2].map((x) => privateKeyToAccount(x)).sort((a, b) => (a.address.toLowerCase() < b.address.toLowerCase() ? -1 : 1));
const alice = stellarParts(d.accounts.alice);
const forged = (nonce: bigint) =>
  encode({ ...route(d, "stellar"), nonce, amount: 500n * 10_000_000n, senderKind: alice.kind, sender: alice.raw, recipientKind: KIND.evm, recipient: evmWord(d.accounts.evmAlice) });
const approve = async (m: ReturnType<typeof forged>) => [m, await Promise.all(stolen.map((a) => a.sign({ hash: digest(m) })))] as const;
const thief = evmWallet(k.evm.deployer);
const call = { address: d.evm.rail, abi: RAIL_ABI, functionName: "mint" } as const;

const nonce = BigInt(Date.now());
let ready!: () => void;
const watching = new Promise<void>((r) => (ready = r));
const stopped = guard(d, log, ready);
await Promise.race([watching, stopped.then((why) => Promise.reject(new Error(`already unhealthy: ${why}`)))]);
log("watcher is watching; nothing wrong");

const args = await approve(forged(nonce));
start = Date.now();
const hash = await thief.writeContract({ ...call, args });
if ((await evmClient.waitForTransactionReceipt({ hash })).status !== "success") throw new Error(`the forged mint failed: ${hash}`);
log(`THEFT: 500 tokens minted with stolen keys and no burn ${hash}`);
await stopped;
log("both chains stopped");

const again = await approve(forged(nonce + 1n));
// Anything but the pause itself is reported as it is: "refused for another reason" would not prove the point.
const outcome = await evmClient.simulateContract({ ...call, args: again, account: thief.account }).then(
  () => "ACCEPTED",
  (e: BaseError) => (e.walk((x) => x instanceof ContractFunctionRevertedError) as ContractFunctionRevertedError | null)?.data?.errorName ?? e.shortMessage,
);
const server = testnetServer();
const sim = await server.simulateTransaction(new TransactionBuilder(await server.getAccount(d.accounts.alice), { fee: "100", networkPassphrase: TESTNET_PASSPHRASE }).addOperation(new Contract(d.stellar.rail).call("paused")).setTimeout(60).build());
const stellarPaused = rpc.Api.isSimulationSuccess(sim) && scValToNative(sim.result!.retval) === true;
log(`second theft on the EVM chain: ${outcome === "IsPaused" ? "refused, IsPaused" : `UNEXPECTED: ${outcome}`}`);
log(`Stellar side: ${stellarPaused ? "paused" : "NOT PAUSED"}`);
process.exit(outcome === "IsPaused" && stellarPaused ? 0 : 1);
