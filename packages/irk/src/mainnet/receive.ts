// SPDX-License-Identifier: Apache-2.0
// "Can this destination receive this token?" asked of each library on a captured mainnet state, next to what
// simulating the transfer says. No investor accounts are used: the destinations are the issuer itself, an
// address that has never existed, and another token issuer's public account that holds no line for this one.
// Libraries that need a sender get a third issuer's public account (they refuse to treat the issuer as one);
// anything they say about the sender is kept out of the receive verdict.
import { createAllAdapters, isApplicable } from "@sik/preflight-harness";
import type { CaseFile, ReceiveVerdict, StateSnapshot } from "@sik/preflight-harness";
import type { MainnetTarget } from "./targets.ts";

export type DestinationKind = "issuer" | "never-created" | "no-trustline";

export interface Destination {
  kind: DestinationKind;
  address: string;
}

export interface ReceiveCase {
  destination: Destination;
  /** What simulating `transfer(issuer, destination, 1)` on the asset contract returned. */
  ledgerSays: { ok: true } | { ok: false; contractErrorCode?: number };
  libraries: { adapterId: string; version: string; verdict: string; libraryStatus: string; reasons: string[]; unmapped: string[]; error?: string }[];
}

export function caseFor(target: MainnetTarget, d: Destination, sender: string): CaseFile {
  return {
    schema: "sik.case/1",
    caseId: `mainnet.${target.id}.${d.kind}`,
    title: `${target.code}: ${d.kind} destination (mainnet, read-only)`,
    tags: ["@mainnet-readonly"],
    input: { network: "mainnet", destination: d.address, asset: { kind: "classic", code: target.code, issuer: target.issuer }, amount: "0.0000001", sender },
    expected: { verdict: d.kind === "issuer" ? "can_receive" : "cannot_receive", mustReport: [], mustNotReport: [], rationale: "[I] Follows from the destination's state." },
    captured: true,
  };
}

const compact = (v: ReceiveVerdict) => ({
  adapterId: v.adapterId,
  version: v.adapterVersion,
  verdict: v.verdict,
  libraryStatus: v.libraryStatus,
  reasons: v.reasons.map((r) => r.code),
  unmapped: v.unmapped,
  ...(v.error ? { error: v.error.kind } : {}),
});

/** Replay every applicable library offline over the captured state. */
export async function replayLibraries(target: MainnetTarget, d: Destination, sender: string, state: StateSnapshot): Promise<ReceiveCase["libraries"]> {
  const testCase = caseFor(target, d, sender);
  const out: ReceiveCase["libraries"] = [];
  for (const a of createAllAdapters()) {
    if (isApplicable(a.capabilities(), testCase)) out.push(compact(await a.replay(testCase, state)));
  }
  return out;
}
