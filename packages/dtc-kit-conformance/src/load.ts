// SPDX-License-Identifier: Apache-2.0
import { readFileSync } from "node:fs";
import { loadBundledProfile, resolveProfile } from "@sik/dtc-kit-profile-spec";
import { catalogueProblems, schemaProblems } from "./lint.ts";
import type { ScenarioPack } from "./pack.ts";

/** Read a pack in the shared format and refuse it unless it passes the schema, id and trust-tag checks. */
export function loadPack(path: string): ScenarioPack {
  const doc = JSON.parse(readFileSync(path, "utf8")) as Record<string, unknown>;
  delete doc["$schema"];
  const shape = schemaProblems(doc);
  if (shape.length > 0) throw new Error(`${path}: ${shape.join("; ")}`);
  const pack = doc as unknown as ScenarioPack;
  const content = catalogueProblems(pack, resolveProfile(loadBundledProfile(pack.profile)), { runnerRules: false });
  if (content.length > 0) throw new Error(`${path}: ${content.join("; ")}`);
  return pack;
}
