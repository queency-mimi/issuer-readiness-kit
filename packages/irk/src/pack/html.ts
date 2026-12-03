// SPDX-License-Identifier: Apache-2.0
// One self-contained page per pack: no scripts, no network requests, prints cleanly.
import type { Basis, EvidencePack, Line, Result, SectionId } from "./types.ts";

const esc = (s: string): string => s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);

const WORD: Record<Result, string> = { pass: "Pass", fail: "Fail", "not-checked": "Not checked" };

const HEADING: Record<SectionId, string> = { receive: "Wallets", invariants: "Token behaviour", controls: "Controls and audit trail", "record-date": "Record date", dtc: "DTC-shaped requirements" };

const basisText = (b: Basis): string => (b.kind === "dtc-profile" ? `DTC profile, ${b.status}` : b.kind === "token-standard" ? `${b.name} standard` : "Kit check");

const CSS = `
:root{--bg:#FBFBFA;--card:#fff;--ink:#2F3437;--strong:#111;--muted:#787774;--line:#EAEAEA;
--pass-bg:#EDF3EC;--pass:#346538;--fail-bg:#FDEBEC;--fail:#9F2F2D;--skip-bg:#F1F0EC;--skip:#5F5E5A;--warn-bg:#FBF3DB;--warn:#956400}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--ink);font:15px/1.6 'SF Pro Display','Geist Sans','Switzer','Helvetica Neue',sans-serif}
main{max-width:62rem;margin:0 auto;padding:4rem 1.5rem 6rem}
h1,h2{font-family:'Lyon Text','Newsreader','Instrument Serif',Georgia,serif;color:var(--strong);font-weight:500;letter-spacing:-0.025em;line-height:1.1;margin:0}
h1{font-size:2.6rem}h2{font-size:1.7rem;margin-top:4.5rem}
h3{font-size:.95rem;color:var(--strong);margin:0}
p{margin:.5rem 0;overflow-wrap:anywhere}
.muted{color:var(--muted)}
code,.mono{font-family:'Geist Mono','SF Mono','JetBrains Mono',ui-monospace,monospace;font-size:.82em;overflow-wrap:anywhere}
.banner{margin:2rem 0;padding:1rem 1.25rem;border:1px solid #F0E3B8;border-radius:8px;background:var(--warn-bg);color:var(--warn)}
.counts{display:grid;grid-template-columns:repeat(3,1fr);gap:1px;background:var(--line);border:1px solid var(--line);border-radius:12px;overflow:hidden}
.counts div{background:var(--card);padding:1.25rem 1.5rem}
.counts b{display:block;font-size:2rem;font-weight:500;color:var(--strong);font-variant-numeric:tabular-nums}
dl{display:grid;grid-template-columns:max-content 1fr;gap:.35rem 1.5rem;margin:2rem 0}
dt{color:var(--muted)}dd{margin:0;overflow-wrap:anywhere}
.line{display:grid;grid-template-columns:7.5rem minmax(0,1fr);gap:1.25rem;padding:1.1rem 0;border-bottom:1px solid var(--line);break-inside:avoid}
.tag{justify-self:start;align-self:start;border-radius:9999px;padding:.15rem .7rem;font-size:.7rem;letter-spacing:.05em;text-transform:uppercase;white-space:nowrap}
.pass{background:var(--pass-bg);color:var(--pass)}.fail{background:var(--fail-bg);color:var(--fail)}.not-checked{background:var(--skip-bg);color:var(--skip)}
.meta{font-size:.8rem;color:var(--muted);margin-top:.35rem}
details{border-bottom:1px solid var(--line);padding:.9rem 0}
summary{cursor:pointer;color:var(--strong)}
.scroll{overflow-x:auto}
table{border-collapse:collapse;width:100%;margin-top:.75rem;font-size:.82rem}
th,td{text-align:left;vertical-align:top;padding:.45rem .75rem .45rem 0;border-bottom:1px solid var(--line)}
th{color:var(--muted);font-weight:500}
@media (max-width:34rem){main{padding:2rem 1rem 4rem}h1{font-size:2rem}.line{grid-template-columns:minmax(0,1fr);gap:.5rem}.counts{grid-template-columns:1fr}dl{grid-template-columns:minmax(0,1fr);gap:0}dd{margin-bottom:.6rem}}
@media print{body{background:#fff;font-size:11px}main{padding:0;max-width:none}h2{margin-top:2rem;break-after:avoid}}
`;

