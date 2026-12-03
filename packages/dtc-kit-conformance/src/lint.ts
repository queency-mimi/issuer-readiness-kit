// SPDX-License-Identifier: Apache-2.0
import { weakestStatus } from "@sik/dtc-kit-profile-spec";
import type { ResolvedProfile } from "@sik/dtc-kit-profile-spec";
import type { ScenarioPack } from "./pack.ts";
import { ADAPTER_TAGS, TRUST_TAGS, TRUST_TAG_FOR } from "./pack.ts";

export { PACK_SCHEMA_PATH, schemaProblems } from "@sik/scenario-pack/lint";

/**
 * Catalogue lint: checks the schema cannot express. Every row must exist in the resolved profile, the
 * trust tag must equal the weakest required row (so a scenario can never claim more than its inputs).
 * Id rules are checked by schemaProblems. Returns problems; empty means clean.
 */
export function catalogueProblems(pack: ScenarioPack, profile: ResolvedProfile, options: { runnerRules?: boolean } = {}): string[] {
  // `runnerRules` are conventions of this runner's own catalogue; the rest (rows, trust tags) binds every pack.
  const runnerRules = options.runnerRules ?? true;
  const problems: string[] = [];
  for (const s of pack.scenarios) {
    for (const row of s.requiresRows) {
      if (!profile.rows.has(row)) problems.push(`${s.id}: unknown profile row ${row}`);
    }
    const trustTags = s.tags.filter((t) => (TRUST_TAGS as readonly string[]).includes(t));
    if (s.requiresRows.length === 0) {
      if (trustTags.length > 0) problems.push(`${s.id}: trust tag without required rows`);
    } else {
      const expected = TRUST_TAG_FOR[weakestStatus(profile, s.requiresRows)];
      if (trustTags.length !== 1 || trustTags[0] !== expected) {
        problems.push(`${s.id}: trust tag must be exactly ${expected}, found [${trustTags.join(", ")}]`);
      }
    }
    if (s.onUnknown === "run-and-label" && !s.tags.includes("@unknown") && !s.requiresRows.some((r) => profile.rows.get(r)?.status === "unknown")) {
      problems.push(`${s.id}: run-and-label is only meaningful with an unknown required row`);
    }
    if (runnerRules && s.tags.includes("@testnet") && !s.tags.some((t) => (ADAPTER_TAGS as readonly string[]).includes(t)) && s.area !== "vendor") {
      problems.push(`${s.id}: @testnet needs an adapter tag`);
    }
  }
  return problems;
}
