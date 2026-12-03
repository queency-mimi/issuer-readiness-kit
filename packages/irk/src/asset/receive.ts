// SPDX-License-Identifier: Apache-2.0
// Can these addresses receive a classic asset now? Accounts are answered from their own ledger entry, which
// says why; contracts by simulating a transfer on the asset's contract form. Reads only, no keys.
import { Account, Address, Asset, Contract, MuxedAccount, nativeToScVal, Operation, StrKey, TransactionBuilder } from "@stellar/stellar-sdk";
import { ENDPOINTS, type Answer, type AssetReport, type AssetRef, type Network } from "./inspect.ts";

export const MAX_ADDRESSES = 50;

export interface ReceiveAnswer {
  address: string;
  answer: Answer;
  detail: string;
}

export function parseAddresses(text: string): string[] {
  const all = [...new Set(text.split(/[\s,;]+/).filter(Boolean))];
  if (!all.length) throw new Error("Enter at least one address.");
  if (all.length > MAX_ADDRESSES) throw new Error(`Check at most ${MAX_ADDRESSES} addresses at a time.`);
  return all;
}

type Verdict = Omit<ReceiveAnswer, "address">;
const yes = (detail: string): Verdict => ({ answer: "yes", detail });
const no = (detail: string): Verdict => ({ answer: "no", detail });
const unknown = (detail: string): Verdict => ({ answer: "unknown", detail });

/** "12.5000000" to stroops. */
const stroops = (amount: string): bigint => {
  const [whole, part = ""] = amount.split(".");
  return BigInt(whole! + part.padEnd(7, "0"));
};

interface Input extends AssetRef {
  network: Network;
  contractStatus: AssetReport["contract"]["status"];
}

async function account(fetchImpl: typeof fetch, input: Input, address: string): Promise<Verdict> {
  const res = await fetchImpl(`${ENDPOINTS[input.network].horizon}/accounts/${address}`, { signal: AbortSignal.timeout(20_000) });
  if (res.status === 404) return no("The account does not exist yet. It has to be created before it can hold anything.");
  if (!res.ok) return unknown(`The account could not be read (HTTP ${res.status}). Try again in a moment.`);
  const body = (await res.json()) as { balances: Record<string, any>[]; data?: Record<string, string> }; // eslint-disable-line
  const memo = body.data?.["config.memo_required"] === "MQ==" ? " It asks for a memo with every payment." : "";
  if (address === input.issuer) return yes(`This is the issuer itself: tokens sent here are destroyed.${memo}`);
  const line = body.balances.find((b) => b["asset_code"] === input.code && b["asset_issuer"] === input.issuer);
  if (!line) return no("The account has not added this asset. Its owner has to add it first.");
  if (!line["is_authorized"]) {
    return no(line["is_authorized_to_maintain_liabilities"] ? "The issuer has limited this holder: it can keep existing offers but cannot receive." : "The holder is not approved by the issuer, or has been frozen.");
  }
  const room = stroops(line["limit"]) - stroops(line["balance"]) - stroops(line["buying_liabilities"] ?? "0");
  if (room <= 0n) return no("The holder's own limit is full.");
  return yes(`The asset is added and approved.${memo}`);
}

async function rpc(fetchImpl: typeof fetch, network: Network, method: string, params: unknown): Promise<Record<string, any> | null> { // eslint-disable-line
  const res = await fetchImpl(ENDPOINTS[network].rpc, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ jsonrpc: "2.0", id: 1, method, params }), signal: AbortSignal.timeout(20_000) });
  if (!res.ok) return null;
  return ((await res.json()) as { result?: Record<string, unknown> }).result ?? null;
}

async function contract(fetchImpl: typeof fetch, input: Input, address: string): Promise<Verdict> {
  if (input.contractStatus === "not-deployed") return unknown("This asset has no contract form yet, so there is no way to ask about a contract address.");
  // The ledger accepts a transfer to a contract address nobody has deployed, so look first.
  const found = await rpc(fetchImpl, input.network, "getLedgerEntries", { keys: [new Contract(address).getFootprint().toXDR("base64")] });
  if (!found) return unknown("The network could not be asked about this contract. Try again in a moment.");
  if (!found["entries"]?.length) return unknown("No live contract is at this address. A transfer might still be accepted, and the tokens could be stuck.");

  const { passphrase } = ENDPOINTS[input.network];
  const asset = new Asset(input.code, input.issuer).contractId(passphrase);
  const to = (a: string) => new Address(a).toScVal();
  const tx = new TransactionBuilder(new Account(input.issuer, "0"), { fee: "100", networkPassphrase: passphrase })
    .addOperation(Operation.invokeContractFunction({ contract: asset, function: "transfer", args: [to(input.issuer), to(address), nativeToScVal(1n, { type: "i128" })] }))
    .setTimeout(30)
    .build();
  const result = await rpc(fetchImpl, input.network, "simulateTransaction", { transaction: tx.toXDR() });
  if (!result) return unknown("The transfer could not be simulated. Try again in a moment.");
  if (!result["error"]) return yes("A simulated transfer succeeds. Whether this contract can send the tokens on again is not checked.");
  const error = String(result["error"]).split("\n")[0]!.trim();
  if (/Error\(Contract, #11\)/.test(error)) return no("The contract is not approved by the issuer, or has been frozen.");
  return unknown(`A simulated transfer failed for a reason this page does not recognise: ${error}`);
}

async function check(fetchImpl: typeof fetch, input: Input, address: string): Promise<Verdict> {
  try {
    if (StrKey.isValidEd25519PublicKey(address)) return await account(fetchImpl, input, address);
    if (StrKey.isValidContract(address)) return await contract(fetchImpl, input, address);
    if (StrKey.isValidMed25519PublicKey(address)) {
      const base = MuxedAccount.fromAddress(address, "0").baseAccount().accountId();
      const verdict = await account(fetchImpl, input, base);
      return { ...verdict, detail: `${verdict.detail} Checked the account behind this address, ${base}; the sub-account number is not checked.` };
    }
    return unknown("This is not a Stellar address. Addresses start with G, M or C.");
  } catch {
    return unknown("The network could not be reached for this address.");
  }
}

export async function checkReceivers(input: Input & { addresses: string[] }, fetchImpl: typeof fetch = globalThis.fetch.bind(globalThis)): Promise<ReceiveAnswer[]> {
  const out: ReceiveAnswer[] = [];
  // A few at a time: the public endpoints limit how fast one visitor may ask.
  for (let i = 0; i < input.addresses.length; i += 4) {
    const batch = input.addresses.slice(i, i + 4);
    out.push(...(await Promise.all(batch.map(async (address) => ({ address, ...(await check(fetchImpl, input, address)) })))));
  }
  return out;
}
