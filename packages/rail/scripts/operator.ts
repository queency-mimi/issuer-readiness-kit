// SPDX-License-Identifier: Apache-2.0
// Runs ONE signer for somebody else's rail. It makes its own key on this machine, and needs nothing from the owner
// but the public deployment record. See docs/rail/OPERATOR.md.
//   OPERATOR="Your name" PUBLIC_URL=https://signer.example pnpm signer
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { generatePrivateKey } from "viem/accounts";
import type { Hex } from "viem";
import { evmBurns, makeCard, makeSigner, serve, stellarBurns } from "../src/index.ts";
import { EVM_RPCS, record, STELLAR_RPCS } from "./env.ts";

const PORT = Number(process.env.PORT ?? 7104);
const HOST = process.env.HOST ?? "127.0.0.1";
const DIR = resolve(process.env.SIGNER_DIR ?? new URL("../../../.cache/rail/operator", import.meta.url).pathname);
const operator = process.env.OPERATOR;
if (!operator) throw new Error('say who you are: OPERATOR="Your name"');
const url = process.env.PUBLIC_URL ?? `http://${HOST}:${PORT}`;

const keyFile = resolve(DIR, "key");
if (!existsSync(keyFile)) {
  mkdirSync(dirname(keyFile), { recursive: true, mode: 0o700 });
  writeFileSync(keyFile, `${generatePrivateKey()}\n`, { mode: 0o600, flag: "wx" });
}
const key = readFileSync(keyFile, "utf8").trim() as Hex;

const d = record();
// Every provider must agree, so one that lies gets no signature. An operator should set their own.
const stellar = STELLAR_RPCS.map((u) => stellarBurns(u, d.stellar.passphrase, d.stellar.rail));
const evm = EVM_RPCS.slice(0, 2).map((u) => evmBurns(u, d.evm.chainId, d.evm.rail));
const signer = makeSigner({ key, deployment: d, sources: { stellar, evm } });

const card = resolve(DIR, "signer-card.json");
writeFileSync(card, `${JSON.stringify(await makeCard(key, d, operator, url), null, 2)}\n`);
serve(signer, PORT, (l) => console.log(`${new Date().toISOString()} ${l}`), HOST);
console.log(`signer ${signer.address} is listening on ${HOST}:${PORT}
send this file to the rail's owner: ${card}
never send or copy: ${keyFile}`);
