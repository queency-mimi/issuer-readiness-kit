// SPDX-License-Identifier: Apache-2.0
// Proves Stellar burns to the EVM rail with the signatures of Stellar's own validators. Uses no signer and no secret of
// the rail: its key only pays gas, and anyone could run one.
import { rpc, scValToNative } from "@stellar/stellar-sdk";
import { testnetServer, TESTNET_PASSPHRASE } from "@sik/demo-token/chain";
import { parseEventLogs, toHex, type Hex } from "viem";
import { buildProof, checkpointOf, decode, hearVotes, ledgerFromMeta, outcomeBytes, RAIL_ABI, readCheckpoint, stellarParts, TESTNET_PEERS, testnetTrust, type BurnPlace, type BurnProof, type Ledger } from "../src/index.ts";
import { evmClient, evmWallet, keys, record } from "./env.ts";

const ARCHIVES = [1, 2, 3].map((n) => `https://history.stellar.org/prd/core-testnet/core_testnet_00${n}`);
const POLL_MS = 2_000;
const LIVE_FIRST = 60; // seconds before the slower archives are asked as well
const LIVE_LEDGERS = 6; // from the burn's ledger on
const LOOK_BACK = 8_000; // ledgers, about eleven hours; older burns can be proven by their hash
const HEAD_START = 60; // seconds the signers get before a proof mints in their place
const KEEP = 4; // checkpoints held in memory

export interface FoundBurn {
  hash: string;
  place: BurnPlace;
  message: Hex;
  nonce: bigint;
  /** When its ledger closed, in seconds. */
  at: number;
}
export interface Proven {
  tx: Hex;
  /** The votes came straight from the validators, not from their archives. */
  live: boolean;
  /** The rail minted because of this proof: the signers had not. */
  minted: boolean;
  gas: bigint;
  bytes: number;
  validators: number[];
}

