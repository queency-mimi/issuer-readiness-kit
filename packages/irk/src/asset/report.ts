// SPDX-License-Identifier: Apache-2.0
// The saved form of one reading of an asset: what was answered, what was read to answer it, and a hash over
// both. Browser-safe. The hash shows the file was not altered; it does not show who made it.
import { canonicalBytes, sha256Prefixed } from "@sik/canonical";
import type { Behaviour } from "./behaviour.ts";
import type { Holders } from "./holders.ts";
import type { AssetReport, Level } from "./inspect.ts";
import type { ReceiveAnswer } from "./receive.ts";

export const SCHEMA = "sik.asset-report/1";
export const BANNER = "DTC-shaped, not DTC-certified. An observation from public data: no affiliation, endorsement, certification, audit or legal advice. DTC-shaped requirements are not checked in this report.";

export interface Source {
  request: string;
  status: number;
  sha256: string;
  /** Left out where the answer lists other people's accounts. */
  body?: string;
}

export interface ReportBody {
  asset: AssetReport;
  behaviour: Behaviour;
  holders: Holders | null;
  wallets: ReceiveAnswer[] | null;
  sources: Source[];
}

export interface SavedReport extends ReportBody {
  schema: typeof SCHEMA;
  banner: string;
  generatedAt: string;
  hash: string;
}

const text = (s: string) => new TextEncoder().encode(s);

/** A fetch that remembers what it was told. `keepBodies` false keeps hashes only. */
export function recorder(inner: typeof fetch, keepBodies = true): { fetch: typeof fetch; sources: Source[] } {
  const sources: Source[] = [];
  const record = (async (input: string, init?: RequestInit) => {
    let res: Response;
    try {
      res = await inner(input, init);
    } catch {
      // A dropped connection; every request here only reads, so asking again is safe.
      await new Promise((r) => setTimeout(r, 500));
      res = await inner(input, init?.signal ? { ...init, signal: AbortSignal.timeout(20_000) } : init);
    }
    const body = await res.clone().text();
    const url = String(input);
    const request = init?.body ? `POST ${url} ${String(init.body)}` : `GET ${url}`;
    const listsPeople = url.includes("/accounts?");
    sources.push({ request, status: res.status, sha256: sha256Prefixed(text(body)), ...(keepBodies && !listsPeople ? { body } : {}) });
    return res;
  }) as typeof fetch;
  return { fetch: record, sources };
}

/** Plain JSON without the null and undefined fields the canonical form refuses. */
const plain = <T>(v: T): T => JSON.parse(JSON.stringify(v, (_k, x) => (x === null ? undefined : x))) as T;

const hashOf = (report: object): string => {
  const { hash: _own, ...rest } = report as { hash?: string };
  return sha256Prefixed(canonicalBytes(rest));
};

export function seal(body: ReportBody, generatedAt: string): SavedReport {
  const unsealed = plain({ schema: SCHEMA, banner: BANNER, generatedAt, ...body });
  return { ...unsealed, hash: hashOf(unsealed) } as SavedReport;
}

/** Everything wrong with a saved report: altered content, or a kept answer that no longer matches its hash. */
export function verifyAssetReport(report: SavedReport): string[] {
  if (report.schema !== SCHEMA) return [`not an asset report: schema ${String(report.schema)}`];
  const problems: string[] = [];
  try {
    if (hashOf(report) !== report.hash) problems.push("the report was altered after it was sealed");
  } catch (e) {
    problems.push(`the report cannot be hashed: ${e instanceof Error ? e.message : String(e)}`);
  }
  if (report.banner !== BANNER) problems.push("the banner is not the kit's");
  for (const s of report.sources) {
    if (s.body !== undefined && sha256Prefixed(text(s.body)) !== s.sha256) problems.push(`a kept answer does not match its hash: ${s.request}`);
  }
  return problems;
}

const esc = (s: unknown): string => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);

const CSS = `
body{margin:0;background:#fff;color:#2F3437;font:15px/1.6 'Geist Sans','Helvetica Neue',sans-serif}
main{max-width:52rem;margin:0 auto;padding:3rem 1.25rem}
h1,h2{color:#111;letter-spacing:-0.02em;line-height:1.15;margin:0}h2{font-size:1.15rem;margin-top:2.5rem}
p{margin:.4rem 0;overflow-wrap:anywhere}.muted{color:#787774}
.mono{font-family:'Geist Mono',ui-monospace,monospace;font-size:.82em;overflow-wrap:anywhere}
.banner{margin:1.5rem 0;padding:.8rem 1rem;border:1px solid #F0E3B8;border-radius:8px;background:#FBF3DB;color:#7a5200}
.row{display:grid;grid-template-columns:10rem minmax(0,1fr);gap:1rem;padding:.7rem 0;border-bottom:1px solid #EAEAEA;break-inside:avoid}
.row p{margin:0}.row b{color:#111}
@media (max-width:34rem){.row{grid-template-columns:minmax(0,1fr);gap:.2rem}}
@media print{body{font-size:11px}main{padding:0;max-width:none}h2{break-after:avoid}}
`;

