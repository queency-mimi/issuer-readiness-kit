// SPDX-License-Identifier: Apache-2.0
// The bridge view's two sources: the demo desk (scripts/demo.ts), when this copy of the page has one, and the
// two chains themselves, read by the visitor's browser with no server of ours in between.
import type { DeskStatus, Direction, Transfer } from "../../packages/rail/src/desk.ts";

export type { DeskStatus, Direction, Step, Transfer } from "../../packages/rail/src/desk.ts";

const env = (import.meta as { env?: Record<string, string | undefined> }).env;
const DESK = env?.VITE_RAIL_DESK ?? "";

/** null when there is no desk behind this page, as on a static host. */
export async function deskStatus(fetchImpl: typeof fetch = fetch): Promise<DeskStatus | null> {
  try {
    const r = await fetchImpl(`${DESK}/api/status`, { signal: AbortSignal.timeout(5_000) });
    if (!r.ok || !r.headers.get("content-type")?.includes("json")) return null;
    return (await r.json()) as DeskStatus;
  } catch {
    return null;
  }
}

export async function startTransfer(direction: Direction): Promise<Transfer> {
  const r = await fetch(`${DESK}/api/transfers/${direction}`, { method: "POST", signal: AbortSignal.timeout(10_000) });
  const body = (await r.json()) as Transfer & { error?: string };
  if (!r.ok) throw new Error(body.error ?? `The server answered ${r.status}.`);
  return body;
}

export async function getTransfer(id: number): Promise<Transfer> {
  const r = await fetch(`${DESK}/api/transfers/${id}`, { signal: AbortSignal.timeout(5_000) });
  if (!r.ok) throw new Error(`The server answered ${r.status}.`);
  return (await r.json()) as Transfer;
}

export interface Supply {
  /** Left Stellar and has not come back, in token units of 7 decimals. */
  left: bigint;
  /** Exists on Monad. */
  there: bigint;
  /** Minted on the signers' word and not yet confirmed by Stellar's validators. */
  unproven: bigint;
}

export const STELLAR_RPC = "https://soroban-testnet.stellar.org";
export const MONAD_RPC = "https://testnet-rpc.monad.xyz";

/** Monad is read first: a transfer that lands between the two reads can then only look like one still on its way. */
export async function readSupply(d: { stellarRail: string; evmToken: string; evmRail: string; evmChainId: number }, fetchImpl: typeof fetch = fetch): Promise<Supply> {
  const { Address, scValToNative, xdr } = await import("@stellar/stellar-sdk");
  const call = async <T>(url: string, method: string, params: unknown): Promise<T> => {
    const r = await fetchImpl(url, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }), signal: AbortSignal.timeout(10_000) });
    const body = (await r.json()) as { result?: T; error?: { message: string } };
    if (body.result === undefined) throw new Error(body.error?.message ?? `HTTP ${r.status}`);
    return body.result;
  };
  const there = BigInt(await call<string>(MONAD_RPC, "eth_call", [{ to: d.evmToken, data: "0x18160ddd" }, "latest"])); // totalSupply()
  const unproven = BigInt(await call<string>(MONAD_RPC, "eth_call", [{ to: d.evmRail, data: "0x635182a7" }, "latest"])); // unproven()
  const network = new Uint8Array(32);
  new DataView(network.buffer).setUint32(28, d.evmChainId);
  const key = xdr.LedgerKey.contractData(
    new xdr.LedgerKeyContractData({
      contract: new Address(d.stellarRail).toScAddress(),
      key: xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("Outstanding"), xdr.ScVal.scvBytes(network as never)]),
      durability: xdr.ContractDataDurability.persistent,
    }),
  );
  const { entries } = await call<{ entries?: { xdr: string }[] }>(STELLAR_RPC, "getLedgerEntries", { keys: [key.toXdr("base64")] });
  const entry = entries?.[0];
  if (!entry) throw new Error("the bridge record was not found on Stellar testnet");
  const data = xdr.LedgerEntryData.fromXdr(entry.xdr, "base64");
  if (data.type !== "contractData") throw new Error("unexpected ledger entry");
  return { left: scValToNative(data.contractData.val) as bigint, there, unproven };
}

export const tokens = (units: bigint): string => (Number(units) / 1e7).toLocaleString("en-US", { maximumFractionDigits: 7 });
