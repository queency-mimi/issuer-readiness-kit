// SPDX-License-Identifier: Apache-2.0
import type { EvidencePack, Line } from "../data.ts";
import { GateNotice, type Provenance, type StatusRow } from "../ui/kit";

/** Where a pack's figures come from: recordings, never a live read. */
export const provenanceOf = (pack: EvidencePack): Provenance => ({
  kind: pack.token.network === "testnet" ? "testnet" : "recorded",
  date: pack.generatedAt.slice(0, 10),
  source: "evidence pack",
  note: "Computed from committed recordings of ledger state. Not a live read.",
});

export const Banner = ({ pack }: { pack: EvidencePack }) => (
  <GateNotice title="DTC-shaped, not DTC-certified">
    <p>{pack.banner.replace("DTC-shaped, not DTC-certified. ", "")}</p>
  </GateNotice>
);

const basis = (l: Line): string => (l.basis.kind === "dtc-profile" ? `DTC profile, ${l.basis.status}` : l.basis.kind === "token-standard" ? `${l.basis.name} standard` : "Kit check");

export const rowOf = (l: Line): StatusRow => ({
  id: l.id,
  name: l.title,
  status: l.result === "not-checked" ? "skipped" : l.result,
  detail: (
    <>
      <span className="block break-words">{l.detail}</span>
      <span className="mt-1 block break-words text-xs text-ink-3">
        <span className="font-mono">{l.id}</span>, {basis(l)}
        {l.evidence.length > 0 && <>, from <span className="font-mono">{l.evidence.join(", ")}</span></>}
      </span>
    </>
  ),
});
