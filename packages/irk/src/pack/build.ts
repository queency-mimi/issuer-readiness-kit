// SPDX-License-Identifier: Apache-2.0
import { canonicalBytes, sha256Prefixed } from "@sik/canonical";
import { loadBundledProfile, resolveProfile } from "@sik/dtc-kit-profile-spec";
import { readFileSync } from "node:fs";
import { MAINNET_TARGETS } from "../mainnet/targets.ts";
import { demoResult } from "./demo.ts";
import { Evidence, REPO_ROOT, sha256File } from "./evidence.ts";
import { mainnetResult } from "./mainnet.ts";
import { BANNER, type EvidencePack, type PackBody } from "./types.ts";

export const TOKEN_IDS: string[] = ["demo", ...MAINNET_TARGETS.map((t) => t.id)];

export const packHash = (body: PackBody | EvidencePack): string => {
  const { packHash: _own, ...rest } = body as EvidencePack;
  return sha256Prefixed(canonicalBytes(rest));
};

export async function buildPack(tokenId: string, options: { generatedAt: string; root?: string }): Promise<EvidencePack> {
  const profile = resolveProfile(loadBundledProfile("dtc-stellar"));
  const ev = new Evidence(options.root ?? REPO_ROOT);
  const target = MAINNET_TARGETS.find((t) => t.id === tokenId);
  if (tokenId !== "demo" && !target) throw new Error(`unknown token ${tokenId}; known: ${TOKEN_IDS.join(", ")}`);
  const result = target ? await mainnetResult(ev, target) : await demoResult(ev, profile);
  const lines = result.sections.flatMap((s) => s.lines);
  const count = (r: string) => lines.filter((l) => l.result === r).length;
  const body: PackBody = {
    schema: "sik.evidence-pack/1",
    banner: BANNER,
    token: result.token,
    mode: "recorded",
    generatedAt: options.generatedAt,
    profile: { id: profile.profileId, version: profile.version },
    sections: result.sections,
    discrepancies: result.sections.flatMap((s) => s.lines.filter((l) => l.result === "fail").map((l) => ({ section: s.id, line: l.id, title: l.title, detail: l.detail }))),
    tables: result.tables,
    summary: { pass: count("pass"), fail: count("fail"), notChecked: count("not-checked") },
    evidence: ev.list(),
  };
  return { ...body, packHash: packHash(body) };
}

/** Everything wrong with a pack: an altered pack, or evidence files that no longer match it. */
export function verifyPack(pack: EvidencePack, root: string = REPO_ROOT): string[] {
  const problems: string[] = [];
  if (pack.schema !== "sik.evidence-pack/1") return [`not an evidence pack: schema ${String(pack.schema)}`];
  if (packHash(pack) !== pack.packHash) problems.push("the pack was altered after it was sealed");
  if (pack.banner !== BANNER) problems.push("the banner is not the kit's");
  for (const e of pack.evidence) {
    try {
      if (sha256File(readFileSync(`${root.replace(/\/?$/, "/")}${e.path}`)) !== e.sha256) problems.push(`evidence changed: ${e.path}`);
    } catch {
      problems.push(`evidence missing: ${e.path}`);
    }
  }
  return problems;
}
