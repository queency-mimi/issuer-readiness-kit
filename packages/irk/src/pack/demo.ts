// SPDX-License-Identifier: Apache-2.0
// The five checks for the kit's testnet demo token, computed from the recordings in fixtures/testnet/.
import { capturePositions } from "@sik/dtc-kit-core";
import type { ResolvedProfile } from "@sik/dtc-kit-profile-spec";
import { SnapshotRejected, holdersSnapshotPositionSource } from "@sik/dtc-kit-reconciliation";
import { verifyEntries } from "@sik/maker-checker";
import type { Evidence } from "./evidence.ts";
import type { TokenOperations } from "./operations.ts";
import type { Basis, Line, PackToken, Section, Table } from "./types.ts";
import { QUESTIONS } from "./types.ts";

const DEMO = "fixtures/testnet/demo-token.json";
const INVARIANTS = "fixtures/testnet/token-invariants-run.json";
const INVARIANT_PACK = "fixtures/token-invariants/packs/token-invariants.pack.json";
const CONTROLS = "fixtures/testnet/controls/";
const SNAPSHOT = "fixtures/testnet/record-date/holders-2026-12-02.json";
const RECORD_DATE = "2026-12-02";
const CASES = "fixtures/preflight-harness/cases/";

const KIT: Basis = { kind: "kit-check" };
const short = (a: string) => `${a.slice(0, 4)}...${a.slice(-4)}`;

export interface TokenResult {
  token: PackToken;
  sections: Section[];
  tables: Table[];
}

export function dtcBasis(profile: ResolvedProfile, rowId: string): Basis {
  const row = profile.rows.get(rowId);
  if (!row) throw new Error(`no profile row ${rowId}`);
  return { kind: "dtc-profile", status: row.status, rows: [rowId] };
}

