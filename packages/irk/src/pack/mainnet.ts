// SPDX-License-Identifier: Apache-2.0
// The five checks for a public mainnet token, from the read-only recordings in fixtures/mainnet/. Most of
// what an issuer controls cannot be seen from outside, and those lines say not checked.
import { replayLibraries } from "../mainnet/receive.ts";
import type { MainnetTarget } from "../mainnet/targets.ts";
import type { Evidence } from "./evidence.ts";
import type { TokenResult } from "./demo.ts";
import type { Line, Section } from "./types.ts";
import { QUESTIONS } from "./types.ts";

export async function mainnetResult(ev: Evidence, target: MainnetTarget): Promise<TokenResult> {
  const dir = `fixtures/mainnet/${target.id}/`;
  const receiveFile = `${dir}receive.json`;
  const r = ev.json(receiveFile);
  const receive: Line[] = [];
  for (const [i, c] of r.cases.entries()) {
    const libraries = await replayLibraries(target, c.destination, r.sender, r.state);
    const deciding = libraries.filter((l) => l.verdict !== "unknown");
    const disagreeing = deciding.filter((l) => (l.verdict === "can_receive") !== c.ledgerSays.ok);
    const ledger = c.ledgerSays.ok ? "a simulated transfer succeeds" : `a simulated transfer is refused (#${c.ledgerSays.contractErrorCode})`;
    receive.push({
      id: `RCV-0${i + 1}`,
      title: `Receive libraries agree with the ledger: ${c.destination.kind} destination`,
      result: deciding.length === 0 ? "not-checked" : disagreeing.length ? "fail" : "pass",
      detail: `At ledger ${r.state.ledger} ${ledger}. ${libraries.map((l) => `${l.adapterId}: ${l.error ? "not run" : l.verdict === "unknown" ? "no answer" : l.verdict}`).join("; ")}.`,
      basis: { kind: "kit-check" },
      evidence: [receiveFile],
    });
  }

  const probesFile = `${dir}probes.json`;
  const invariants: Line[] = ev.json(probesFile).probes.map((p: { id: string; title: string; status: Line["result"]; detail: string }): Line => ({
    id: p.id,
    title: p.title,
    result: p.status,
    detail: p.detail,
    basis: { kind: "token-standard", name: "SEP-41" },
    evidence: [probesFile],
  }));

  const dateFile = `${dir}record-date.json`;
  const rd = ev.json(dateFile);
  const recordDate: Line[] = [{
    id: "RD-01",
    title: "A complete holder list, reconciled to supply",
    result: rd.status === "exact" ? "pass" : "not-checked",
    detail: rd.status === "exact" ? `Exact at ledger ${rd.ledgerSequence}.` : `The run at ledger ${rd.ledgerSequence} is ${rd.status}: ${rd.reasons.join("; ")}.`,
    basis: { kind: "kit-check" },
    evidence: [dateFile],
  }];

  const unseen = (id: string, title: string, detail: string): Line => ({ id, title, result: "not-checked", detail, basis: { kind: "kit-check" }, evidence: [] });
  const section = (id: Section["id"], lines: Line[]): Section => ({ id, question: QUESTIONS[id], lines });
  return {
    token: { id: target.id, label: `${target.code} (third-party asset, read-only observation; no affiliation)`, network: "mainnet", asset: `${target.code}:${target.issuer}`, contractId: r.token.contractId },
    sections: [
      section("receive", receive),
      section("invariants", invariants),
      section("controls", [unseen("CTL-01", "Administrative actions went through approval", "The kit has no approval records for this asset; they are held by its issuer, if anywhere.")]),
      section("record-date", recordDate),
      section("dtc", [unseen("DTC-01", "DTC-shaped requirement rows", "Not applied: the kit does not rate third-party assets against DTC-shaped requirements.")]),
    ],
    tables: [{ title: "Identity of the issuer account", columns: ["Home domain", "Domain file lists the issuer", "Note", "Checked"], rows: [[target.identity.homeDomain, target.identity.tomlListsIssuer ? "yes" : "no", target.identity.note, target.identity.checkedAt]] }],
  };
}
