// SPDX-License-Identifier: Apache-2.0
// M17: read-only checks on public mainnet tokens. Horizon GET and RPC simulation only; nothing is signed or
// sent. Writes fixtures/mainnet/<token>/receive.json and probes.json.
//   pnpm --filter @sik/irk run mainnet
import { setDefaultResultOrder } from "node:dns";
import { setDefaultAutoSelectFamily } from "node:net";
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { Keypair } from "@stellar/stellar-sdk";
import { assertNoSecrets, captureSnapshot } from "@sik/preflight-harness";
import { MAINNET, mainnetSimulator, retryingFetch } from "../src/mainnet/rpc.ts";
import { probeSac, sacId } from "../src/mainnet/probes.ts";
import { replayLibraries, type Destination, type ReceiveCase } from "../src/mainnet/receive.ts";
import { MAINNET_TARGETS } from "../src/mainnet/targets.ts";

setDefaultResultOrder("ipv4first");
setDefaultAutoSelectFamily(false);

const root = fileURLToPath(new URL("../../../fixtures/mainnet/", import.meta.url));
const write = (path: string, value: unknown) => {
  const text = JSON.stringify(value, (_k, v) => (typeof v === "bigint" ? String(v) : v), 2) + "\n";
  assertNoSecrets(text, path);
  writeFileSync(path, text);
};
const simulate = mainnetSimulator();

for (const target of MAINNET_TARGETS) {
  const token = sacId(target);
  const [other, sender] = MAINNET_TARGETS.filter((t) => t.issuer !== target.issuer).map((t) => t.issuer) as [string, string];
  const destinations: Destination[] = [
    { kind: "issuer", address: target.issuer },
    { kind: "never-created", address: Keypair.random().publicKey() }, // the secret is dropped at once
    { kind: "no-trustline", address: other },
  ];
  const { snapshot, provenance } = await captureSnapshot({
    network: "mainnet",
    ...MAINNET,
    accounts: [...destinations.map((d) => d.address), sender],
    contracts: [token],
    sacHolders: [],
    reads: ["name", "decimals"].map((fn) => ({ contractId: token, fn, args: [] })),
    simulate: destinations.map((d) => ({ contractId: token, fn: "transfer", args: [target.issuer, d.address, 1n], source: target.issuer })),
    script: "packages/irk/scripts/mainnet.ts",
    fetchImpl: retryingFetch(),
  });
  const cases: ReceiveCase[] = [];
  for (const [i, destination] of destinations.entries()) {
    const sim = snapshot.simulations[i]!.result;
    cases.push({
      destination,
      ledgerSays: sim.ok ? { ok: true } : { ok: false, ...(sim.contractErrorCode !== undefined ? { contractErrorCode: sim.contractErrorCode } : {}) },
      libraries: await replayLibraries(target, destination, sender, snapshot),
    });
  }
  const probes = await probeSac(target, other, simulate);
  const dir = `${root}${target.id}/`;
  mkdirSync(dir, { recursive: true });
  write(`${dir}receive.json`, { token: { ...target, contractId: token }, sender, state: snapshot, provenance, cases });
  write(`${dir}probes.json`, { token: { ...target, contractId: token }, network: "mainnet", rpcUrl: MAINNET.rpcUrl, capturedAt: new Date().toISOString(), probes });
  const n = (s: string) => probes.filter((p) => p.status === s).length;
  process.stdout.write(`${target.code}: probes ${n("pass")} pass, ${n("fail")} fail, ${n("not-checked")} not checked\n`);
  for (const c of cases) process.stdout.write(`  ${c.destination.kind}: ledger ${c.ledgerSays.ok ? "ok" : `#${c.ledgerSays.contractErrorCode}`} | ${c.libraries.map((l) => `${l.adapterId}=${l.error ?? l.verdict}[${l.reasons.join(",")}]${l.unmapped.length ? `?${l.unmapped.join(",")}` : ""}`).join("  ")}\n`);
}
