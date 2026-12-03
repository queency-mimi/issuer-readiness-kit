// SPDX-License-Identifier: Apache-2.0
import { useState } from "react";
import { canonicalBytes, sha256Prefixed } from "@sik/canonical";
import { renderHtml } from "../../../packages/irk/src/pack/html.ts";
import { SECTION_NAMES, type EvidencePack } from "../data.ts";
import { Button, DataTable, Hash, PageHeader, ProvenanceChip, StatusLabel, StatusTable } from "../ui/kit";
import { Banner, provenanceOf } from "./shared.tsx";

function download(name: string, type: string, text: string): void {
  const url = URL.createObjectURL(new Blob([text], { type }));
  const a = Object.assign(document.createElement("a"), { href: url, download: name });
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export function PackView({ pack }: { pack: EvidencePack }) {
  const [sealed, setSealed] = useState<{ pack: string; ok: boolean }>();
  const check = () => {
    const { packHash, ...body } = pack;
    setSealed({ pack: packHash, ok: sha256Prefixed(canonicalBytes(body)) === packHash });
  };
  const result = sealed?.pack === pack.packHash ? sealed : undefined;
  return (
    <>
      <PageHeader
        title="Evidence pack"
        lede="The same answers as one sealed file, for a transfer agent or auditor to keep."
        meta={<ProvenanceChip {...provenanceOf(pack)} />}
        actions={
          <>
            <Button variant="primary" onClick={() => download(`readiness-${pack.token.id}.html`, "text/html", renderHtml(pack))}>
              Download page
            </Button>
            <Button onClick={() => download(`readiness-${pack.token.id}.json`, "application/json", `${JSON.stringify(pack, null, 2)}\n`)}>Download data</Button>
          </>
        }
      />
      <Banner pack={pack} />
      <div className="mt-6 rounded-md border border-line bg-surface p-4">
        <p className="text-sm text-ink-2">Pack hash</p>
        <p className="mt-1 break-all font-mono text-xs text-ink">{pack.packHash}</p>
        <div className="mt-3 flex flex-wrap items-center gap-3 text-sm" aria-live="polite">
          <Button onClick={check}>Check seal</Button>
          {result && <StatusLabel status={result.ok ? "pass" : "fail"} label={result.ok ? "Recomputed in this browser: matches" : "Does not match"} />}
        </div>
        <p className="mt-2 text-xs text-ink-3">This checks the pack's contents. The evidence files are checked with pnpm irk verify.</p>
      </div>

      <h2 className="mt-8 mb-3 text-lg font-semibold tracking-tight text-ink">Discrepancies</h2>
      {pack.discrepancies.length ? (
        <StatusTable rows={pack.discrepancies.map((d) => ({ id: d.line, name: d.title, status: "fail" as const, detail: <span className="block break-words">{d.detail} ({SECTION_NAMES[d.section]}, {d.line})</span> }))} />
      ) : (
        <p className="rounded-md border border-line bg-surface px-4 py-6 text-sm text-ink-2">No line failed. Lines marked not checked are open questions, not passes.</p>
      )}

      <div className="mt-8">
        <DataTable
          caption="Evidence files"
          rows={pack.evidence}
          rowKey={(e) => e.path}
          columns={[
            { key: "path", header: "File", mono: true, cell: (e) => <span className="break-all">{e.path}</span> },
            { key: "sha256", header: "SHA-256", cell: (e) => <Hash value={e.sha256} head={14} tail={6} /> },
          ]}
        />
      </div>
    </>
  );
}
