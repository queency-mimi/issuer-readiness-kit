// SPDX-License-Identifier: Apache-2.0
// Moves the demo asset across and prints how long each step took, measured from submission.
//   transfer.ts to-evm 25        transfer.ts to-stellar 10
// Needs the three signers running (scripts/signers.ts).
import { Contract, Keypair, nativeToScVal, rpc, TransactionBuilder, type xdr } from "@stellar/stellar-sdk";
import { address, i128, testnetServer, TESTNET_PASSPHRASE } from "@sik/demo-token/chain";
import { maxUint64, parseEventLogs, parseUnits, type Address } from "viem";
import { bytesVal, collect, digest, evmWord, httpSigner, RAIL_ABI, signaturesVal, stellarParts } from "../src/index.ts";
import { evmClient, evmWallet, keys, record } from "./env.ts";

const [direction, amountText] = process.argv.slice(2);
if ((direction !== "to-evm" && direction !== "to-stellar") || !amountText) throw new Error("usage: transfer.ts to-evm|to-stellar AMOUNT");
const amount = parseUnits(amountText, 7);
const d = record();
const k = keys();
const server = testnetServer();
const asks = [7101, 7102, 7103].map((p) => httpSigner(`http://127.0.0.1:${p}`));
let start = 0;
const at = (step: string, detail = "") => console.log(`${((Date.now() - start) / 1000).toFixed(1).padStart(6)}s  ${step}  ${detail}`);

/** Prepares first, so the clock starts when the transaction leaves this machine. */
async function stellarCall(secret: string, fn: string, args: xdr.ScVal[], starts = false) {
  const source = Keypair.fromSecret(secret);
  const account = await server.getAccount(source.publicKey());
  const tx = await server.prepareTransaction(
    new TransactionBuilder(account, { fee: "1000000", networkPassphrase: TESTNET_PASSPHRASE }).addOperation(new Contract(d.stellar.rail).call(fn, ...args)).setTimeout(60).build(),
  );
  tx.sign(source);
  if (starts) start = Date.now();
  const sent = await server.sendTransaction(tx);
  if (sent.status === "ERROR") throw new Error(`Stellar refused the transaction: ${sent.hash}`);
  for (;;) {
    const r = await server.getTransaction(sent.hash);
    if (r.status === rpc.Api.GetTransactionStatus.SUCCESS) return { hash: sent.hash, value: r.returnValue };
    if (r.status === rpc.Api.GetTransactionStatus.FAILED) throw new Error(`Stellar transaction failed: ${sent.hash}`);
    if (Date.now() - start > 90_000) throw new Error(`Stellar transaction not seen: ${sent.hash}`);
    await new Promise((f) => setTimeout(f, 300));
  }
}

const { scValToNative } = await import("@stellar/stellar-sdk");
const approvedBy = (signers: Address[]) => signers.map((s) => s.slice(0, 8)).join(" + ");
const options = { signers: d.signers, threshold: d.threshold, pollMs: 250 };

if (direction === "to-evm") {
  const relayer = evmWallet(k.evm.deployer);
  const to = d.accounts.evmAlice;
  const burn = await stellarCall(k.stellar.alice, "burn", [address(d.accounts.alice), bytesVal(`0x${d.evm.chainId.toString(16).padStart(64, "0")}`), bytesVal(evmWord(to)), i128(amount)], true);
  const nonce = scValToNative(burn.value!) as bigint;
  at(`burned on Stellar (final), nonce ${nonce}`, burn.hash);
  const ok = await collect(asks, "stellar", nonce, options);
  at("approved", approvedBy(ok.signers));
  const hash = await relayer.writeContract({ address: d.evm.rail, abi: RAIL_ABI, functionName: "mint", args: [ok.message, ok.signatures] });
  const r = await evmClient.waitForTransactionReceipt({ hash });
  if (r.status !== "success") throw new Error(`mint failed: ${hash}`);
  at("arrived on the EVM chain", hash);
  while (((await evmClient.getBlock({ blockTag: "finalized" })).number ?? 0n) < r.blockNumber) await new Promise((f) => setTimeout(f, 200));
  at("final on the EVM chain", `gas ${r.gasUsed}`);
} else {
  const alice = evmWallet(k.evm.alice);
  const to = stellarParts(d.accounts.alice);
  const request = { address: d.evm.rail, abi: RAIL_ABI, functionName: "burn", args: [to.kind, to.raw, amount] } as const;
  await evmClient.simulateContract({ ...request, account: alice.account });
  start = Date.now();
  const hash = await alice.writeContract(request);
  const r = await evmClient.waitForTransactionReceipt({ hash });
  if (r.status !== "success") throw new Error(`burn failed: ${hash}`);
  const nonce = parseEventLogs({ abi: RAIL_ABI, eventName: "Burned", logs: r.logs })[0]?.args.nonce ?? maxUint64;
  at(`burned on the EVM chain, nonce ${nonce}`, hash);
  const ok = await collect(asks, "evm", nonce, options);
  at("final and approved", approvedBy(ok.signers));
  const mint = await stellarCall(k.stellar.relayer, "mint", [bytesVal(ok.message), signaturesVal(ok.signatures)]);
  at("arrived on Stellar (final)", mint.hash);
  const seen = scValToNative((await server.simulateTransaction(
    new TransactionBuilder(await server.getAccount(d.accounts.alice), { fee: "100", networkPassphrase: TESTNET_PASSPHRASE })
      .addOperation(new Contract(d.stellar.rail).call("minted", bytesVal(`0x${d.evm.chainId.toString(16).padStart(64, "0")}`), nativeToScVal(nonce, { type: "u64" }))).setTimeout(60).build(),
  ) as rpc.Api.SimulateTransactionSuccessResponse).result!.retval) as Buffer;
  if (`0x${Buffer.from(seen).toString("hex")}` !== digest(ok.message)) throw new Error("the recorded digest does not match");
}
