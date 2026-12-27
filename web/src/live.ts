// SPDX-License-Identifier: Apache-2.0
// Live testnet questions about the demo token, asked from the browser with unsigned simulations. There is
// no key and no wallet here; only read RPC methods are ever sent, to one testnet endpoint.
import { Account, Address, nativeToScVal, Networks, Operation, scValToNative, StrKey, TransactionBuilder, xdr } from "@stellar/stellar-sdk";
import { certificateFrom, REFUSALS as CERTIFICATE_REFUSALS, type Certificate, type CertificateRecord } from "../../packages/irk/src/certificate/compare.ts";

export const TESTNET_RPC = "https://soroban-testnet.stellar.org";

/** Errors the demo token (OpenZeppelin stellar-tokens 0.7.1) raises on a transfer. */
const REFUSALS: Record<number, string> = {
  302: "The destination address is frozen.",
  303: "The sender does not have enough unfrozen balance.",
  304: "The address has not been verified in the identity registry.",
  305: "A compliance rule refused the transfer.",
  1000: "The token is paused.",
};

const address = (a: string) => new Address(a).toScVal();

async function simulateCall(sender: string, contract: string, fn: string, args: xdr.ScVal[], fetchImpl: typeof fetch): Promise<{ ledger: number; value?: unknown; error?: string }> {
  const tx = new TransactionBuilder(new Account(sender, "0"), { fee: "100", networkPassphrase: Networks.TESTNET })
    .addOperation(Operation.invokeContractFunction({ contract, function: fn, args }))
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
  const ledger = body.result.latestLedger;
  if (body.result.error) return { ledger, error: body.result.error.split("\n")[0]! };
  const out = body.result.results?.[0]?.xdr;
  return { ledger, value: out ? scValToNative((xdr.ScVal as any).fromXDR(out, "base64")) : undefined }; // eslint-disable-line
}

const errorCode = (error: string | undefined): number => Number(/Error\(Contract, #(\d+)\)/.exec(error ?? "")?.[1]);

export interface CertificateAnswer {
  ledger: number;
  certificate: Certificate;
  /** Why each market refuses the token now, or null when it accepts it. */
  strictMarket: string | null;
  testMarket: string | null;
}

/** Reads the demo token's certificate now, and asks both markets whether they would list it. */
export async function askCertificate(record: Pick<CertificateRecord, "certificates" | "strictMarket" | "testMarket" | "token"> & { reviewer: { address: string } }, fetchImpl: typeof fetch = fetch): Promise<CertificateAnswer> {
  const reviewer = record.reviewer.address;
  const call = (contract: string, fn: string, args: xdr.ScVal[]) => simulateCall(reviewer, contract, fn, args, fetchImpl);
  const got = await call(record.certificates.contractId, "get", [address(reviewer), address(record.token)]);
  if (got.error || !got.value) throw new Error("No certificate on testnet. The network may have been reset since it was signed.");
  const refusal = async (market: string) => {
    const { error } = await call(market, "list", [address(record.token)]);
    return error ? (CERTIFICATE_REFUSALS[errorCode(error)] ?? error) : null;
  };
  return { ledger: got.ledger, certificate: certificateFrom(got.value), strictMarket: await refusal(record.strictMarket.contractId), testMarket: await refusal(record.testMarket.contractId) };
}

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
  let ledger = 0;
  const simulate = async (fn: string, args: xdr.ScVal[]) => {
    const r = await simulateCall(sender, token, fn, args, fetchImpl);
    ledger = r.ledger;
    return r;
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
  const reason = !transfer.error ? "A transfer of 1 token from the sender would succeed." : (REFUSALS[errorCode(transfer.error)] ?? transfer.error);
  return { ledger, canReceive: !transfer.error, reason, balance, frozen, totalSupply };
}
