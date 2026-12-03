// SPDX-License-Identifier: Apache-2.0
import { readFileSync } from "node:fs";
import { Ajv2020 } from "ajv/dist/2020.js";
import addFormats from "ajv-formats";
import { ID_PREFIXES } from "./index.ts";
import type { ScenarioPack } from "./index.ts";

export const PACK_SCHEMA_PATH = new URL("../schema/scenario-pack.schema.json", import.meta.url);

/**
 * Everything checkable from the pack alone: the JSON Schema (any language can do that part), then the
 * id rules the schema cannot express. Returns problems; empty means clean.
 */
export function schemaProblems(pack: unknown): string[] {
  const ajv = new Ajv2020({ allErrors: true, strict: true });
  addFormats.default(ajv);
  const validate = ajv.compile(JSON.parse(readFileSync(PACK_SCHEMA_PATH, "utf8")));
  if (!validate(pack)) return (validate.errors ?? []).map((e) => `${e.instancePath || "/"} ${e.message ?? "invalid"}`);
  return idProblems(pack as ScenarioPack);
}

function idProblems(pack: ScenarioPack): string[] {
  const problems: string[] = [];
  const registered = (ID_PREFIXES as Record<string, string>)[pack.packId];
  if (registered !== undefined && registered !== pack.idPrefix) {
    problems.push(`${pack.packId}: idPrefix must be ${registered}, found ${pack.idPrefix}`);
  }
  const owner = Object.entries(ID_PREFIXES).find(([id, prefix]) => prefix === pack.idPrefix && id !== pack.packId);
  if (owner) problems.push(`${pack.packId}: idPrefix ${pack.idPrefix} belongs to ${owner[0]}`);
  const seen = new Set<string>();
  for (const s of pack.scenarios) {
    if (!s.id.startsWith(`${pack.idPrefix}-`)) problems.push(`${s.id}: id must start with ${pack.idPrefix}-`);
    if (seen.has(s.id)) problems.push(`${s.id}: duplicate id`);
    seen.add(s.id);
  }
  return problems;
}

/** Packs used together must not share a pack id, an id prefix or a scenario id. */
export function clashProblems(packs: readonly ScenarioPack[]): string[] {
  const problems: string[] = [];
  const claimed = new Map<string, string>();
  const claim = (key: string, packId: string): void => {
    const other = claimed.get(key);
    if (other !== undefined) problems.push(`${key} is used by both ${other} and ${packId}`);
    else claimed.set(key, packId);
  };
  for (const p of packs) {
    claim(`packId ${p.packId}`, p.packId);
    claim(`idPrefix ${p.idPrefix}`, p.packId);
    for (const id of new Set(p.scenarios.map((s) => s.id))) claim(`scenario ${id}`, p.packId);
  }
  return problems;
}
