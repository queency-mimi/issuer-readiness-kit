// SPDX-License-Identifier: Apache-2.0
// Live testnet questions about the demo token, asked from the browser with unsigned simulations. There is
// no key and no wallet here; only read RPC methods are ever sent, to one testnet endpoint.
import { Account, Address, nativeToScVal, Networks, Operation, scValToNative, StrKey, TransactionBuilder, xdr } from "@stellar/stellar-sdk";

export const TESTNET_RPC = "https://soroban-testnet.stellar.org";

/** Errors the demo token (OpenZeppelin stellar-tokens 0.7.1) raises on a transfer. */
const REFUSALS: Record<number, string> = {
  302: "The destination address is frozen.",
  303: "The sender does not have enough unfrozen balance.",
  304: "The address has not been verified in the identity registry.",
  305: "A compliance rule refused the transfer.",
  1000: "The token is paused.",
};

export interface LiveAnswer {
  ledger: number;
  canReceive: boolean;
  reason: string;
  balance: string;
  frozen: boolean;
  totalSupply: string;
}

export async function askToken(input: { token: string; sender: string; destination: string }, fetchImpl: typeof fetch = fetch): Promise<LiveAnswer> {
  const { token, sender, destination } = input;
  if (!StrKey.isValidEd25519PublicKey(destination) && !StrKey.isValidContract(destination)) {
    throw new Error("Enter a Stellar account (G...) or contract (C...) address.");
  }
  const address = (a: string) => new Address(a).toScVal();
  let ledger = 0;
  const simulate = async (fn: string, args: xdr.ScVal[]): Promise<{ value?: unknown; error?: string }> => {
    const tx = new TransactionBuilder(new Account(sender, "0"), { fee: "100", networkPassphrase: Networks.TESTNET })
      .addOperation(Operation.invokeContractFunction({ contract: token, function: fn, args }))
      .setTimeout(30)
      .build();
    const res = await fetchImpl(TESTNET_RPC, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "simulateTransaction", params: { transaction: tx.toXDR() } }),
    });
    if (!res.ok) throw new Error(`The testnet RPC answered HTTP ${res.status}.`);
    const body = (await res.json()) as { result?: { latestLedger: number; error?: string; results?: { xdr: string }[] }; error?: { message: string } };
    if (!body.result) throw new Error(body.error?.message ?? "The testnet RPC gave no result.");
    ledger = body.result.latestLedger;
    if (body.result.error) return { error: body.result.error.split("\n")[0]! };
    const out = body.result.results?.[0]?.xdr;
    return { value: out ? scValToNative((xdr.ScVal as any).fromXDR(out, "base64")) : undefined }; // eslint-disable-line
  };
  const read = async (fn: string, args: xdr.ScVal[]): Promise<unknown> => {
    const r = await simulate(fn, args);
    if (r.error) throw new Error(`Reading ${fn} failed. The token may not exist since the last testnet reset. ${r.error}`);
    return r.value;
  };

  const totalSupply = String(await read("total_supply", []));
  const balance = String(await read("balance", [address(destination)]));
  const frozen = Boolean(await read("is_frozen", [address(destination)]));
  const transfer = await simulate("transfer", [address(sender), address(destination), nativeToScVal(1n, { type: "i128" })]);
  const code = Number(/Error\(Contract, #(\d+)\)/.exec(transfer.error ?? "")?.[1]);
  const reason = !transfer.error ? "A transfer of 1 token from the sender would succeed." : (REFUSALS[code] ?? transfer.error);
  return { ledger, canReceive: !transfer.error, reason, balance, frozen, totalSupply };
}
