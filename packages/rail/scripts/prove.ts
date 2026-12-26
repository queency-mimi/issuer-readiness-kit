// SPDX-License-Identifier: Apache-2.0
// Proves Stellar burns to the EVM rail with the signatures of Stellar's own validators. Uses no signer and no secret of
// the rail; the key only pays gas, and anyone could run this.
//   prove.ts HASH...     the Stellar transactions of the burns
// Validators publish their signatures every 64 ledgers, about five minutes, so a fresh burn has to wait for them.
import { rpc, scValToNative } from "@stellar/stellar-sdk";
import { testnetServer, TESTNET_PASSPHRASE } from "@sik/demo-token/chain";
import { parseEventLogs, toHex, type Hex } from "viem";
import { buildProof, checkpointOf, decode, outcomeBytes, RAIL_ABI, readCheckpoint, stellarParts, testnetTrust, type BurnPlace, type Ledger } from "../src/index.ts";
import { evmClient, evmWallet, keys, record } from "./env.ts";

const ARCHIVES = [1, 2, 3].map((n) => `https://history.stellar.org/prd/core-testnet/core_testnet_00${n}`);
const d = record();
if (!d.verifier) throw new Error("this deployment has no light client");
const server = testnetServer();
const trust = testnetTrust(TESTNET_PASSPHRASE);
const railId = Buffer.from(stellarParts(d.stellar.rail).raw.slice(2), "hex");
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** Finds the rail's burn in a transaction. RPC keeps transactions for about a week. */
async function find(hash: string): Promise<{ burn: BurnPlace; message: Hex; nonce: bigint; at: number }> {
  const r = await server.getTransaction(hash);
  if (r.status !== rpc.Api.GetTransactionStatus.SUCCESS || !r.returnValue) throw new Error(`${hash} is not a successful contract call that this provider still has`);
  const events = r.events.contractEventsXdr[0] ?? [];
  const eventIndex = events.findIndex((e) => e.contractId && railId.equals(Buffer.from(e.contractId.toXdr())) && scValToNative(e.body.v0.topics[0]!) === "burned");
  if (eventIndex < 0) throw new Error(`${hash} holds no burn of this rail`);
  const message = toHex((scValToNative(events[eventIndex]!.body.v0.data) as { message: Uint8Array }).message);
  return { burn: { ledger: r.ledger, outcome: outcomeBytes(r.returnValue.toXdr(), events.map((e) => e.toXdr())), eventIndex }, message, nonce: decode(message).nonce, at: r.createdAt };
}

const known = new Map<number, Map<number, Ledger>>();
async function checkpoint(n: number): Promise<Map<number, Ledger> | null> {
  if (known.has(n)) return known.get(n)!;
  for (const [i, a] of ARCHIVES.entries()) {
    try {
      const c = await readCheckpoint(a, n);
      if (c) known.set(n, c);
      return c;
    } catch (e) {
      if (i === ARCHIVES.length - 1) throw e;
    }
  }
  return null;
}

for (const hash of process.argv.slice(2)) {
  const { burn, message, nonce, at } = await find(hash);
  const rail = { address: d.evm.rail, abi: RAIL_ABI } as const;
  if (await evmClient.readContract({ ...rail, functionName: "proven", args: [nonce] })) {
    console.log(`burn ${nonce}  already proven`);
    continue;
  }
  let proof = null;
  for (let said = false; !proof; ) {
    const first = checkpointOf(burn.ledger);
    // The ledger that confirms the burn can be in the next file.
    const files = await Promise.all([checkpoint(first), burn.ledger === first ? checkpoint(first + 64) : null]);
    if (files[0]) proof = buildProof(new Map(files.flatMap((f) => [...(f ?? [])])), burn, trust);
    if (proof) break;
    if (!said) console.log(`burn ${nonce}  in ledger ${burn.ledger}; waiting for the validators to publish up to ${burn.ledger === first ? first + 64 : first}`);
    said = true;
    await wait(10_000);
  }
  const before = await evmClient.readContract({ ...rail, functionName: "minted", args: [nonce] });
  const wallet = evmWallet(keys().evm.deployer);
  const { request } = await evmClient.simulateContract({ ...rail, functionName: "prove", args: [message, proof], account: wallet.account });
  const tx = await wallet.writeContract(request);
  const r = await evmClient.waitForTransactionReceipt({ hash: tx });
  if (r.status !== "success") throw new Error(`the proof failed: ${tx}`);
  if (parseEventLogs({ abi: RAIL_ABI, eventName: "FalseMint", logs: r.logs }).length) throw new Error(`burn ${nonce}: the signers approved something else. The rail has paused itself: ${tx}`);
  const mintedNow = BigInt(before) === 0n;
  console.log(`burn ${nonce}  proven${mintedNow ? " and minted with no signer" : ", as the signers said"}  ${tx}
         validators ${proof.votes.map((v) => Number(v.validator) + 1).join(" + ")}, ${Math.round((message.length + JSON.stringify(proof, (_, v) => (typeof v === "bigint" ? String(v) : v)).length) / 2048)} KB, ${r.gasUsed} gas, ${Math.round(Date.now() / 1000 - at)} s after the burn`);
}
