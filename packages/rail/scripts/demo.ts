// SPDX-License-Identifier: Apache-2.0
// The whole demo in one process: the signers whose keys are here, the watcher, the prover, and the web page with its transfer button.
// Without the deployment's keys it still serves the page, which then shows the recorded evidence only.
import { appendFileSync, existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { deskServer, makeDesk, RAIL_ABI, serve, type Desk } from "../src/index.ts";
import { evmClient, hasKeys, localSigners, record } from "./env.ts";
import { guard } from "./guard.ts";
import { move } from "./move.ts";
import { makeProver } from "./prover.ts";

const DIST = fileURLToPath(new URL("../../../web/dist", import.meta.url));
const DONE = fileURLToPath(new URL("../../../.cache/rail/demo-transfers.jsonl", import.meta.url));
const PORT = Number(process.env.PORT ?? 7100);
const HOST = process.env.HOST ?? "127.0.0.1";
const log = (l: string) => console.log(`${new Date().toISOString().slice(11, 19)} ${l}`);
if (!existsSync(`${DIST}/index.html`)) throw new Error("build the page first: pnpm web:build");

let desk: Desk | null = null;
const d = record();
if (hasKeys(d)) {
  const prover = makeProver((l) => log(`[prover] ${l}`));
  const moveAndTell: typeof move = (direction, amount, started, step) =>
    move(direction, amount, started, (s) => {
      step(s);
      if (direction === "to-evm" && s.name === "burned" && s.hash) prover.watch(s.hash);
    });
  const open = makeDesk({ move: moveAndTell, amount: "5", perHour: 12, log, onDone: (t) => appendFileSync(DONE, `${JSON.stringify({ at: new Date().toISOString(), ...t })}\n`) });
  desk = open;
  for (const { signer, port } of localSigners(d)) serve(signer, port, (l) => log(`[signer ${port - 7100}] ${l}`));
  if (await evmClient.readContract({ address: d.evm.rail, abi: RAIL_ABI, functionName: "paused" })) open.pause("The bridge is paused.");
  guard(d, (l) => log(`[watcher] ${l}`), () => log("[watcher] watching both chains")).then(
    (why) => open.pause(`The watcher paused the bridge: ${why}.`),
    (e: Error) => {
      log(`[watcher] stopped: ${e.message}`);
      open.pause("The watcher is not running, so transfers are off.");
    },
  );
  void prover.run((b, p) => {
    log(`[prover] burn ${b.nonce} confirmed by Stellar's validators, ${p.live ? "heard live" : "from their archives"}${p.minted ? ", and minted without the signers" : ""} ${p.tx}`);
    open.proven(b.hash, p.tx);
    appendFileSync(DONE, `${JSON.stringify({ at: new Date().toISOString(), burn: b.hash, proof: p.tx, secondsAfterBurn: Math.round(Date.now() / 1000 - b.at), gas: String(p.gas), mintedByProof: p.minted, live: p.live })}\n`);
  });
} else {
  log("no keys for this deployment here: showing recorded evidence, sending is off");
}
deskServer(desk, DIST).listen(PORT, HOST, () => log(`open http://${HOST}:${PORT}`));
