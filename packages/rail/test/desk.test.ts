// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { mkdtempSync, writeFileSync } from "node:fs";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { deskServer, makeDesk, type Move, type Transfer } from "../src/index.ts";

const tick = () => new Promise((r) => setTimeout(r, 0));
const good: Move = async (_d, _a, started, step) => {
  started();
  step({ name: "burned", hash: "aa", nonce: "7" });
  step({ name: "arrived", hash: "bb" });
};

test("the clock starts at submission and stops at arrival", async () => {
  let time = 1_000;
  let go!: () => void;
  const desk = makeDesk({ amount: "5", perHour: 9, now: () => time, move: async (_d, _a, started, step) => {
    await new Promise<void>((r) => (go = r));
    started();
    time += 6_000;
    step({ name: "arrived", hash: "bb" });
    time += 900;
  } });
  const t = desk.start("to-evm") as Transfer;
  assert.equal(t.ms, null);
  time += 5_000;
  assert.equal(desk.get(1)!.ms, null);
  go();
  await tick();
  assert.deepEqual([desk.get(1)!.state, desk.get(1)!.ms], ["done", 6_000]);
});

test("one transfer at a time, a limit per hour, and nothing while paused", async () => {
  let time = 0;
  const desk = makeDesk({ amount: "5", perHour: 2, now: () => time, move: good });
  assert.equal(typeof desk.start("to-evm"), "object");
  assert.match(desk.start("to-evm") as string, /on its way/);
  await tick();
  desk.start("to-stellar");
  await tick();
  assert.match(desk.start("to-evm") as string, /limited to 2/);
  time += 3_600_000;
  assert.equal(typeof desk.start("to-evm"), "object");
  await tick();
  desk.pause("The bridge is paused.");
  assert.equal(desk.start("to-evm"), "The bridge is paused.");
  assert.equal(desk.status().closed, "The bridge is paused.");
});

test("the validators' confirmation joins its own transfer, once, without moving the clock", async () => {
  let time = 0;
  const desk = makeDesk({ amount: "5", perHour: 9, now: () => time, move: good });
  desk.start("to-evm");
  await tick();
  time = 200_000;
  desk.proven("another burn", "cc");
  desk.proven("aa", "cc");
  desk.proven("aa", "dd");
  const t = desk.get(1)!;
  assert.deepEqual(t.steps.filter((s) => s.name === "proven"), [{ name: "proven", hash: "cc", ms: 200_000 }]);
  assert.equal(t.ms, 0);
});

test("a failure keeps provider details in the log, and says when a burn is still waiting", async () => {
  const lines: string[] = [];
  const desk = makeDesk({ amount: "5", perHour: 9, log: (l) => lines.push(l), move: async (_d, _a, started, step) => {
    started();
    step({ name: "burned", hash: "aa", nonce: "7" });
    throw new Error("https://rpc.example/secret-key timed out");
  } });
  desk.start("to-evm");
  await tick();
  const t = desk.get(1)!;
  assert.equal(t.state, "failed");
  assert.match(t.error!, /number 7.*not lost/);
  assert.ok(!JSON.stringify(desk.status()).includes("secret-key"));
  assert.match(lines[0]!, /secret-key/);
});

test("the server starts transfers for its own page only, and serves nothing outside the build", async (t) => {
  const dir = mkdtempSync(join(tmpdir(), "desk-"));
  writeFileSync(join(dir, "index.html"), "page");
  writeFileSync(`${dir}-secret`, "secret");
  const server = deskServer(makeDesk({ amount: "5", perHour: 9, move: good }), dir).listen(0, "127.0.0.1");
  t.after(() => server.close());
  await new Promise((r) => server.once("listening", r));
  const base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  const post = (path: string, origin?: string) => fetch(base + path, { method: "POST", ...(origin ? { headers: { origin } } : {}) }).then((r) => r.status);
  assert.equal(await post("/api/transfers/to-evm", "https://evil.example"), 403);
  assert.equal(await post("/api/transfers/to-evm", "null"), 403);
  assert.equal(await post("/api/transfers/to-moon"), 404);
  assert.equal(((await (await fetch(`${base}/api/status`)).json()) as { recent: unknown[] }).recent.length, 0);
  assert.equal(await post("/api/transfers/to-evm", base), 202);
  assert.equal(await (await fetch(base)).text(), "page");
  const name = dir.split("/").pop();
  assert.equal((await fetch(`${base}/..%2f${name}-secret`)).status, 404);
  assert.equal((await fetch(`${base}/%E0%A4%A`)).status, 400);
});
