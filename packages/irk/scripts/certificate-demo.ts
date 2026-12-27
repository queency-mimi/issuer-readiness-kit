// SPDX-License-Identifier: Apache-2.0
// pnpm demo:certificate: checks the recorded certificate on testnet and tries to get round it. Needs no
// keys: requests are sent from a new test account and are meant to be refused.
import { readFileSync } from "node:fs";
import { address, fund, simulate, testnetServer } from "@sik/demo-token/chain";
import { Keypair } from "@stellar/stellar-sdk";
import { differences, hideFailure, readCertificate, readRecord, REFUSALS, submitRefusedListing } from "../src/certificate/index.ts";
import { packHash, verifyPack } from "../src/pack/build.ts";
import type { EvidencePack } from "../src/pack/types.ts";

const record = readRecord();
const { certificates, strictMarket, testMarket, token } = record;
const reviewer = record.reviewer.address;
const pack = JSON.parse(readFileSync(new URL(`../../../${record.report.path}`, import.meta.url), "utf8")) as EvidencePack;

let failed = false;
const show = (ok: boolean, text: string, hash?: string) => {
  failed ||= !ok;
  console.log(`${ok ? "ok " : "BAD"} ${text}${hash ? `\n      https://stellar.expert/explorer/testnet/tx/${hash}` : ""}`);
};

const server = testnetServer();
const visitor = Keypair.random();
await fund(server, visitor.publicKey());

const certificate = await readCertificate(server, visitor.publicKey(), certificates.contractId, reviewer, token);
if (!certificate) throw new Error("no certificate on testnet; the network may have been reset (pnpm certificate:record --force)");
console.log(`token        ${token}`);
console.log(`report       ${pack.summary.pass} passed, ${pack.summary.fail} failed, ${pack.summary.notChecked} not checked`);
console.log(`signed by    ${reviewer} (this project, not an outside reviewer)`);
console.log(`valid until  ${certificate.expiresAt.toISOString().slice(0, 10)}\n`);

const problems = [...verifyPack(pack), ...differences(pack, packHash(pack), certificate)];
show(problems.length === 0, problems.length ? problems.join("; ") : "the report and its evidence are exactly what the reviewer signed");

// Hide one failure and reseal the report, as someone with something to hide would.
const { pack: doctored, line } = hideFailure(pack);
show(differences(doctored, packHash(doctored), certificate).length > 0, `a copy that hides failure ${line} does not match the certificate`);

const on = { certificates, reviewer, token };
const strict = await submitRefusedListing(server, visitor, { ...on, market: strictMarket });
show(strict.code === 4, `a market that accepts no failures refuses the token: ${REFUSALS[strict.code]}`, strict.hash);
const unknown = await submitRefusedListing(server, visitor, { ...on, market: testMarket, token: certificates.contractId });
show(unknown.code === 1, `a contract nobody reviewed is refused: ${REFUSALS[unknown.code]}`, unknown.hash);
const listed = await simulate(server, visitor.publicKey(), testMarket.contractId, "is_listed", address(token));
show(listed.value === true, `a test market that accepts ${testMarket.maxFailed} known failures lists it while the certificate lasts`);
process.exitCode = failed ? 1 : 0;
