// SPDX-License-Identifier: Apache-2.0
// The token invariants that can be observed on an asset's contract form without writing anything.
import { probeSac, READ_ONLY_PROBES, sacId, type Probe } from "../mainnet/probes.ts";
import { ENDPOINTS, type AssetReport, type AssetRef, type Network } from "./inspect.ts";
import { rpcSimulator } from "./simulate.ts";

export interface Behaviour {
  status: "run" | "not-checked";
  reason?: string;
  probes: Probe[];
  /** Properties this reading cannot answer: they need a transaction or a supply figure. */
  notRead: number;
}

const NOT_READ = 16;

export async function checkBehaviour(
  input: AssetRef & { network: Network; contractStatus: AssetReport["contract"]["status"]; otherAccount: string | undefined },
  fetchImpl: typeof fetch = globalThis.fetch.bind(globalThis),
): Promise<Behaviour> {
  const unchecked = (reason: string): Behaviour => ({ status: "not-checked", reason, probes: [], notRead: NOT_READ });
  if (input.contractStatus === "not-deployed") return unchecked("This asset has no contract form yet, so there is no contract to ask.");
  const other = input.otherAccount;
  if (!other) return unchecked("No account other than the issuer holds this asset, and one is needed to ask as.");
  const { rpc, passphrase } = ENDPOINTS[input.network];
  const simulate = rpcSimulator(rpc, passphrase, fetchImpl);
  try {
    // A contract that cannot answer at all would otherwise read as failing every property.
    const alive = await simulate(sacId(input, passphrase), "decimals", [], other);
    if (alive.error) return unchecked(`The contract form of this asset did not answer: ${alive.error}`);
    const probes = await probeSac(input, other, simulate, passphrase);
    return { status: "run", probes: probes.filter((p) => READ_ONLY_PROBES.includes(p.id)), notRead: NOT_READ };
  } catch (e) {
    return unchecked(`The network could not be asked: ${e instanceof Error ? e.message : String(e)}`);
  }
}
