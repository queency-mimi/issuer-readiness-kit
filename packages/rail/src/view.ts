// SPDX-License-Identifier: Apache-2.0
// The watcher's reads, through one provider per chain.
import { rpc, scValToNative } from "@stellar/stellar-sdk";
import { createPublicClient, http, parseAbi, type Hex } from "viem";
import { RAIL_ABI, railKey, readRail, stellarBurns } from "./chains.ts";
import type { Deployment } from "./deployment.ts";
import { chainWord, digest } from "./message.ts";
import { bytesVal } from "./submit.ts";
import type { Mint, View } from "./watch.ts";

const SUPPLY = parseAbi(["function totalSupply() view returns (uint256)"]);
const TIMEOUT = 5_000;
const LOG_RANGE = 100n; // the most blocks public Monad providers return logs for
const OVERLAP = 5; // providers answer from several machines, some slightly behind

export function chainView(d: Deployment, stellarUrl: string, evmUrl: string): View {
  const server = new rpc.Server(stellarUrl, { timeout: TIMEOUT });
  const evm = createPublicClient({ transport: http(evmUrl, { timeout: TIMEOUT, retryCount: 1 }) });
  const stellarBurn = stellarBurns(stellarUrl, d.stellar.passphrase, d.stellar.rail);
  const network = chainWord(d.evm.chainId);
  let fromLedger = 0;
  let fromBlock = 0n;

  const evmMints = async (): Promise<Mint[]> => {
    const latest = await evm.getBlockNumber({ cacheTime: 0 });
    if (fromBlock === 0n) fromBlock = latest - LOG_RANGE + 1n;
    const found: Mint[] = [];
    while (fromBlock <= latest) {
      const end = fromBlock + LOG_RANGE - 1n;
      const toBlock = end < latest ? end : latest;
      const logs = await evm.getContractEvents({ address: d.evm.rail, abi: RAIL_ABI, eventName: "Minted", fromBlock, toBlock, strict: true });
      found.push(...logs.map((l) => ({ on: "evm" as const, nonce: l.args.nonce, digest: l.args.digest })));
      fromBlock = toBlock + 1n;
    }
    fromBlock -= BigInt(OVERLAP);
    return found;
  };

  const stellarMints = async (): Promise<Mint[]> => {
    if (fromLedger === 0) fromLedger = (await server.getLatestLedger()).sequence - 20;
    const r = await server.getEvents({ startLedger: fromLedger, filters: [{ type: "contract", contractIds: [d.stellar.rail] }], limit: 1_000 });
    if (r.events.length === 1_000) throw new Error("more events than one page; the supply check still covers them");
    const found: Mint[] = [];
    for (const e of r.events) {
      const topic = e.topic.map((t) => scValToNative(t) as unknown);
      if (topic[0] !== "minted") continue;
      const data = scValToNative(e.value) as { digest: Uint8Array };
      found.push({ on: "stellar", nonce: topic[2] as bigint, digest: `0x${Buffer.from(data.digest).toString("hex")}` });
    }
    fromLedger = Math.max(fromLedger, r.latestLedger - OVERLAP);
    return found;
  };

  return {
    evmSupply: () => evm.readContract({ address: d.evm.token, abi: SUPPLY, functionName: "totalSupply" }),
    outstanding: async () => ((await readRail(server, railKey(d.stellar.rail, "Outstanding", bytesVal(network)))) as bigint | null) ?? 0n,
    newMints: async () => (await Promise.all([evmMints(), stellarMints()])).flat(),
    burnDigest: async (side, nonce): Promise<Hex | null> => {
      if (side === "stellar") {
        const message = await stellarBurn(nonce);
        return message && digest(message);
      }
      const [recorded] = await evm.readContract({ address: d.evm.rail, abi: RAIL_ABI, functionName: "burned", args: [nonce] });
      return BigInt(recorded) === 0n ? null : recorded;
    },
  };
}
