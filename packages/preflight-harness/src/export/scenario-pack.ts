// SPDX-License-Identifier: Apache-2.0
// Scenario-pack exporter. The format is the kit's shared @sik/scenario-pack (schema, types, id
// namespaces). We do NOT define or run dtc-kit's runner.
import { ID_PREFIXES, PACK_FORMAT, scenarioId } from "@sik/scenario-pack";
import type { Scenario, ScenarioPack, ScenarioTag } from "@sik/scenario-pack";
import { DTC_STELLAR_DISCLAIMER, scenarioStatusTag } from "../dtc/scenarios.ts";
import type { DtcScenarioDef } from "../dtc/scenarios.ts";

export type { Scenario as PackScenario, ScenarioPack, ScenarioTag };

export { DTC_STELLAR_DISCLAIMER };

const PACK_ID = "preflight-harness-dtc-wallet-readiness";

/**
 * Build the pack from the scenario definitions. Pure and deterministic. Rules (all tested):
 *  - exactly one trust tag, equal to the weakest status among `requiresRows` (dtc-kit's catalogueProblems rule);
 *  - `onUnknown` is "run-and-label" when any referenced row is `unknown`, else "skip";
 *  - `status` is "catalogue" until the scenario is executed by dtc-kit's runner through an adapter we provide;
 *  - the profile disclaimer text is carried verbatim.
 */
export function buildScenarioPack(defs: DtcScenarioDef[], options: { version: string }): ScenarioPack {
  const scenarios: Scenario[] = defs.map((d) => {
    const tags: ScenarioTag[] = [scenarioStatusTag(d), ...d.extraTags];
    const anyUnknown = d.requirementRefs.some((r) => r.status === "unknown");
    const then = [`readiness is ${d.expect.readiness}`];
    if (d.expect.receiveReasons.length > 0) then.push(`receive reasons include ${d.expect.receiveReasons.join(", ")}`);
    if (d.expect.dtcReasons.length > 0) then.push(`DTC readiness reasons include ${d.expect.dtcReasons.join(", ")}`);
    return {
      id: scenarioId(ID_PREFIXES[PACK_ID], d.sc),
      title: d.title,
      area: d.area,
      tags,
      requiresRows: d.requirementRefs.map((r) => r.rowId),
      onUnknown: anyUnknown ? "run-and-label" : "skip",
      given: [d.given, d.baseCase === null ? "fixture: to be captured (no catalogue case yet)" : `fixture: preflight-harness case ${d.baseCase}${d.inputOverride?.amount ? ` with amount ${d.inputOverride.amount}` : ""}`],
      when: "the wallet is checked for ability to receive the asset with preflight-harness (library verdicts plus the DTC readiness evaluator)",
      then,
      status: "catalogue",
      ticket: "PFH-026",
    };
  });
  return {
    packFormat: PACK_FORMAT,
    packId: PACK_ID,
    idPrefix: ID_PREFIXES[PACK_ID],
    version: options.version,
    title: "DTC registered-wallet readiness scenarios (preflight-harness)",
    profile: "dtc-stellar",
    disclaimer: DTC_STELLAR_DISCLAIMER,
    scenarios,
  };
}
