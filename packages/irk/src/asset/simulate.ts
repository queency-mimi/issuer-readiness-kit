// SPDX-License-Identifier: Apache-2.0
// What one simulated contract call said. Browser-safe: no Node imports.
import { Account, Address, nativeToScVal, Operation, scValToNative, StrKey, TransactionBuilder, xdr } from "@stellar/stellar-sdk";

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
export function scVal(a: unknown): xdr.ScVal {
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

/** Simulate calls on one network. Nothing is signed: the source account is only named. */
export function rpcSimulator(url: string, passphrase: string, fetchImpl: typeof fetch): Simulate {
  return async (contractId, fn, args, source) => {
    const tx = new TransactionBuilder(new Account(source, "0"), { fee: "100", networkPassphrase: passphrase })
      .addOperation(Operation.invokeContractFunction({ contract: contractId, function: fn, args: args.map(scVal) }))
      .setTimeout(30)
      .build();
    const res = await fetchImpl(url, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "simulateTransaction", params: { transaction: tx.toXDR() } }),
      signal: AbortSignal.timeout(20_000),
    });
    if (!res.ok) throw new Error(`The network answered HTTP ${res.status}.`);
    const body = (await res.json()) as { result?: Record<string, unknown>; error?: { message?: string } };
    if (!body.result) throw new Error(body.error?.message ?? "The network gave no result.");
    return parseSimulation(body.result);
  };
}
