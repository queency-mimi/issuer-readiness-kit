// SPDX-License-Identifier: Apache-2.0
import { useState } from "react";
import { SECTION_NAMES, count, type EvidencePack, type Result, type SectionId } from "../data.ts";
import { Button, DataTable, PageHeader, ProvenanceChip, StatusTable, truncateMiddle } from "../ui/kit";
import { Banner, provenanceOf, rowOf } from "./shared.tsx";

type Filter = "all" | Result;
const FILTERS: [Filter, string][] = [["all", "All"], ["fail", "Fail"], ["pass", "Pass"], ["not-checked", "Not checked"]];
const ORDER: Record<Result, number> = { fail: 0, pass: 1, "not-checked": 2 };

/** Which of a pack's record tables belong under which section. */
const TABLE_OF: Partial<Record<SectionId, RegExp>> = { controls: /operations/i, "record-date": /^Holders/ };

/** Long hashes and addresses are middle-truncated; the full value stays in the tooltip. */
const cell = (value: string) => (/^[A-Za-z0-9]{40,}$/.test(value) ? <span title={value}>{truncateMiddle(value, 6, 6)}</span> : value);

export function SectionView({ pack, id }: { pack: EvidencePack; id: SectionId }) {
  const [filter, setFilter] = useState<Filter>("all");
  const section = pack.sections.find((s) => s.id === id)!;
  const lines = section.lines.filter((l) => filter === "all" || l.result === filter).sort((a, b) => ORDER[a.result] - ORDER[b.result]);
  const tables = pack.tables.filter((t) => TABLE_OF[id]?.test(t.title));
  return (
    <>
      <PageHeader title={SECTION_NAMES[id]} lede={section.question} meta={<ProvenanceChip {...provenanceOf(pack)} />} />
      {id === "dtc" && (
        <div className="mb-5">
          <Banner pack={pack} />
        </div>
      )}
      <div role="group" aria-label="Filter lines" className="mb-3 flex flex-wrap gap-1.5">
        {FILTERS.map(([value, label]) => (
          <Button key={value} variant={filter === value ? "secondary" : "ghost"} aria-pressed={filter === value} onClick={() => setFilter(value)}>
            {label}
            <span className="tabular text-ink-3">{value === "all" ? section.lines.length : count(section.lines, value)}</span>
          </Button>
        ))}
      </div>
      {lines.length > 0 ? <StatusTable rows={lines.map(rowOf)} /> : <p className="rounded-md border border-line bg-surface px-4 py-6 text-sm text-ink-2">No line in this section has that result.</p>}
      {tables.map((t) => (
        <div key={t.title} className="mt-8">
          <DataTable
            caption={t.title}
            meta={<ProvenanceChip {...provenanceOf(pack)} />}
            dense
            maxHeight={420}
            rows={t.rows.map((r, i) => ({ r, key: String(i) }))}
            rowKey={(row) => row.key}
            columns={t.columns.map((header, i) => ({ key: header, header, mono: true, cell: (row: { r: string[] }) => cell(row.r[i]!) }))}
          />
        </div>
      ))}
    </>
  );
}