export async function demoResult(ev: Evidence, profile: ResolvedProfile): Promise<TokenResult> {
  const demo = ev.json(DEMO);
  const tokenId: string = demo.token.contractId;
  const nameOf = new Map<string, string>(Object.entries(demo.accounts).map(([role, a]) => [(a as { address: string }).address, role]));
  const who = (a: string) => (nameOf.has(a) ? `${nameOf.get(a)} (${short(a)})` : short(a));

  // 1. Receive: the ledger's own answer for each captured destination.
  const receive: Line[] = [];
  const truths = new Map<string, { ok: boolean; code?: number }>();
  for (const [i, caseId] of ["sep57.ready", "sep57.address-frozen", "sep57.identity-unverified"].entries()) {
    const c = ev.json(`${CASES}${caseId}/case.json`);
    const state = ev.json(`${CASES}${caseId}/state.json`);
    if (c.input.asset.contractId !== tokenId) throw new Error(`${caseId} is not a capture of the demo token`);
    const sim = state.simulations[0].result;
    truths.set(caseId, { ok: sim.ok, ...(sim.ok ? {} : { code: sim.contractErrorCode }) });
    receive.push({
      id: `RCV-0${i + 1}`,
      title: `Wallet ${who(c.input.destination)} can receive the token`,
      result: sim.ok ? "pass" : "fail",
      detail: sim.ok ? `A simulated transfer succeeded at ledger ${state.ledger}.` : `A simulated transfer was refused at ledger ${state.ledger} with contract error #${sim.contractErrorCode}.`,
      basis: KIT,
      evidence: [`${CASES}${caseId}/state.json`],
    });
  }
  receive.push({
    id: "RCV-04",
    title: "Wallet receive libraries report the same answers",
    result: "not-checked",
    detail: "None of the receive libraries the kit runs supports a custom contract token.",
    basis: KIT,
    evidence: [],
  });

  // 2. Invariants.
  const run = ev.json(INVARIANTS);
  if (run.contract !== tokenId) throw new Error("the invariant run is for another contract");
  const titles = new Map<string, string>(ev.json(INVARIANT_PACK).scenarios.map((s: { title: string }) => [s.title.split(":")[0]!, s.title.slice(s.title.indexOf(":") + 2)]));
  const invariants: Line[] = run.results.map((r: { id: string; status: "pass" | "fail" | "not-checked"; note: string; transactions: string[] }): Line => ({
    id: r.id,
    title: titles.get(r.id) ?? r.id,
    result: r.status,
    detail: r.note || (r.status === "pass" ? `Observed on testnet (${r.transactions.length} transaction${r.transactions.length === 1 ? "" : "s"}).` : "No detail recorded."),
    basis: { kind: "token-standard", name: r.id.startsWith("IV-S41") ? "SEP-41" : "SEP-57" },
    evidence: [INVARIANTS],
  }));

  // 3. Controls.
  const mkr = ev.json(`${CONTROLS}maker-checker-run.json`);
  const audit = ev.text(`${CONTROLS}audit.jsonl`).split("\n").filter(Boolean).map((l) => JSON.parse(l));
  const chain = verifyEntries(audit, { anchoredHead: mkr.audit.head });
  const ops = ev.json<TokenOperations>(`${CONTROLS}token-operations.json`);
  const semantics = ev.json(`${CONTROLS}sep57-semantics.json`).observations as { id: string; ok: boolean; ledger: number; events: string[] }[];
  const approvals = new Map<string, string>();
  for (const entry of audit) {
    if (entry.type !== "request.submitted") continue;
    const by = audit.filter((e) => e.type === "approval.recorded" && e.requestId === entry.requestId).map((e) => e.actor as string);
    approvals.set(entry.data.txHash, by.join(", "));
  }
  const controls: Line[] = [
    {
      id: "CTL-01",
      title: "The audit log is intact",
      result: chain.ok && audit.length === mkr.audit.entries ? "pass" : "fail",
      detail: chain.ok ? `${audit.length} entries; each one commits to the previous one, ending at ${mkr.audit.head.hash.slice(0, 16)}.` : `The chain breaks at entry ${chain.failure?.seq} (${chain.failure?.reason}).`,
      basis: KIT,
      evidence: [`${CONTROLS}audit.jsonl`, `${CONTROLS}maker-checker-run.json`],
    },
    ...mkr.actions.map((a: { title: string; txHash: string; ledger: number }, i: number): Line => {
      const by = approvals.get(a.txHash);
      const onLedger = ops.operations.some((o) => o.hash === a.txHash);
      return {
        id: `CTL-A${i + 1}`,
        title: `Approved action: ${a.title}`,
        result: by && onLedger ? "pass" : "fail",
        detail: by && onLedger ? `Approved by ${by}; executed at ledger ${a.ledger}, transaction ${a.txHash.slice(0, 16)}.` : `No matching ${by ? "ledger operation" : "approval"} for transaction ${a.txHash.slice(0, 16)}.`,
        basis: KIT,
        evidence: [`${CONTROLS}audit.jsonl`, `${CONTROLS}token-operations.json`],
      };
    }),
    {
      id: "CTL-02",
      title: "Requests that break the policy are refused",
      result: mkr.refusals.length > 0 ? "pass" : "not-checked",
      detail: mkr.refusals.map((r: { attempt: string; code: string }) => `${r.attempt}: ${r.code}`).join("; "),
      basis: KIT,
      evidence: [`${CONTROLS}maker-checker-run.json`],
    },
  ];
  const unapproved = ops.operations.filter((o) => !approvals.has(o.hash));
  const tally = Object.entries(unapproved.reduce<Record<string, number>>((m, o) => ({ ...m, [o.function]: (m[o.function] ?? 0) + 1 }), {}));
  controls.push({
    id: "CTL-03",
    title: "Every administrative operation on the token has an approval record",
    result: unapproved.length === 0 ? "pass" : "fail",
    detail: `${ops.operations.length - unapproved.length} of ${ops.operations.length} operations between ledgers ${ops.fromLedger} and ${ops.toLedger} have one. Without: ${tally.map(([f, n]) => `${f} ${n}`).join(", ") || "none"}. Operations are found through the token's events; the demo token's setup and test runs used the operator key directly.`,
    basis: KIT,
    evidence: [`${CONTROLS}token-operations.json`, `${CONTROLS}audit.jsonl`],
  });
  const toUnverified = semantics.find((s) => s.id === "to-unverified");
  controls.push({
    id: "CTL-04",
    title: "The token itself stops a forced transfer to an unverified address",
    result: !toUnverified ? "not-checked" : toUnverified.ok ? "fail" : "pass",
    detail: !toUnverified ? "Not observed." : toUnverified.ok ? `It does not: the simulated forced transfer succeeded at ledger ${toUnverified.ledger}. The rule has to be enforced by approval policy before the call.` : "The simulated forced transfer was refused.",
    basis: KIT,
    evidence: [`${CONTROLS}sep57-semantics.json`],
  });

  // 4. Record date.
  const snapshot = ev.json(SNAPSHOT);
  const recordDate: Line[] = [];
  let holders: { address: string; tokens: bigint }[] = [];
  const rdLine = (id: string, title: string, result: Line["result"], detail: string, basis: Basis = KIT): void => {
    recordDate.push({ id, title, result, detail, basis, evidence: [SNAPSHOT] });
  };
  const captureRow = dtcBasis(profile, "corporate_actions.position-capture-8pm-et");
  try {
    const source = holdersSnapshotPositionSource(snapshot, { ledger: "stellar-testnet", asset: tokenId });
    rdLine("RD-01", "The holder snapshot is unaltered and is for this token", "pass", `Both hashes recomputed: ${source.snapshot.supplyHash}.`);
    rdLine("RD-02", "Holder balances add up to the token's supply", "pass", `Status exact: ${source.snapshot.holdersSum} held across the holders listed, ledger ${source.snapshot.ledgerSeq}.`);
    const capture = await capturePositions(source, { ledger: "stellar-testnet", cusip: "SBX000AA0", recordDate: RECORD_DATE, kind: "interest" }, profile);
    holders = capture.positions;
    rdLine("RD-03", `Positions are as of the capture instant on record date ${RECORD_DATE}`, "pass", `Capture instant ${capture.capturedAt}; ledger ${source.snapshot.ledgerSeq} closed ${source.snapshot.closedAt} and the next one closed after it.`, captureRow);
  } catch (e) {
    if (!(e instanceof SnapshotRejected)) throw e;
    rdLine("RD-01", "The holder snapshot can be used for the record date", "fail", e.message);
  }
  recordDate.push({ id: "RD-04", title: "A consolidated cash credit reconciles to client sub-ledgers", result: "not-checked", detail: "No participant books or cash credit were supplied.", basis: dtcBasis(profile, "corporate_actions.cash-credit-consolidated-classic"), evidence: [] });

  // 5. DTC rows with evidence from this token; every other row stays not checked.
  const adapterRun = ev.json(`${CONTROLS}adapter-run.json`);
  const forced = adapterRun.steps.find((s: { action: string; successful: boolean }) => s.action === "force-transfer" && s.successful);
  const sep41Failures = invariants.filter((l) => l.id.startsWith("IV-S41") && l.result === "fail");
  const unverified = truths.get("sep57.identity-unverified")!;
  const found = new Map<string, Omit<Line, "id" | "title" | "basis">>([
    ["token.transfer-only-to-registered-wallets", { result: unverified.code === 304 ? "pass" : "fail", detail: `An ordinary transfer to a wallet missing from the demo identity registry ${unverified.ok ? "succeeded" : `was refused (#${unverified.code})`}. The registry stands in for DTC's registered wallets. Forced transfers are not limited this way (CTL-04).`, evidence: [`${CASES}sep57.identity-unverified/state.json`] }],
    ["token.whole-tokens-only", { result: demo.token.decimals === 0 ? "pass" : "fail", detail: `The token has ${demo.token.decimals} decimals.`, evidence: [DEMO] }],
    ["authorities.dtc-override-root-wallet", { result: forced ? "pass" : "not-checked", detail: forced ? `An operator key moved tokens without the holder's signature (transaction ${forced.hash.slice(0, 16)}).` : "No successful forced transfer recorded.", evidence: [`${CONTROLS}adapter-run.json`] }],
    ["token.interface", { result: sep41Failures.length ? "fail" : "pass", detail: sep41Failures.length ? `SEP-41 invariants that failed: ${sep41Failures.map((l) => `${l.id} (${l.title})`).join(", ")}.` : "No SEP-41 invariant failed.", evidence: [INVARIANTS] }],
    ["corporate_actions.position-capture-8pm-et", { result: recordDate.some((l) => l.id === "RD-03") ? "pass" : "not-checked", detail: "See RD-03.", evidence: [SNAPSHOT] }],
    ["events.admin-action-visibility", { result: "not-checked", detail: "Open question in the profile. Observed: this token's forced transfer emits the same transfer event as an ordinary transfer.", evidence: [`${CONTROLS}sep57-semantics.json`] }],
  ]);
  const dtc: Line[] = [...profile.rows.values()].map((row) => ({
    id: row.id,
    // The first sentence names the requirement; the profile row holds the full text and its sources.
    title: row.statement.split(/(?<=\.) (?=[A-Z])/)[0]!,
    basis: dtcBasis(profile, row.id),
    ...(found.get(row.id) ?? { result: "not-checked" as const, detail: "The kit has no evidence from this token for this row.", evidence: [] }),
  }));

  const tables: Table[] = [
    { title: `Holders at the ${RECORD_DATE} capture instant`, columns: ["Wallet", "Role in the demo", "Tokens"], rows: holders.map((h) => [h.address, nameOf.get(h.address) ?? "", String(h.tokens)]) },
    { title: "Administrative operations on the token", columns: ["Ledger", "Operation", "Transaction", "Approved by"], rows: ops.operations.map((o) => [String(o.ledger), o.function, o.hash, approvals.get(o.hash) ?? "no approval record"]) },
  ];

  const section = (id: Section["id"], lines: Line[]): Section => ({ id, question: QUESTIONS[id], lines });
  return {
    token: { id: "demo", label: `${demo.token.name} (${demo.token.symbol}), demo token`, network: "testnet", asset: demo.token.symbol, contractId: tokenId },
    sections: [section("receive", receive), section("invariants", invariants), section("controls", controls), section("record-date", recordDate), section("dtc", dtc)],
    tables,
  };
}
