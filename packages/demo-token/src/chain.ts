// SPDX-License-Identifier: Apache-2.0
// Small Soroban RPC helpers for testnet. Every write goes through `send`, which refuses any other network.
import { Contract, Keypair, Networks, rpc, scValToNative, TransactionBuilder, Address, nativeToScVal } from "@stellar/stellar-sdk";
import type { Transaction, xdr } from "@stellar/stellar-sdk";

export const TESTNET_RPC = "https://soroban-testnet.stellar.org";
export const TESTNET_PASSPHRASE: string = Networks.TESTNET;

export const address = (a: string): xdr.ScVal => new Address(a).toScVal();
export const i128 = (n: bigint | number): xdr.ScVal => nativeToScVal(BigInt(n), { type: "i128" });
export const bool = (b: boolean): xdr.ScVal => nativeToScVal(b);

export function testnetServer(rpcUrl: string = TESTNET_RPC): rpc.Server {
  return new rpc.Server(rpcUrl);
}

/** Retries transport failures only; the shared testnet RPC drops requests now and then. */
async function retry<T>(f: () => Promise<T>, tries = 5): Promise<T> {
  let last: unknown;
  for (let i = 0; i < tries; i++) {
    try {
      return await f();
    } catch (e) {
      last = e;
      await new Promise((r) => setTimeout(r, 1500 * (i + 1)));
    }
  }
  throw last;
}

export async function fund(server: rpc.Server, account: string): Promise<void> {
  await retry(async () => {
    const r = await fetch(`https://friendbot.stellar.org?addr=${encodeURIComponent(account)}`, { signal: AbortSignal.timeout(60_000) });
    if (!r.ok) {
      const body = await r.text();
      if (!/createAccountAlreadyExist|already funded/.test(body)) throw new Error(`friendbot ${r.status}: ${body.slice(0, 200)}`);
    }
  });
  await retry(() => server.getAccount(account), 8);
}

export interface Sent {
  hash: string;
  ledger: number;
  returnValue: unknown;
}

/** Build, simulate, sign with `source` and submit one operation, then wait for it. Testnet only (G-VALUE). */
export async function send(server: rpc.Server, source: Keypair, operation: xdr.Operation, passphrase: string = TESTNET_PASSPHRASE): Promise<Sent> {
  if (passphrase !== TESTNET_PASSPHRASE) throw new Error("writes run on testnet only (G-VALUE)");
  const network = await retry(() => server.getNetwork());
  if (network.passphrase !== TESTNET_PASSPHRASE) throw new Error(`RPC is not testnet (${network.passphrase}); refusing to write (G-VALUE)`);
  const account = await retry(() => server.getAccount(source.publicKey()));
  const built = new TransactionBuilder(account, { fee: "1000000", networkPassphrase: passphrase }).addOperation(operation).setTimeout(180).build();
  const tx: Transaction = await retry(() => server.prepareTransaction(built), 3);
  tx.sign(source);
  const sent = await server.sendTransaction(tx);
  if (sent.status === "ERROR") throw new Error(`send failed: ${sent.errorResult?.toXdr("base64")}`);
  for (let i = 0; i < 60; i++) {
    await new Promise((r) => setTimeout(r, 1500));
    const r = await retry(() => server.getTransaction(sent.hash));
    if (r.status === "SUCCESS") return { hash: sent.hash, ledger: r.ledger, returnValue: r.returnValue ? scValToNative(r.returnValue) : undefined };
    if (r.status === "FAILED") throw new Error(`transaction ${sent.hash} failed`);
  }
  throw new Error(`transaction ${sent.hash} timed out`);
}

export function invoke(server: rpc.Server, source: Keypair, contractId: string, fn: string, ...args: xdr.ScVal[]): Promise<Sent> {
  return send(server, source, new Contract(contractId).call(fn, ...args));
}

export interface Simulated {
  ok: boolean;
  /** Decoded return value when ok. */
  value?: unknown;
  /** The host error text when not ok. */
  error?: string;
  ledger: number;
}

/** Read-only call by simulation. `sourceAddress` only has to be an existing account; nothing is signed. */
export async function simulate(server: rpc.Server, sourceAddress: string, contractId: string, fn: string, ...args: xdr.ScVal[]): Promise<Simulated> {
  const account = await retry(() => server.getAccount(sourceAddress));
  const tx = new TransactionBuilder(account, { fee: "100", networkPassphrase: TESTNET_PASSPHRASE }).addOperation(new Contract(contractId).call(fn, ...args)).setTimeout(60).build();
  const sim = await retry(() => server.simulateTransaction(tx));
  if (rpc.Api.isSimulationError(sim)) return { ok: false, error: sim.error, ledger: sim.latestLedger };
  return { ok: true, value: sim.result ? scValToNative(sim.result.retval) : undefined, ledger: sim.latestLedger };
}

export async function read(server: rpc.Server, sourceAddress: string, contractId: string, fn: string, ...args: xdr.ScVal[]): Promise<unknown> {
  const r = await simulate(server, sourceAddress, contractId, fn, ...args);
  if (!r.ok) throw new Error(`${fn}: ${r.error}`);
  return r.value;
}
