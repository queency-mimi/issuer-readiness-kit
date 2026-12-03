// SPDX-License-Identifier: Apache-2.0
// Read-only Soroban simulation. Every request goes through preflight-harness's guardedFetch, which refuses
// anything but Horizon GETs and RPC read methods; envelopes are never signed and there is no key here.
import { Account, Address, nativeToScVal, Networks, Operation, scValToNative, StrKey, TransactionBuilder, xdr } from "@stellar/stellar-sdk";
import { guardedFetch } from "@sik/preflight-harness";

export const MAINNET = { horizonUrl: "https://horizon.stellar.org", rpcUrl: "https://mainnet.sorobanrpc.com" };

const X = xdr as any; // eslint-disable-line

export interface Simulated {
  ledger: number;
  /** First line of the host error, when the call was refused. */
  error?: string;
  contractErrorCode?: number;
  value?: unknown;
  /** Addresses the call would need a signature from; "source" stands for the transaction source. */
  authorisers: string[];
  contractEvents: number;
  /** Entries the call would write. */
  writes: number;
}

export type Simulate = (contractId: string, fn: string, args: unknown[], source: string) => Promise<Simulated>;

/** Strings that are addresses become addresses, bigints i128, numbers u32. */
function scVal(a: unknown): xdr.ScVal {
  if (typeof a === "bigint") return nativeToScVal(a, { type: "i128" });
  if (typeof a === "number") return nativeToScVal(a, { type: "u32" });
  if (typeof a === "string" && (StrKey.isValidEd25519PublicKey(a) || StrKey.isValidContract(a))) return nativeToScVal(a, { type: "address" });
  return nativeToScVal(a);
}

export function parseSimulation(r: Record<string, any>): Simulated { // eslint-disable-line
  const ledger = Number(r["latestLedger"]);
  if (r["error"]) {
    const error = String(r["error"]).split("\n")[0]!.trim();
    const m = /Error\(Contract, #(\d+)\)/.exec(error);
    return { ledger, error, ...(m ? { contractErrorCode: Number(m[1]) } : {}), authorisers: [], contractEvents: 0, writes: 0 };
  }
  const result = r["results"]?.[0];
  const authorisers = ((result?.auth ?? []) as string[]).map((a) => {
    const c = X.SorobanAuthorizationEntry.fromXDR(a, "base64").credentials;
    return c.address ? Address.fromScAddress(c.address.address).toString() : "source";
  });
  const contractEvents = ((r["events"] ?? []) as string[]).filter((e) => X.DiagnosticEvent.fromXDR(e, "base64").event.type.name === "contract").length;
  const writes = r["transactionData"] ? X.SorobanTransactionData.fromXDR(r["transactionData"], "base64").resources.footprint.readWrite.length : 0;
  return { ledger, ...(result?.xdr ? { value: scValToNative(X.ScVal.fromXDR(result.xdr, "base64")) } : {}), authorisers, contractEvents, writes };
}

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
