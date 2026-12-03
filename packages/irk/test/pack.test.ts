// SPDX-License-Identifier: Apache-2.0
// M18: the committed packs are what the command builds today, a changed pack or evidence file is detected,
// and the pack never reads more into the recordings than they show.
import assert from "node:assert/strict";
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { describe, it } from "node:test";
import { BANNER, TOKEN_IDS, buildPack, packHash, renderHtml, verifyPack, type EvidencePack, type Line } from "../src/index.ts";
import { REPO_ROOT } from "../src/pack/evidence.ts";

const committed = (id: string) => JSON.parse(readFileSync(`${REPO_ROOT}fixtures/packs/${id}/pack.json`, "utf8")) as EvidencePack;
const line = (p: EvidencePack, id: string): Line => p.sections.flatMap((s) => s.lines).find((l) => l.id === id)!;

describe("evidence pack", () => {
  for (const id of TOKEN_IDS) {
    it(`${id}: the committed pack and page are current, sealed and match their evidence`, async () => {
      const old = committed(id);
      const now = await buildPack(id, { generatedAt: old.generatedAt });
      assert.deepEqual(now, old, `stale: pnpm irk readiness --token ${id} --out fixtures/packs/${id} --generated-at ${old.generatedAt}`);
      assert.equal(renderHtml(now), readFileSync(`${REPO_ROOT}fixtures/packs/${id}/pack.html`, "utf8"));
      assert.deepEqual(verifyPack(old), []);
      assert.equal(old.banner, BANNER);
      assert.deepEqual(old.sections.map((s) => s.id), ["receive", "invariants", "controls", "record-date", "dtc"]);
      assert.deepEqual(old.discrepancies.map((d) => d.line).sort(), old.sections.flatMap((s) => s.lines).filter((l) => l.result === "fail").map((l) => l.id).sort());
    });
  }

  it("states what the demo token recordings show, failures included", () => {
    const p = committed("demo");
    assert.equal(line(p, "RCV-01").result, "pass");
    assert.equal(line(p, "RCV-02").result, "fail");
    assert.equal(line(p, "CTL-01").result, "pass");
    assert.equal(line(p, "CTL-03").result, "fail");
    assert.match(line(p, "CTL-03").detail, /^4 of 44 operations/);
    assert.equal(line(p, "CTL-04").result, "fail");
    assert.equal(line(p, "RD-02").result, "pass");
    assert.equal(line(p, "RD-04").result, "not-checked");
    const holders = p.tables[0]!.rows.map((r) => BigInt(r[2]!));
    assert.equal(holders.reduce((a, b) => a + b, 0n), 1750n);
  });

  it("never passes a DTC row without evidence, and carries each row's trust status", () => {
    const rows = committed("demo").sections[4]!.lines;
    assert.ok(rows.length >= 40);
    for (const r of rows) {
      assert.equal(r.basis.kind, "dtc-profile");
      if (r.result !== "not-checked") assert.ok(r.evidence.length > 0, r.id);
    }
  });

  it("does not rate third-party assets against DTC rows or claim their holder lists", () => {
    for (const id of TOKEN_IDS.filter((t) => t !== "demo")) {
      const p = committed(id);
      assert.deepEqual(p.sections[4]!.lines.map((l) => l.result), ["not-checked"]);
      assert.equal(line(p, "RD-01").result, "not-checked");
    }
  });

  it("detects an altered pack, a resealed banner and changed or missing evidence", () => {
    const p = committed("usdy");
    const edited = structuredClone(p);
    edited.summary.pass += 1;
    assert.deepEqual(verifyPack(edited), ["the pack was altered after it was sealed"]);
    const reworded = { ...structuredClone(p), banner: "DTC certified." };
    reworded.packHash = packHash(reworded);
    assert.deepEqual(verifyPack(reworded), ["the banner is not the kit's"]);

    const root = mkdtempSync(join(tmpdir(), "irk-"));
    try {
      for (const e of p.evidence) cpSync(REPO_ROOT + e.path, join(root, e.path));
      assert.deepEqual(verifyPack(p, root), []);
      writeFileSync(join(root, p.evidence[0]!.path), "{}");
      rmSync(join(root, p.evidence[1]!.path));
      assert.deepEqual(verifyPack(p, root), [`evidence changed: ${p.evidence[0]!.path}`, `evidence missing: ${p.evidence[1]!.path}`]);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });

  it("escapes recorded text in the page and loads nothing from outside", () => {
    const p = structuredClone(committed("usdy"));
    p.sections[0]!.lines[0]!.detail = `<img src=x onerror=alert(1)>`;
    const html = renderHtml(p);
    assert.ok(!html.includes("<img"));
    assert.ok(html.includes("&lt;img"));
    assert.doesNotMatch(html, /<script|<link|src="http|url\(/);
  });
});
