// SPDX-License-Identifier: Apache-2.0
// The evidence pack (sik.evidence-pack/1). Plain JSON in the kit's canonical subset: no null, no floats.

export type Result = "pass" | "fail" | "not-checked";

/** What the requirement behind a line is, and how far it can be trusted. */
export type Basis =
  | { kind: "dtc-profile"; status: "published" | "inferred" | "unknown"; rows: string[] }
  | { kind: "token-standard"; name: string }
  | { kind: "kit-check" };

export interface Line {
  id: string;
  title: string;
  result: Result;
  detail: string;
  basis: Basis;
  /** Paths of the evidence files the result was read from. */
  evidence: string[];
}

export type SectionId = "receive" | "invariants" | "controls" | "record-date" | "dtc";

export interface Section {
  id: SectionId;
  question: string;
  lines: Line[];
}

export interface PackToken {
  id: string;
  label: string;
  network: "testnet" | "mainnet";
  asset: string;
  contractId: string;
}

export interface Table {
  title: string;
  columns: string[];
  rows: string[][];
}

export interface PackBody {
  schema: "sik.evidence-pack/1";
  banner: string;
  token: PackToken;
  /** "recorded": results are computed from committed recordings of ledger state, not from a fresh read. */
  mode: "recorded";
  generatedAt: string;
  profile: { id: string; version: string };
  sections: Section[];
  discrepancies: { section: SectionId; line: string; title: string; detail: string }[];
  /** Supporting records: holders at the record date, administrative operations and their approvals. */
  tables: Table[];
  summary: { pass: number; fail: number; notChecked: number };
  evidence: { path: string; sha256: string }[];
}

export interface EvidencePack extends PackBody {
  packHash: string;
}

export const BANNER =
  "DTC-shaped, not DTC-certified. This pack is not issued, reviewed or endorsed by DTCC, is not an audit and is not legal advice. A requirement marked inferred or unknown has not been published by DTCC.";

export const QUESTIONS: Record<SectionId, string> = {
  receive: "Can the wallets that will hold the token receive it?",
  invariants: "Does the token behave as its token standard requires?",
  controls: "Did every freeze, forced transfer and other administrative action go through approval, with an audit trail?",
  "record-date": "Who held the token at the record date, reconciled to supply?",
  dtc: "How does the setup stand against DTC-shaped requirements, row by row?",
};
