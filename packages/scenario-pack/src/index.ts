// SPDX-License-Identifier: Apache-2.0
// The kit's one ScenarioPack format. Browser-safe (no file system); schema checks are in ./lint.ts.
// The normative shape is ../schema/scenario-pack.schema.json.

export const PACK_FORMAT = "2";

/** Status of a requirements-profile row, weakest last. */
export type TrustStatus = "published" | "inferred" | "unknown";
export type TrustTag = "@published" | "@inferred" | "@unknown";
export type AdapterTag = "@stellar-sac" | "@stellar-sep57";
export type RunTag = "@testnet" | "@slow";
export type ScenarioTag = TrustTag | AdapterTag | RunTag;

export const TRUST_TAGS: readonly TrustTag[] = ["@published", "@inferred", "@unknown"];
export const ADAPTER_TAGS: readonly AdapterTag[] = ["@stellar-sac", "@stellar-sep57"];
export const TRUST_TAG_FOR: Record<TrustStatus, TrustTag> = {
  published: "@published",
  inferred: "@inferred",
  unknown: "@unknown",
};

export type ScenarioArea =
  | "infrastructure"
  | "wallet"
  | "transfer"
  | "conversion"
  | "control"
  | "override"
  | "corporate-action"
  | "stellar"
  | "vendor";

export interface Scenario {
  /** `<idPrefix of its pack>-NNN`. */
  id: string;
  title: string;
  area: ScenarioArea;
  tags: ScenarioTag[];
  /** Profile rows whose VALUE the scenario asserts. Weakest status decides the trust tag. */
  requiresRows: string[];
  onUnknown: "skip" | "run-and-label";
  given: string[];
  when: string;
  /** Expected results. */
  then: string[];
  status: "catalogue" | "implemented";
  /** Implementing ticket. */
  ticket: string;
  testFile?: string;
}

export interface ScenarioPack {
  packFormat: typeof PACK_FORMAT;
  packId: string;
  /** The namespace of this pack's scenario ids. Registered in ID_PREFIXES so two packs never share one. */
  idPrefix: string;
  version: string;
  title: string;
  profile: string;
  disclaimer: string;
  scenarios: Scenario[];
}

/** Every pack in the kit and the id namespace it owns. A new pack adds a line here. */
export const ID_PREFIXES = {
  "dtc-kit-readiness": "SC",
  "preflight-harness-dtc-wallet-readiness": "WR",
  "token-invariants": "TI",
} as const satisfies Record<string, string>;

export function scenarioId(idPrefix: string, n: number): string {
  return `${idPrefix}-${String(n).padStart(3, "0")}`;
}

/** An id that names its pack too, for reports that mix packs. */
export function qualifiedId(packId: string, id: string): string {
  return `${packId}/${id}`;
}