const lineHtml = (l: Line): string => `<div class="line"><span class="tag ${l.result}">${WORD[l.result]}</span><div>
<h3>${esc(l.title)}</h3><p>${esc(l.detail)}</p>
<div class="meta"><span class="mono">${esc(l.id)}</span> &middot; ${esc(basisText(l.basis))}${l.evidence.length ? ` &middot; ${l.evidence.map((e) => `<span class="mono">${esc(e)}</span>`).join(", ")}` : ""}</div></div></div>`;

export function renderHtml(pack: EvidencePack): string {
  const section = (id: SectionId, question: string, lines: Line[]): string => {
    const decided = lines.filter((l) => l.result !== "not-checked");
    const open = lines.filter((l) => l.result === "not-checked");
    // Long runs of unchecked lines are folded so the answered ones stay readable.
    const folded = open.length > 4 ? `<details><summary>${open.length} lines not checked</summary>${open.map(lineHtml).join("")}</details>` : open.map(lineHtml).join("");
    return `<section><h2>${HEADING[id]}</h2><p class="muted">${esc(question)}</p>${decided.map(lineHtml).join("")}${folded}</section>`;
  };
  const discrepancies = pack.discrepancies.length
    ? pack.discrepancies.map((d) => `<div class="line"><span class="tag fail">Fail</span><div><h3>${esc(d.title)}</h3><p>${esc(d.detail)}</p><div class="meta">${HEADING[d.section]} &middot; <span class="mono">${esc(d.line)}</span></div></div></div>`).join("")
    : `<p>No line failed. Lines marked not checked are open questions, not passes.</p>`;
  const tables = pack.tables
    .map((t) => `<details><summary>${esc(t.title)} (${t.rows.length})</summary><div class="scroll"><table><thead><tr>${t.columns.map((c) => `<th>${esc(c)}</th>`).join("")}</tr></thead><tbody>${t.rows.map((r) => `<tr>${r.map((c) => `<td class="mono">${esc(c)}</td>`).join("")}</tr>`).join("")}</tbody></table></div></details>`)
    .join("");
  const t = pack.token;
  return `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'">
<title>Readiness evidence: ${esc(t.label)}</title><style>${CSS}</style></head><body><main>
<h1>Readiness evidence</h1>
<p>${esc(t.label)}, Stellar ${t.network}</p>
<p class="banner">${esc(pack.banner)}</p>
<div class="counts"><div><b>${pack.summary.pass}</b>pass</div><div><b>${pack.summary.fail}</b>fail</div><div><b>${pack.summary.notChecked}</b>not checked</div></div>
<dl>
<dt>Asset</dt><dd class="mono">${esc(t.asset)}</dd>
<dt>Contract</dt><dd class="mono">${esc(t.contractId)}</dd>
<dt>Generated</dt><dd>${esc(pack.generatedAt)}</dd>
<dt>Basis</dt><dd>Computed from recorded ledger state; each file is listed with its hash below.</dd>
<dt>Requirement profile</dt><dd>${esc(pack.profile.id)} ${esc(pack.profile.version)}</dd>
<dt>Pack hash</dt><dd class="mono">${esc(pack.packHash)}</dd>
</dl>
<section><h2>Discrepancies</h2>${discrepancies}</section>
${pack.sections.map((s) => section(s.id, s.question, s.lines)).join("\n")}
<section><h2>Records</h2>${tables}</section>
<section><h2>Evidence files</h2><div class="scroll"><table><thead><tr><th>File</th><th>SHA-256</th></tr></thead><tbody>${pack.evidence.map((e) => `<tr><td class="mono">${esc(e.path)}</td><td class="mono">${esc(e.sha256)}</td></tr>`).join("")}</tbody></table></div>
<p class="muted">Check this pack and its files with <code>pnpm irk verify pack.json</code>.</p></section>
</main></body></html>
`;
}