const row = (word: string, title: string, detail: string): string => `<div class="row"><p><b>${esc(word)}</b></p><div><p>${esc(title)}</p><p class="muted">${esc(detail)}</p></div></div>`;
const YES_NO = { yes: "Yes", no: "No", unknown: "Unknown" } as const;
const RECEIVE = { yes: "Can receive", no: "Cannot receive", unknown: "Not checked" } as const;
const RESULT = { pass: "Pass", fail: "Fail", "not-checked": "Not checked" } as const;

export const keysWord = (l: Level): string => (l.reach === "no" ? "No key can" : l.reach === "unknown" ? "Unknown" : l.oneKeyAlone ? "One key is enough" : "Needs several keys");

export const keysDetail = (l: Level, keys: number): string => {
  const has = `The issuer account has ${keys} ${keys === 1 ? "key" : "keys"}.`;
  if (l.reach === "no") return `${has} Even together they are not strong enough.`;
  if (l.reach === "unknown") return `${has} They are not strong enough, but a transaction approved in advance is waiting.`;
  return l.oneKeyAlone ? `${has} At least one of them can do this on its own.` : `${has} No single one can do this; several must sign together.`;
};

/** One self-contained page: no scripts, no network requests, prints cleanly. */
export function renderAssetHtml(r: SavedReport): string {
  const a = r.asset;
  const h = r.holders;
  const sections = [
    `<h2>Who the issuer says they are</h2>${row(RESULT[a.identity.result], a.homeDomain || "No website named", a.identity.detail)}`,
    `<h2>What the issuer can do</h2>${a.powers.map((p) => row(p.label ?? YES_NO[p.answer], p.question, p.detail)).join("")}`,
    `<h2>Signing</h2>${a.levels.map((l) => row(keysWord(l), l.allows, `${keysDetail(l, a.keys)} (Required signing weight ${l.needed}.)`)).join("")}`,
    a.contract.status === "other" ? `<p>The contract form of this asset is administered by <span class="mono">${esc(a.contract.admin)}</span>, not by the issuer account.</p>` : "",
    `<h2>Behaviour</h2>${r.behaviour.probes.map((p) => row(RESULT[p.status], p.title, p.detail)).join("") || `<p>${esc(r.behaviour.reason ?? "Not checked.")}</p>`}<p class="muted">${esc(r.behaviour.notRead)} further properties are not checked: they need a transaction or a supply figure.</p>`,
    h
      ? `<h2>Who holds it now</h2>${row(h.supply.total, "Supply, all places", `Accounts ${h.supply.inAccounts}; contracts ${h.supply.inContracts}; liquidity pools ${h.supply.inPools}; claimable balances ${h.supply.inClaimable}.`)}${row(RESULT[h.listed.result], h.listed.largest ? `Largest holder account ${h.listed.largest}, largest ten ${h.listed.largestTen}, of supply` : "Holder list", h.listed.detail)}`
      : `<h2>Who holds it now</h2><p>Not checked.</p>`,
    r.wallets && r.wallets.length ? `<h2>Wallets asked about</h2>${r.wallets.map((w) => row(RECEIVE[w.answer], w.address, w.detail)).join("")}` : `<h2>Wallets asked about</h2><p>None.</p>`,
  ];
  return `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>${esc(a.asset.code)} asset report</title><style>${CSS}</style></head><body><main>
<h1>${esc(a.asset.code)} on ${esc(a.network)}</h1>
<p class="mono">${esc(a.asset.issuer)}</p>
<p class="muted">Read at ledger ${esc(a.ledger)}, ${esc(r.generatedAt)}.</p>
<div class="banner">${esc(r.banner)}</div>
${sections.join("\n")}
<h2>Seal</h2><p class="mono">${esc(r.hash)}</p>
<p class="muted">The JSON file saved with this page carries this hash and can be checked with <span class="mono">irk verify</span>. The hash shows the file was not altered, not who made it.</p>
</main></body></html>
`;
}
