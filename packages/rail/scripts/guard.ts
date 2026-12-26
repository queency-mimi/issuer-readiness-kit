// SPDX-License-Identifier: Apache-2.0
// The watcher with its hand on the brake. The guardian keys it holds can pause and cancel, nothing else.
import { Keypair } from "@stellar/stellar-sdk";
import { address, invoke, testnetServer } from "@sik/demo-token/chain";
import { chainView, makeWatch, RAIL_ABI, type Deployment } from "../src/index.ts";
import { EVM_RPCS, evmClient, evmWallet, keys, STELLAR_RPCS } from "./env.ts";

const POLL_MS = 1_000;
const BLIND_MS = 30_000;

async function until<T>(what: string, act: () => Promise<T>, log: (l: string) => void): Promise<T> {
  for (;;) {
    try {
      return await act();
    } catch (e) {
      log(`${what} failed, trying again: ${(e as Error).message.split("\n")[0]}`);
      await new Promise((r) => setTimeout(r, 1_000));
    }
  }
}

/** Pauses both chains at the same time, and keeps trying until each one is stopped. */
export async function pauseBoth(d: Deployment, log: (l: string) => void): Promise<void> {
  const k = keys();
  const guardian = evmWallet(k.evm.guardian);
  const stellar = Keypair.fromSecret(k.stellar.guardian);
  await Promise.all([
    until("pausing the EVM side", async () => {
      if (await evmClient.readContract({ address: d.evm.rail, abi: RAIL_ABI, functionName: "paused" })) return;
      const hash = await guardian.writeContract({ address: d.evm.rail, abi: RAIL_ABI, functionName: "pause" });
      if ((await evmClient.waitForTransactionReceipt({ hash })).status !== "success") throw new Error(hash);
      log(`EVM side paused ${hash}`);
    }, log),
    until("pausing Stellar", async () => {
      log(`Stellar side paused ${(await invoke(testnetServer(), stellar, d.stellar.rail, "pause", address(stellar.publicKey()))).hash}`);
    }, log),
  ]);
}

/**
 * Runs until something is wrong, then pauses and returns the reason. One watch per provider pair; any one of
 * them can stop the rail, so a theft stays hidden only if every pair is fooled.
 */
export async function guard(d: Deployment, log: (l: string) => void, ready?: () => void): Promise<string> {
  const gas = await evmClient.getBalance({ address: evmWallet(keys().evm.guardian).account.address });
  if (gas === 0n) throw new Error("the guardian has no gas on the EVM chain, so it could not pause anything");
  let waiting = STELLAR_RPCS.length;
  const reason = await Promise.race(
    STELLAR_RPCS.map(async (stellarUrl, i) => {
      const evmUrl = EVM_RPCS[i % EVM_RPCS.length]!;
      const watch = makeWatch(chainView(d, stellarUrl, evmUrl));
      let good = Date.now();
      let first = true;
      let warned = false;
      for (;;) {
        try {
          const problem = await watch.check();
          if (problem) return problem;
          good = Date.now();
          warned = false;
          if (first && --waiting === 0) ready?.();
          first = false;
        } catch (e) {
          if (!warned && Date.now() - good > BLIND_MS) {
            log(`WATCH ${i + 1} IS BLIND for ${BLIND_MS / 1000}s: ${(e as Error).message.split("\n")[0]}`);
            warned = true;
          }
        }
        await new Promise((r) => setTimeout(r, POLL_MS));
      }
    }),
  );
  log(`ALARM: ${reason}`);
  await pauseBoth(d, log);
  return reason;
}
