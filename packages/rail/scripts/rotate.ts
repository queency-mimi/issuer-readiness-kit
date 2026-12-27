// SPDX-License-Identifier: Apache-2.0
// Changes who signs, on both chains. Only the owner can, and only after the waiting period.
//   rotate.ts check CARD CARD CARD     proves each signer holds its key and answers correctly; writes nothing
//   rotate.ts propose CARD CARD CARD   the same checks, then starts the waiting period on both chains
//   rotate.ts apply                    checks the signers again, then switches both chains
//   rotate.ts cancel
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { Contract, Keypair, rpc, scValToNative, TransactionBuilder, xdr } from "@stellar/stellar-sdk";
import { address, invoke, testnetServer, TESTNET_PASSPHRASE } from "@sik/demo-token/chain";
import type { Hex } from "viem";
import { checkCard, configVal, control, httpSigner, RAIL_ABI, rehearse, type SignerCard } from "../src/index.ts";
import { evmClient, evmWallet, keys, PROFILE, record, RECORD_PATH, ROTATION_PATH, SIGNERS_PATH } from "./env.ts";

const [command, ...files] = process.argv.slice(2);
const d = record();
const k = keys();
const server = testnetServer();
const owner = Keypair.fromSecret(k.stellar.owner);
const evmOwner = evmWallet(k.evm.deployer);
const evmRail = { address: d.evm.rail, abi: RAIL_ABI } as const;

const current = await evmClient.readContract({ ...evmRail, functionName: "config" });
const configOf = (cards: SignerCard[]) => ({ ...current, signers: cards.map((c) => c.address.toLowerCase() as Hex).sort() });
const mined = async (what: string, hash: Hex) => {
  if ((await evmClient.waitForTransactionReceipt({ hash })).status !== "success") throw new Error(`${what} failed: ${hash}`);
  console.log(`evm     ${what} ${hash}`);
};
const onStellar = async (what: string, fn: string, ...args: xdr.ScVal[]) => console.log(`stellar ${what} ${(await invoke(server, owner, d.stellar.rail, fn, ...args)).hash}`);

/** The signers each chain accepts right now. */
async function inUse(): Promise<{ stellar: string; evm: string }> {
  const tx = new TransactionBuilder(await server.getAccount(owner.publicKey()), { fee: "100", networkPassphrase: TESTNET_PASSPHRASE }).addOperation(new Contract(d.stellar.rail).call("config")).setTimeout(60).build();
  const sim = await server.simulateTransaction(tx);
  if (!rpc.Api.isSimulationSuccess(sim)) throw new Error("could not read the signers on Stellar");
  const { signers } = scValToNative(sim.result!.retval) as { signers: Uint8Array[] };
  const evm = await evmClient.readContract({ ...evmRail, functionName: "config" });
  return { stellar: signers.map((s) => `0x${Buffer.from(s).toString("hex")}`).join(), evm: evm.signers.map((s) => s.toLowerCase()).join() };
}

async function check(cards: SignerCard[]): Promise<void> {
  if (cards.length !== current.signers.length) throw new Error(`this rail has ${current.signers.length} signers; give one card for each`);
  if (new Set(cards.map((c) => c.address.toLowerCase())).size !== cards.length) throw new Error("the same signer twice");
  const next = await evmClient.readContract({ ...evmRail, functionName: "nextNonce" });
  if (next === 0n) throw new Error("make one transfer in each direction first, so the signers have something to be checked against");
  for (const c of cards) await checkCard(c, d);
  await Promise.all(cards.map((c) => rehearse(httpSigner(c.url), c.address, d, { stellar: 0n, evm: 0n })));
  for (const c of cards) {
    console.log(`ok      ${c.address} run by ${c.operator} at ${c.url}`);
  }
  const { alone, most } = control(cards, current.threshold);
  console.log(alone ? `WARNING ${alone} would run ${most} of ${cards.length} signers and could approve transfers alone` : `ok      by their own statements, no operator can approve a transfer alone`);
}

if (command === "check" || command === "propose") {
  const cards = files.map((f) => JSON.parse(readFileSync(resolve(process.env.INIT_CWD ?? ".", f), "utf8")) as SignerCard);
  await check(cards);
  if (command === "propose") {
    const config = configOf(cards);
    writeFileSync(ROTATION_PATH, `${JSON.stringify(cards, null, 2)}\n`);
    await onStellar("proposed the new signers", "propose", xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("Config"), configVal(config)]));
    await mined("proposed the new signers", await evmOwner.writeContract({ ...evmRail, functionName: "proposeConfig", args: [config] }));
    const delay = await evmClient.readContract({ ...evmRail, functionName: "delay" });
    console.log(`apply after ${new Date(Date.now() + Number(delay) * 1000).toISOString()}`);
  }
} else if (command === "apply") {
  if (!existsSync(ROTATION_PATH)) throw new Error("nothing was proposed from here");
  const cards = JSON.parse(readFileSync(ROTATION_PATH, "utf8")) as SignerCard[];
  await check(cards);
  const config = configOf(cards);
  const want = config.signers.join();
  // Both must be ready before either changes: with different signers on each side, transfers would stop. A side that
  // has already switched is skipped, so running this again finishes a switch that was cut short.
  const before = await inUse();
  if (before.evm !== want) await evmClient.simulateContract({ ...evmRail, functionName: "applyConfig", args: [config], account: evmOwner.account });
  if (before.stellar !== want) await onStellar("switched to the new signers", "apply");
  if (before.evm !== want) await mined("switched to the new signers", await evmOwner.writeContract({ ...evmRail, functionName: "applyConfig", args: [config] }));
  const after = await inUse();
  if (after.stellar !== want || after.evm !== want) throw new Error("the two chains do not both show the new signers; run apply again");
  const raw = JSON.parse(readFileSync(RECORD_PATH, "utf8"));
  raw.signers = [...cards].sort((a, b) => (a.address.toLowerCase() < b.address.toLowerCase() ? -1 : 1)).map((c) => c.address);
  raw.disclaimer = `DEMO-ONLY. Testnet, not audited, not for value. Signers are run by, in their own words: ${cards.map((c) => c.operator).join(", ")}.`;
  writeFileSync(RECORD_PATH, `${JSON.stringify(raw, null, 2)}\n`);
  writeFileSync(SIGNERS_PATH, `${JSON.stringify(cards, null, 2)}\n`);
  rmSync(ROTATION_PATH);
  console.log(`${PROFILE} rail now uses the new signers. Update who runs them in web/src/views/Bridge.tsx, README.md and docs/rail/README.md`);
} else if (command === "cancel") {
  await onStellar("cancelled", "cancel", address(owner.publicKey()));
  await mined("cancelled", await evmOwner.writeContract({ ...evmRail, functionName: "cancel" }));
  rmSync(ROTATION_PATH, { force: true });
} else throw new Error("usage: rotate.ts check|propose CARD CARD CARD, apply or cancel");
