// SPDX-License-Identifier: Apache-2.0
// The slower half of a reading: who holds the asset now, then how its contract form behaves. Neither half
// failing stops the other from being reported.
import { checkBehaviour, type Behaviour } from "./behaviour.ts";
import { readHolders, type Holders } from "./holders.ts";
import type { AssetReport } from "./inspect.ts";

export interface Details {
  holders: Holders | null;
  behaviour: Behaviour;
}

export async function readDetails(report: AssetReport, fetchImpl: typeof fetch = globalThis.fetch.bind(globalThis)): Promise<Details> {
  const input = { ...report.asset, network: report.network };
  let read: Awaited<ReturnType<typeof readHolders>> | null = null;
  try {
    read = await readHolders(input, fetchImpl);
  } catch {
    read = null;
  }
  const behaviour = await checkBehaviour({ ...input, contractStatus: report.contract.status, otherAccount: read?.someHolder }, fetchImpl);
  if (!read && behaviour.status === "not-checked" && report.contract.status !== "not-deployed") {
    behaviour.reason = "The holders could not be read, so there was no account to ask as. Try again in a moment.";
  }
  return { holders: read?.holders ?? null, behaviour };
}
