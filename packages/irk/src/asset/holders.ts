// SPDX-License-Identifier: Apache-2.0
// Who holds a classic asset now: supply by where it sits, and how concentrated it is among accounts.
// Totals and shares only; holder addresses are never kept.
import { ENDPOINTS, type AssetRef, type Network } from "./inspect.ts";

/** Above this many holder accounts the list is not read: too slow from a browser. */
export const MAX_LISTED = 5000;
const PAGE = 200;

export interface Holders {
  supply: { total: string; inAccounts: string; inContracts: string; inPools: string; inClaimable: string };
  accounts: { authorized: number; limited: number; unauthorized: number };
  listed: {
    status: "complete" | "too-many" | "failed";
    result: "pass" | "not-checked";
    detail: string;
    /** Only when the list adds up. */
    withBalance?: number;
    largest?: string;
    largestTen?: string;
  };
}

const stroops = (amount: string | undefined): bigint => {
  const [whole, part = ""] = (amount ?? "0").split(".");
  return BigInt(whole! + part.padEnd(7, "0"));
};
const amount = (n: bigint): string => `${n / 10_000_000n}.${String(n % 10_000_000n).padStart(7, "0")}`;
const percent = (part: bigint, whole: bigint): string => {
  const basis = whole ? (part * 10_000n) / whole : 0n;
  return `${basis / 100n}.${String(basis % 100n).padStart(2, "0")}%`;
};

type Json = Record<string, any>; // eslint-disable-line

export async function readHolders(input: AssetRef & { network: Network }, fetchImpl: typeof fetch = globalThis.fetch.bind(globalThis)): Promise<{ holders: Holders; someHolder: string | undefined }> {
  const { horizon } = ENDPOINTS[input.network];
  const get = async (url: string): Promise<Json> => {
    const res = await fetchImpl(url, { signal: AbortSignal.timeout(30_000) });
    if (!res.ok) throw new Error(`Horizon answered HTTP ${res.status}.`);
    return (await res.json()) as Json;
  };
  const stats = (await get(`${horizon}/assets?asset_code=${encodeURIComponent(input.code)}&asset_issuer=${input.issuer}`))["_embedded"].records[0] as Json | undefined;
  if (!stats) throw new Error("The asset was not found.");
  const inAccounts = stroops(stats["balances"].authorized) + stroops(stats["balances"].authorized_to_maintain_liabilities) + stroops(stats["balances"].unauthorized);
  const [inContracts, inPools, inClaimable] = [stroops(stats["contracts_amount"]), stroops(stats["liquidity_pools_amount"]), stroops(stats["claimable_balances_amount"])];
  const total = inAccounts + inContracts + inPools + inClaimable;
  const accounts = { authorized: Number(stats["accounts"].authorized), limited: Number(stats["accounts"].authorized_to_maintain_liabilities), unauthorized: Number(stats["accounts"].unauthorized) };
  const count = accounts.authorized + accounts.limited + accounts.unauthorized;
  const tooMany = count > MAX_LISTED;

  const balances: bigint[] = [];
  let someHolder: string | undefined;
  let failure = "";
  try {
    let url = `${horizon}/accounts?asset=${encodeURIComponent(`${input.code}:${input.issuer}`)}&limit=${tooMany ? 2 : PAGE}&order=asc`;
    // A few pages of slack: holders can arrive while the list is read.
    for (let page = 0; page < MAX_LISTED / PAGE + 5; page++) {
      const body = await get(url);
      const records = body["_embedded"].records as Json[];
      for (const r of records) {
        if (r["id"] !== input.issuer) someHolder ??= String(r["id"]);
        const line = (r["balances"] as Json[]).find((b) => b["asset_code"] === input.code && b["asset_issuer"] === input.issuer);
        balances.push(stroops(line?.["balance"]));
      }
      if (tooMany || records.length < PAGE) break;
      url = String(body["_links"].next.href);
      if (!url.startsWith(`${horizon}/`)) throw new Error("Horizon pointed somewhere else for the next page.");
    }
  } catch (e) {
    failure = e instanceof Error ? e.message : String(e);
  }

  const sum = balances.reduce((a, b) => a + b, 0n);
  let listed: Holders["listed"];
  if (tooMany) {
    listed = { status: "too-many", result: "not-checked", detail: `More than ${MAX_LISTED} accounts hold this asset, so the list was not read and concentration is not known.` };
  } else if (failure) {
    listed = { status: "failed", result: "not-checked", detail: `The list of holders could not be read: ${failure}` };
  } else if (sum !== inAccounts) {
    listed = { status: "complete", result: "not-checked", detail: `The listed balances add to ${amount(sum)} but the reported total is ${amount(inAccounts)}. They differ; tokens moving during the read can cause this. Run it again.` };
  } else {
    const largest = [...balances].sort((a, b) => (a < b ? 1 : a > b ? -1 : 0));
    listed = {
      status: "complete",
      result: "pass",
      detail: "The balances of the listed accounts add up to the total Horizon reports for accounts.",
      withBalance: balances.filter((b) => b > 0n).length,
      largest: percent(largest[0] ?? 0n, total),
      largestTen: percent(largest.slice(0, 10).reduce((a, b) => a + b, 0n), total),
    };
  }
  return {
    holders: { supply: { total: amount(total), inAccounts: amount(inAccounts), inContracts: amount(inContracts), inPools: amount(inPools), inClaimable: amount(inClaimable) }, accounts, listed },
    someHolder,
  };
}
