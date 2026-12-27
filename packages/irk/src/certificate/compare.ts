// SPDX-License-Identifier: Apache-2.0
// What a certificate says and whether a report is the one that was signed. No network and no files, so the
// console uses it in the browser.
import type { EvidencePack } from "../pack/types.ts";

/** Contract error codes, the same in both contracts. */
export const REFUSALS: Record<number, string> = {
  1: "no certificate from this reviewer",
  2: "the reviewer revoked the certificate",
  3: "the certificate expired",
  4: "the report has more failures than this market accepts",
};

export interface Deployed {
  contractId: string;
  wasmSha256: string;
}

export interface CertificateRecord {
  schema: "sik.readiness-certificate-run/1";
  disclaimer: string;
  network: "testnet";
  capturedAt: string;
  certificates: Deployed;
  /** Refuses any token whose report has a failure. */
  strictMarket: Deployed & { maxFailed: number };
  /** Accepts the demo token's known failures, once a reviewer has signed for them. */
  testMarket: Deployed & { maxFailed: number };
  reviewer: { address: string; note: string };
  token: string;
  report: { path: string; hash: string; failed: number; notChecked: number };
  steps: { title: string; result: string; hash: string }[];
}

export interface Certificate {
  report: string;
  failed: number;
  notChecked: number;
  expiresAt: Date;
  revoked: boolean;
}

/** Decodes what the contract's `get` returns. */
export function certificateFrom(value: unknown): Certificate {
  const c = value as { report: Uint8Array; failed: number; not_checked: number; expires_at: bigint; revoked: boolean };
  return {
    report: `sha256:${Array.from(c.report, (b) => b.toString(16).padStart(2, "0")).join("")}`,
    failed: c.failed,
    notChecked: c.not_checked,
    expiresAt: new Date(Number(c.expires_at) * 1000),
    revoked: c.revoked,
  };
}

/** Every way a pack differs from what the reviewer signed. `hash` is recomputed from the pack, never read from it. */
export function differences(pack: Pick<EvidencePack, "summary">, hash: string, certificate: Pick<Certificate, "report" | "failed" | "notChecked">): string[] {
  const problems: string[] = [];
  if (hash !== certificate.report) problems.push("this is not the report the reviewer signed");
  if (pack.summary.fail !== certificate.failed) problems.push(`the report has ${pack.summary.fail} failures, the certificate says ${certificate.failed}`);
  if (pack.summary.notChecked !== certificate.notChecked)
    problems.push(`the report has ${pack.summary.notChecked} lines not checked, the certificate says ${certificate.notChecked}`);
  return problems;
}

/** The same report with its first failure hidden: what someone with something to hide would show. */
export function hideFailure(pack: EvidencePack): { pack: EvidencePack; line: string } {
  const copy = structuredClone(pack);
  const line = copy.sections.flatMap((s) => s.lines).find((l) => l.result === "fail");
  if (!line) throw new Error("the report has no failure to hide");
  line.result = "pass";
  copy.summary = { ...copy.summary, pass: copy.summary.pass + 1, fail: copy.summary.fail - 1 };
  return { pack: copy, line: line.id };
}
