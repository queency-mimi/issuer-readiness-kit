// SPDX-License-Identifier: Apache-2.0
// Read-only Soroban simulation. Every request goes through preflight-harness's guardedFetch, which refuses
// anything but Horizon GETs and RPC read methods; envelopes are never signed and there is no key here.
import { Account, Networks, Operation, TransactionBuilder } from "@stellar/stellar-sdk";
import { guardedFetch } from "@sik/preflight-harness";
import { parseSimulation, scVal, type Simulate } from "../asset/simulate.ts";

export { parseSimulation, type Simulate, type Simulated } from "../asset/simulate.ts";

export const MAINNET = { horizonUrl: "https://horizon.stellar.org", rpcUrl: "https://mainnet.sorobanrpc.com" };

/** Retry connection failures; reads are safe to repeat. */
export const retryingFetch = (inner: typeof fetch = globalThis.fetch, attempts = 4): typeof fetch =>
  (async (input: string | URL | Request, init?: RequestInit) => {
    for (let i = 1; ; i++) {
      try {
        return await inner(input, init);
      } catch (e) {
        if (i >= attempts) throw e;
        await new Promise((r) => setTimeout(r, 1000 * i));
      }
    }
  }) as typeof fetch;

export function mainnetSimulator(fetchImpl: typeof fetch = retryingFetch(), delayMs = 600): Simulate {
  const guarded = guardedFetch(fetchImpl, MAINNET);
  return async (contractId, fn, args, source) => {
    await new Promise((r) => setTimeout(r, delayMs));
    const tx = new TransactionBuilder(new Account(source, "0"), { fee: "100", networkPassphrase: Networks.PUBLIC })
      .addOperation(Operation.invokeContractFunction({ contract: contractId, function: fn, args: args.map(scVal) }))
      .setTimeout(30)
      .build();
    const res = await guarded(MAINNET.rpcUrl, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "simulateTransaction", params: { transaction: tx.toXDR() } }),
    });
    if (!res.ok) throw new Error(`simulateTransaction: HTTP ${res.status}`);
    const body = (await res.json()) as { result?: Record<string, unknown>; error?: { message?: string } };
    if (!body.result) throw new Error(`simulateTransaction: ${body.error?.message ?? "no result"}`);
    return parseSimulation(body.result);
  };
}
