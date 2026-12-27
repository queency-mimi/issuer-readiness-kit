// SPDX-License-Identifier: Apache-2.0
// The demo token's report, the certificate signed for it, and the same report with one failure hidden.
import { canonicalBytes, sha256Prefixed } from "@sik/canonical";
import record from "../../../fixtures/testnet/readiness-certificate.json";
import { differences, hideFailure } from "../../../packages/irk/src/certificate/compare.ts";
import { PACKS, type EvidencePack } from "../data.ts";

export const RECORD = record;
export const REPORT = PACKS.demo!;
/** As recorded when the reviewer signed. The certificate page reads it from testnet instead. */
export const SIGNED = { hash: record.report.hash, failed: record.report.failed, notChecked: record.report.notChecked };

/** Always computed from the report's contents, never read from the fingerprint it states. */
export const hashOf = (pack: EvidencePack): string => {
  const { packHash: _own, ...body } = pack;
  return sha256Prefixed(canonicalBytes(body));
};

export interface Shown {
  pack: EvidencePack;
  hash: string;
  /** The failure that was turned into a pass, if any. */
  hidden: string | null;
  problems: string[];
}

const show = (pack: EvidencePack, hidden: string | null): Shown => {
  const hash = hashOf(pack);
  return { pack, hash, hidden, problems: differences(pack, hash, { report: SIGNED.hash, failed: SIGNED.failed, notChecked: SIGNED.notChecked }) };
};

export const honest = (): Shown => show(REPORT, null);
export const edited = (): Shown => {
  const { pack, line } = hideFailure(REPORT);
  return show(pack, line);
};
