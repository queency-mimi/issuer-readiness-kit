// SPDX-License-Identifier: Apache-2.0
import { SECTION_NAMES, count, type EvidencePack } from "../data.ts";
import { href, type Route } from "../route.ts";
import { PageHeader, ProvenanceChip, StatTile, StatusLabel } from "../ui/kit";
import { Banner, provenanceOf } from "./shared.tsx";

const RESULTS = [
  ["pass", "pass", "pass"],
  ["fail", "fail", "fail"],
  ["not-checked", "skipped", "not checked"],
] as const;

export function Overview({ pack, route }: { pack: EvidencePack; route: Route }) {
  const { pass, fail, notChecked } = pack.summary;
  const total = pass + fail + notChecked;
  // A third party's name is the title; the "no affiliation" wording stays directly under it.
  const [, name, observed] = /^(.*?) \((third-party[^)]*)\)$/.exec(pack.token.label) ?? [];
  const title = name ?? pack.token.label;
  const note = observed ? `${observed[0]!.toUpperCase()}${observed.slice(1)}. ` : "";
  return (
    <>
      <PageHeader title={title} lede={`${note}Five questions about one token, each line answered from recorded evidence or marked not checked.`} meta={<ProvenanceChip {...provenanceOf(pack)} />} />
      <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-4">
        <StatTile className="md:col-span-2" hero label="Lines that failed" value={fail} footnote={`Out of ${total} lines. Each one is listed in the evidence pack.`} />
        <StatTile label="Lines that passed" value={pass} />
        <StatTile label="Lines not checked" value={notChecked} footnote="Open questions, not passes." />
      </div>

      <ul role="list" className="mt-8 overflow-hidden rounded-md border border-line bg-surface">
        {pack.sections.map((s) => (
          <li key={s.id} className="border-b border-line last:border-b-0">
            <a href={href({ ...route, view: s.id })} className="grid grid-cols-1 gap-2 px-4 py-4 transition-colors duration-[120ms] ease-settle hover:bg-sunken md:grid-cols-[minmax(0,1fr)_auto] md:items-center">
              <span className="min-w-0">
                <span className="block text-base font-semibold text-ink">{SECTION_NAMES[s.id]}</span>
                <span className="block text-sm text-ink-2">{s.question}</span>
              </span>
              <span className="flex flex-wrap items-center gap-4 text-sm tabular">
                {RESULTS.map(([result, status, word]) => {
                  const n = count(s.lines, result);
                  // A zero is plain text: a status colour on "0 fail" reads as a failure.
                  return n ? <StatusLabel key={result} status={status} label={`${n} ${word}`} /> : <span key={result} className="text-ink-3">0 {word}</span>;
                })}
              </span>
            </a>
          </li>
        ))}
      </ul>
      <div className="mt-8">
        <Banner pack={pack} />
      </div>
    </>
  );
}
