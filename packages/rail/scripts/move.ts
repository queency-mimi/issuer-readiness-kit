// SPDX-License-Identifier: Apache-2.0
// One transfer between the demo accounts: burn on one chain, collect approvals, mint on the other.
import { Contract, Keypair, nativeToScVal, rpc, scValToNative, TransactionBuilder, type xdr } from "@stellar/stellar-sdk";
import { address, i128, testnetServer, TESTNET_PASSPHRASE } from "@sik/demo-token/chain";
import { parseEventLogs, parseUnits, type Hex } from "viem";
import { bytesVal, chainWord, collect, digest, evmWord, httpSigner, RAIL_ABI, signaturesVal, stellarParts, type Direction, type StepInfo } from "../src/index.ts";
import { evmClient, evmWallet, keys, record } from "./env.ts";

export const SIGNER_PORTS = [7101, 7102, 7103];
const server = testnetServer();
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function build(source: string, fn: string, args: xdr.ScVal[]) {
  const account = await server.getAccount(source);
  return new TransactionBuilder(account, { fee: "1000000", networkPassphrase: TESTNET_PASSPHRASE }).addOperation(new Contract(record().stellar.rail).call(fn, ...args)).setTimeout(60).build();
}

/** Prepares first, so `started` runs when the transaction leaves this machine. */
async function stellarCall(secret: string, fn: string, args: xdr.ScVal[], started?: () => void) {
  const source = Keypair.fromSecret(secret);
  const tx = await server.prepareTransaction(await build(source.publicKey(), fn, args));
  tx.sign(source);
  started?.();
  const sentAt = Date.now();
  const sent = await server.sendTransaction(tx);
  if (sent.status === "ERROR") throw new Error(`Stellar refused the transaction: ${sent.hash}`);
  for (;;) {
    const r = await server.getTransaction(sent.hash);
    if (r.status === rpc.Api.GetTransactionStatus.SUCCESS) return { hash: sent.hash, value: r.returnValue };
    if (r.status === rpc.Api.GetTransactionStatus.FAILED) throw new Error(`Stellar transaction failed: ${sent.hash}`);
    if (Date.now() - sentAt > 90_000) throw new Error(`Stellar transaction not seen: ${sent.hash}`);
    await wait(300);
  }
}

/** The digest the destination recorded for this burn, or null when it has not been minted. */
async function mintedDigest(direction: Direction, nonce: bigint): Promise<Hex | null> {
  const d = record();
  if (direction === "to-evm") {
    const seen = await evmClient.readContract({ address: d.evm.rail, abi: RAIL_ABI, functionName: "minted", args: [nonce] });
    return BigInt(seen) === 0n ? null : seen;
  }
  const sim = await server.simulateTransaction(await build(d.accounts.alice, "minted", [bytesVal(chainWord(d.evm.chainId)), nativeToScVal(nonce, { type: "u64" })]));
  if (!rpc.Api.isSimulationSuccess(sim)) throw new Error("could not read the mint record");
  const seen = scValToNative(sim.result!.retval) as Uint8Array | null | undefined;
  return seen ? `0x${Buffer.from(seen).toString("hex")}` : null;
}

/** Delivers a burn that already happened. Anyone may do this, any number of times: it mints at most once. */
export async function deliver(direction: Direction, nonce: bigint, step: (s: StepInfo) => void): Promise<void> {
  const d = record();
  const k = keys();
  const ok = await collect(SIGNER_PORTS.map((p) => httpSigner(`http://127.0.0.1:${p}`)), direction === "to-evm" ? "stellar" : "evm", nonce, { signers: d.signers, threshold: d.threshold, pollMs: 250 });
  step({ name: "approved", signers: ok.signers });
  if (direction === "to-evm") {
    const hash = await evmWallet(k.evm.deployer).writeContract({ address: d.evm.rail, abi: RAIL_ABI, functionName: "mint", args: [ok.message, ok.signatures] });
    const r = await evmClient.waitForTransactionReceipt({ hash });
    if (r.status !== "success") throw new Error(`mint failed: ${hash}`);
    step({ name: "arrived", hash });
    while (((await evmClient.getBlock({ blockTag: "finalized" })).number ?? 0n) < r.blockNumber) await wait(200);
    step({ name: "final" });
  } else {
    const mint = await stellarCall(k.stellar.relayer, "mint", [bytesVal(ok.message), signaturesVal(ok.signatures)]);
    step({ name: "arrived", hash: mint.hash }); // a closed Stellar ledger is final
  }
  if ((await mintedDigest(direction, nonce)) !== digest(ok.message)) throw new Error("the recorded digest does not match");
}

export async function move(direction: Direction, amountText: string, started: () => void, step: (s: StepInfo) => void): Promise<void> {
  const amount = parseUnits(amountText, 7);
  const d = record();
  const k = keys();
  let nonce: bigint;
  if (direction === "to-evm") {
    const burn = await stellarCall(k.stellar.alice, "burn", [address(d.accounts.alice), bytesVal(chainWord(d.evm.chainId)), bytesVal(evmWord(d.accounts.evmAlice)), i128(amount)], started);
    nonce = scValToNative(burn.value!) as bigint;
    step({ name: "burned", hash: burn.hash, nonce: String(nonce) });
  } else {
    const alice = evmWallet(k.evm.alice);
    const to = stellarParts(d.accounts.alice);
    const request = { address: d.evm.rail, abi: RAIL_ABI, functionName: "burn", args: [to.kind, to.raw, amount] } as const;
    await evmClient.simulateContract({ ...request, account: alice.account });
    started();
    const hash = await alice.writeContract(request);
    const r = await evmClient.waitForTransactionReceipt({ hash });
    const event = parseEventLogs({ abi: RAIL_ABI, eventName: "Burned", logs: r.logs })[0];
    if (r.status !== "success" || !event) throw new Error(`burn failed: ${hash}`);
    nonce = event.args.nonce;
    step({ name: "burned", hash, nonce: String(nonce) });
  }
  // A dropped request after the burn must not strand the tokens, so an undelivered burn is tried again.
  for (let tries = 1; ; tries++) {
    try {
      return await deliver(direction, nonce, step);
    } catch (e) {
      if (tries === 3 || (await mintedDigest(direction, nonce))) throw e;
    }
  }
}