export function makeProver(log: (line: string) => void = () => {}) {
  const d = record();
  if (!d.verifier) throw new Error("this deployment has no light client");
  const server = testnetServer();
  const trust = testnetTrust(TESTNET_PASSPHRASE);
  const railId = Buffer.from(stellarParts(d.stellar.rail).raw.slice(2), "hex");
  const rail = { address: d.evm.rail, abi: RAIL_ABI } as const;
  const wallet = evmWallet(keys().evm.prover);
  const files = new Map<number, Map<number, Ledger>>();
  const votes = hearVotes(TESTNET_PEERS, trust, log);

  /** RPC keeps transactions for about a week. */
  async function find(hash: string): Promise<FoundBurn> {
    const r = await server.getTransaction(hash);
    if (r.status !== rpc.Api.GetTransactionStatus.SUCCESS || !r.returnValue) throw new Error(`${hash} is not a successful contract call that this provider still has`);
    const events = r.events.contractEventsXdr[0] ?? [];
    const eventIndex = events.findIndex((e) => e.contractId && railId.equals(Buffer.from(e.contractId.toXdr())) && scValToNative(e.body.v0.topics[0]!) === "burned");
    if (eventIndex < 0) throw new Error(`${hash} holds no burn of this rail`);
    const message = toHex((scValToNative(events[eventIndex]!.body.v0.data) as { message: Uint8Array }).message);
    return { hash, place: { ledger: r.ledger, outcome: outcomeBytes(r.returnValue.toXdr(), events.map((e) => e.toXdr())), eventIndex }, message, nonce: decode(message).nonce, at: r.createdAt };
  }

  async function checkpoint(n: number): Promise<Map<number, Ledger> | null> {
    if (files.has(n)) return files.get(n)!;
    for (const [i, a] of ARCHIVES.entries()) {
      try {
        const c = await readCheckpoint(a, n);
        if (c) files.set(n, c);
        if (files.size > KEEP) files.delete(files.keys().next().value!);
        return c;
      } catch (e) {
        if (i === ARCHIVES.length - 1) throw e;
      }
    }
    return null;
  }

  const isProven = (nonce: bigint) => evmClient.readContract({ ...rail, functionName: "proven", args: [nonce] });

  /** Seconds after the burn: the ledgers from RPC, the votes from the validators themselves. */
  async function live(place: BurnPlace): Promise<BurnProof | null> {
    if (votes.of(place.ledger + 1).length < trust.threshold) return null;
    const r = await server._getLedgers({ startLedger: place.ledger, pagination: { limit: LIVE_LEDGERS } });
    return buildProof(new Map(r.ledgers.map((l) => [l.sequence, ledgerFromMeta(Buffer.from(l.metadataXdr, "base64"), votes.of(l.sequence))])), place, trust);
  }

  /** Minutes after the burn, for as long as the archives exist. */
  async function archived(place: BurnPlace): Promise<BurnProof | null> {
    const first = checkpointOf(place.ledger);
    const here = await checkpoint(first);
    if (!here) return null;
    // The ledger that confirms the burn can be in the next file.
    const next = place.ledger === first ? await checkpoint(first + 64) : null;
    return buildProof(new Map([...here, ...(next ?? [])]), place, trust);
  }

  /** Null while there is not enough evidence yet. */
  async function prove(b: FoundBurn): Promise<Proven | null> {
    let fromLive = true;
    let proof = await live(b.place).catch((e: Error) => (log(`live: ${e.message.split("\n")[0]}`), null));
    if (!proof && Date.now() / 1000 - b.at > LIVE_FIRST) {
      fromLive = false;
      proof = await archived(b.place);
    }
    if (!proof) return null;
    const minted = BigInt(await evmClient.readContract({ ...rail, functionName: "minted", args: [b.nonce] })) === 0n;
    if (minted && Date.now() / 1000 - b.at < HEAD_START) return null;
    const { request } = await evmClient.simulateContract({ ...rail, functionName: "prove", args: [b.message, proof], account: wallet.account });
    const tx = await wallet.writeContract(request);
    const r = await evmClient.waitForTransactionReceipt({ hash: tx });
    if (r.status !== "success") throw new Error(`the proof failed: ${tx}`);
    if (parseEventLogs({ abi: RAIL_ABI, eventName: "FalseMint", logs: r.logs }).length) throw new Error(`burn ${b.nonce}: the signers approved something else, and the rail has paused itself: ${tx}`);
    const bytes = [proof.txSet, proof.results, proof.outcome, ...proof.headers, ...proof.votes.map((v) => v.statement)].reduce((n, h) => n + h.length / 2 - 1, 0);
    return { tx, live: fromLive, minted, gas: r.gasUsed, bytes, validators: proof.votes.map((v) => Number(v.validator) + 1) };
  }

  const waiting = new Map<string, FoundBurn | null>();
  const done = new Set<string>();
  /** Tells a running prover about a burn before it would have seen it. */
  const watch = (hash: string) => void (done.has(hash) || waiting.has(hash) || waiting.set(hash, null));

  /** Proves every burn it sees, for good. A provider or archive that fails is asked again. */
  async function run(onProven: (b: FoundBurn, p: Proven) => void): Promise<never> {
    let from = 0;
    let said = "";
    const problem = (what: string, e: unknown) => {
      const line = `${what}: ${(e as Error).message.split("\n")[0]}`;
      if (line !== said) log(line);
      said = line;
    };
    for (;;) {
      try {
        if (from === 0) from = (await server.getLatestLedger()).sequence - LOOK_BACK;
        const r = await server.getEvents({ startLedger: from, filters: [{ type: "contract", contractIds: [d.stellar.rail] }], limit: 1_000 });
        for (const e of r.events) if (scValToNative(e.topic[0]!) === "burned") watch(e.txHash);
        // A full page means there is more after the last one.
        from = r.events.length === 1_000 ? r.events.at(-1)!.ledger : Math.max(from, r.latestLedger - 5);
      } catch (e) {
        problem("looking for burns", e);
      }
      for (const [hash, known] of waiting) {
        try {
          const b = known ?? (await find(hash));
          waiting.set(hash, b);
          const p = (await isProven(b.nonce)) ? null : await prove(b);
          if (p) onProven(b, p);
          if (p || (await isProven(b.nonce))) {
            waiting.delete(hash);
            done.add(hash);
          }
        } catch (e) {
          problem(`burn ${hash.slice(0, 8)}`, e);
        }
      }
      await new Promise((r) => setTimeout(r, POLL_MS));
    }
  }

  return { find, prove, isProven, run, watch, close: votes.close };
}
