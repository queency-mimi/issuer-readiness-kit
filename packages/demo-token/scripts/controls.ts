// SPDX-License-Identifier: Apache-2.0
// Control actions on the shared demo token (kit M15). Testnet only (G-VALUE).
//   pnpm demo-token:controls
// Three parts, all recorded under fixtures/testnet/controls/:
//   1. maker-checker approves and executes freeze, forced_transfer and unfreeze, and its audit log is exported;
//   2. the dtc-kit SEP-57 adapter's own plans are submitted (DTC-026);
//   3. what forced_transfer does to a frozen, partly frozen or unverified party and while paused (DTC-024).
// Every change is undone: the script fails unless balances, frozen state and pause state end as they started.
// Only the token operator key is read (from the git-ignored .cache/); every other key is made at run time.
import { mkdirSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";
import { Account, Contract, Keypair, Networks, Operation, rpc, TransactionBuilder } from "@stellar/stellar-sdk";
import type { Transaction, xdr } from "@stellar/stellar-sdk";
import { StellarSep57Adapter } from "@sik/dtc-kit-adapter-stellar-sep57";
import { requestForceTransfer } from "@sik/dtc-kit-core";
import type { ChainActionPlan } from "@sik/dtc-kit-core";
import { loadBundledProfile, resolveProfile } from "@sik/dtc-kit-profile-spec";
import { AuditLog, FileAuditStore, MkrError, StubSigner, toCsv, toJsonl, verifyEntries } from "@sik/maker-checker";
import type { ControlActionParams, PolicyDoc } from "@sik/maker-checker";
import { createRpcAuthDeps, friendbotFund } from "@sik/maker-checker/net";
import { RequestService } from "@sik/maker-checker/service";
import { createRpcSubmitter } from "@sik/maker-checker/submit";
import { KEYS_PATH, readDemoToken } from "../src/index.ts";
import { address, bool, i128, invoke, read, send, simulate, TESTNET_RPC, testnetServer } from "../src/chain.ts";

const SCRIPT = "packages/demo-token/scripts/controls.ts";
const OUT = fileURLToPath(new URL("../../../fixtures/testnet/controls/", import.meta.url));
const PASSPHRASE = Networks.TESTNET;
const COOLDOWN = 10;
const log = (m: string) => process.stderr.write(`[controls] ${m}\n`);
const now = () => new Date().toISOString().slice(0, 19) + "Z";
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

const record = readDemoToken();
const token = record.token.contractId;
const registry = record.registry.contractId;
const { alice, bob, carol, mallory } = Object.fromEntries(Object.entries(record.accounts).map(([k, v]) => [k, v.address])) as Record<"alice" | "bob" | "carol" | "mallory", string>;
const operator = Keypair.fromSecret((JSON.parse(readFileSync(KEYS_PATH, "utf8")) as { operator: string }).operator);
const server = testnetServer();
if ((await server.getNetwork()).passphrase !== PASSPHRASE) throw new Error("not testnet (G-VALUE)");

const view = (fn: string, ...args: xdr.ScVal[]) => read(server, operator.publicKey(), token, fn, ...args);
async function state() {
  const holders: Record<string, { balance: string; frozen: boolean; frozenTokens: string }> = {};
  for (const [name, who] of Object.entries({ alice, bob, carol, mallory })) {
    holders[name] = {
      balance: String(await view("balance", address(who))),
      frozen: Boolean(await view("is_frozen", address(who))),
      frozenTokens: String(await view("get_frozen_tokens", address(who))),
    };
  }
  return { totalSupply: String(await view("total_supply")), paused: Boolean(await view("paused")), holders };
}
const before = await state();
if (before.holders["bob"]!.frozen || before.paused || BigInt(before.holders["bob"]!.balance) < 20n) throw new Error(`unexpected starting state: ${JSON.stringify(before)}`);

// ---------------------------------------------------------------- 1. maker-checker

const makerChecker = async () => {
  const startedAt = now();
  const { deps, server: authServer } = createRpcAuthDeps({ rpcUrl: TESTNET_RPC, networkPassphrase: PASSPHRASE });
  const people = ["admin-dana", "checker-bob", "checker-carol", "maker-alice"] as const;
  const wallets = Object.fromEntries(people.map((p) => [p, new StubSigner(`${p}-sep53`)]));
  const operatorSigner = new StubSigner("operator-key", "sign", operator);
  const feePayer = new StubSigner("fee-payer-key");
  const signers: Record<string, StubSigner> = { "operator-key": operatorSigner, "fee-payer-key": feePayer };
  const heldBy: Record<string, string> = { "operator-key": "admin-dana", "fee-payer-key": "checker-carol" };
  log("funding a run-time fee payer");
  await friendbotFund(feePayer.address, authServer);

  const unix = () => Math.floor(Date.now() / 1000);
  const iso = (t: number) => new Date(t * 1000).toISOString().slice(0, 19) + "Z";
  const policy: PolicyDoc = {
    version: 1,
    id: "sik-demo-token-controls",
    name: "Controls on the kit demo token (testnet; fictional people)",
    network: { name: "testnet", passphrase: PASSPHRASE },
    validity: { notBefore: iso(unix() - 60), expiresAt: iso(unix() + 86400) },
    principals: people.map((id) => ({ id, label: id, roles: [id.split("-")[0] as "admin" | "checker" | "maker"], address: wallets[id]!.address, attestation: ["stellar-sep53"] })),
    separation: { makerCannotSign: true },
    requestTtlSeconds: 3600,
    authEntryTtlLedgers: 720,
    rules: [
      {
        id: "allow-controls",
        effect: "allow",
        description: "Freeze, unfreeze and forced transfer: two checkers and one admin, then a cooldown. Forced transfers only to the two listed holders.",
        match: {
          targets: [{ contract: token, functions: [{ name: "forced_transfer", amountArg: 2, recipientArg: 1, recipients: [alice, bob].sort() }, { name: "set_address_frozen" }] }],
          controlKinds: ["forced_transfer", "freeze", "unfreeze"],
        },
        makers: ["maker-alice"],
        approval: { checkers: { min: 2, from: ["checker-bob", "checker-carol"] }, admins: { min: 1, from: ["admin-dana"] } },
        cooldownSeconds: COOLDOWN,
      },
      { id: "deny-mint-burn", effect: "deny", match: { targets: [{ contract: token, functions: [{ name: "burn" }, { name: "mint" }] }] } },
    ],
  };

  const work = fileURLToPath(new URL("../../../.cache/testnet/", import.meta.url));
  mkdirSync(work, { recursive: true });
  const auditPath = `${work}controls-audit-${Date.now()}.jsonl`;
  const audit = new AuditLog(new FileAuditStore(auditPath));
  const svc = new RequestService({
    audit,
    auth: deps,
    submitter: createRpcSubmitter({ server: authServer, networkPassphrase: PASSPHRASE }),
    clock: unix,
    signerPrincipal: (s) => heldBy[s],
  });
  const { policyHash } = await svc.registerPolicy(policy, "admin-dana");

  const refusals: { attempt: string; code: string; message: string }[] = [];
  const refused = async (attempt: string, fn: () => Promise<unknown>) => {
    try {
      await fn();
    } catch (e) {
      if (!(e instanceof MkrError)) throw e;
      refusals.push({ attempt, code: e.code, message: e.message });
      log(`refused (${e.code}): ${attempt}`);
      return;
    }
    throw new Error(`should have been refused: ${attempt}`);
  };
  const approve = async (requestId: string, who: (typeof people)[number]) => {
    const s = svc.approvalStatementFor(requestId, who, "approve");
    const signed = await wallets[who]!.signMessage({ message: s.message, address: wallets[who]!.address, requestId });
    if (signed.status !== "signed") throw new Error("declined");
    return svc.recordApproval(requestId, { approver: who, decision: "approve", at: s.statement.at, nonce: s.statement.nonce, attestation: { scheme: "stellar-sep53", address: signed.signerAddress, signatureBase64: signed.signatureBase64 } });
  };

  const actions: { title: string; requestId: string; headline: string; txHash: string; ledger: number; after: Awaited<ReturnType<typeof state>> }[] = [];
  const execute = async (title: string, params: ControlActionParams) => {
    log(title);
    const proposed = await svc.proposeControl({ policyHash, maker: "maker-alice", source: feePayer.address, params, reason: title });
    const id = proposed.record.request.id;
    if (actions.length === 0) {
      await refused("the maker approves their own request", () => approve(id, "maker-alice"));
      await refused("planning before the approvals are in", () => svc.plan(id));
    }
    for (const who of ["checker-bob", "checker-carol", "admin-dana"] as const) await approve(id, who);
    await sleep((COOLDOWN + 2) * 1000);
    const { plan } = await svc.plan(id);
    for (const slot of plan.slots) {
      const signed = await operatorSigner.signAuthEntry({ networkPassphrase: PASSPHRASE, entryXdr: slot.entryXdr, validUntil: slot.signatureExpirationLedger, preimageXdr: "", preimageHash: slot.preimageHash, nodePath: "0", address: slot.address, summary: svc.get(id).record.request.summary.tree, requestId: id, slotId: slot.slotId });
      if (signed.status !== "signed") throw new Error("operator declined");
      await svc.addAuthShare(id, { slotId: slot.slotId, signerId: "operator-key", signedEntryXdr: signed.entryXdr });
    }
    const { envelopeXdr } = await svc.assemble(id);
    const envelope = await signers["fee-payer-key"]!.signTransaction({ networkPassphrase: PASSPHRASE, envelopeXdr, address: feePayer.address, summary: [], requestId: id });
    if (envelope.status !== "signed") throw new Error("fee payer declined");
    await svc.addEnvelopeSignature(id, { signerId: "fee-payer-key", signedEnvelopeXdr: envelope.envelopeXdr });
    const done = await svc.submit(id);
    await sleep(3000);
    const after = await state();
    actions.push({ title, requestId: id, headline: done.record.request.summary.headline, txHash: done.submit!.txHash, ledger: done.submit!.ledger!, after });
    return after;
  };

  const common = { token, operator: operator.publicKey(), decimals: 0 };
  await refused("a forced transfer to an account that is not on the recipients list (the token itself would allow it)", () =>
    svc.proposeControl({ policyHash, maker: "maker-alice", source: feePayer.address, params: { kind: "forced_transfer", ...common, from: alice, to: mallory, amount: "1" } }),
  );
  const frozen = await execute("Freeze bob", { kind: "freeze", ...common, userAddress: bob });
  const bobTransfer = await simulate(server, bob, token, "transfer", address(bob), address(alice), i128(1));
  const moved = await execute("Forced transfer of 10 from frozen bob to alice", { kind: "forced_transfer", ...common, from: bob, to: alice, amount: "10" });
  await execute("Unfreeze bob", { kind: "unfreeze", ...common, userAddress: bob });
  await execute("Forced transfer of 10 back from alice to bob", { kind: "forced_transfer", ...common, from: alice, to: bob, amount: "10" });
  if (!frozen.holders["bob"]!.frozen || bobTransfer.ok || BigInt(moved.holders["bob"]!.balance) !== BigInt(before.holders["bob"]!.balance) - 10n) throw new Error("the actions did not have the expected effect");

  const entries = await audit.readAll();
  const verified = verifyEntries(entries);
  if (!verified.ok) throw new Error("audit chain does not verify");
  const jsonl = toJsonl(entries);
  writeFileSync(`${OUT}audit.jsonl`, jsonl);
  writeFileSync(`${OUT}control-actions.csv`, toCsv(entries, { controlActions: true, head: verified.head! }));
  rmSync(auditPath, { force: true });
  return {
    startedAt,
    finishedAt: now(),
    policy,
    policyHash,
    refusals,
    frozenHolderTransfer: { call: "transfer(bob, alice, 1) while bob is frozen (simulated)", ok: bobTransfer.ok, error: errorCode(bobTransfer.error) },
    actions,
    audit: { file: "audit.jsonl", sha256: createHash("sha256").update(jsonl).digest("hex"), entries: verified.entries, head: verified.head },
  };
};

function errorCode(message: string | undefined): number | null {
  const m = /Error\(Contract, #(\d+)\)/.exec(message ?? "");
  return m ? Number(m[1]) : null;
}

// ---------------------------------------------------------------- 2. adapter plans (DTC-026)

const adapterPlans = async () => {
  const profile = resolveProfile(loadBundledProfile("dtc-stellar"));
  const adapter = new StellarSep57Adapter({ network: "testnet", tokenContractId: token, operator: operator.publicKey(), profile });
  const req = (who: string) => ({ ledger: "stellar-testnet", address: who, cusip: "SBX000AA0" });
  const steps: { step: string; action: string; hash: string; ledger: number; successful: boolean; operations: string[]; resultCodes: null; balancesAfter: Record<string, string> }[] = [];
  const run = async (title: string, plan: ChainActionPlan) => {
    if (!plan.envelopeXdr) throw new Error(`${title}: the plan has no envelope: ${plan.caveats.join("; ")}`);
    const parsed = TransactionBuilder.fromXDR(plan.envelopeXdr, PASSPHRASE) as Transaction;
    const op = parsed.operations[0]!;
    if (parsed.operations.length !== 1 || op.type !== "invokeHostFunction") throw new Error(`${title}: unexpected plan shape`);
    // Exactly the planned call; sequence, footprint and fee are filled in at submission.
    const sent = await send(server, operator, Operation.invokeHostFunction({ func: op.func, auth: [] }));
    await sleep(3000);
    const s = await state();
    log(`${title}: ledger ${sent.ledger}`);
    steps.push({ step: title, action: plan.action, hash: sent.hash, ledger: sent.ledger, successful: true, operations: plan.steps.map((x) => x.op), resultCodes: null, balancesAfter: Object.fromEntries(Object.entries(s.holders).map(([k, v]) => [k, v.balance])) });
    return s;
  };
  // SC-018: the override moves bob's tokens with no signature from bob.
  await run("SC-018 force transfer bob -> alice 10, operator signature only", adapter.planForceTransfer({ ...req(bob), to: alice, tokens: 10n }));
  await run("restore: force transfer alice -> bob 10", adapter.planForceTransfer({ ...req(alice), to: bob, tokens: 10n }));
  const restricted = await run("restrict bob", adapter.planRestrict({ ...req(bob), inbound: true, outbound: true }));
  const unrestricted = await run("unrestrict bob", adapter.planUnrestrict(req(bob)));
  const minted = await run("mint 5 to alice", adapter.planMint({ ...req(alice), tokens: 5n }));
  await run("burn 5 from alice", adapter.planBurn({ ...req(alice), tokens: 5n }));
  if (!restricted.holders["bob"]!.frozen || unrestricted.holders["bob"]!.frozen || BigInt(minted.totalSupply) !== BigInt(before.totalSupply) + 5n) throw new Error("adapter plans did not have the expected effect");

  // The DTC rule "the destination must be a Registered Wallet" is refused above the chain.
  const from = { id: "W-1", participant: "SBX-9002", ledger: "stellar-testnet", address: bob, kind: "internal", status: "Completed", ofacCleared: true, onChainAllowlisted: true } as const;
  const refusal = requestForceTransfer({ id: "FT-1", from, to: undefined, toAddress: mallory, cusip: "SBX000AA0", tokens: 1n, reason: "erroneous", requestedAt: now() }, profile);
  return { steps, registeredWalletRefusal: refusal.ok ? null : refusal.code };
};

// ---------------------------------------------------------------- 3. semantics (DTC-024)

const semantics = async () => {
  const observations: { id: string; question: string; call: string; ok: boolean; errorCode: number | null; events: string[]; ledger: number }[] = [];
  const probe = async (id: string, question: string, call: string, source: string, fn: string, ...args: xdr.ScVal[]) => {
    const account = await server.getAccount(source);
    const tx = new TransactionBuilder(new Account(source, account.sequenceNumber()), { fee: "100", networkPassphrase: PASSPHRASE }).addOperation(new Contract(token).call(fn, ...args)).setTimeout(60).build();
    const sim = await server.simulateTransaction(tx);
    const failed = rpc.Api.isSimulationError(sim);
    observations.push({ id, question, call, ok: !failed, errorCode: failed ? errorCode(sim.error) : null, events: failed ? [] : eventNames(sim.events), ledger: sim.latestLedger });
    log(`${id}: ${failed ? `error ${errorCode(sim.error)}` : "ok"}`);
  };
  const op = operator.publicKey();
  const forced = (id: string, question: string, from: [string, string], to: [string, string], amount: number) =>
    probe(id, question, `forced_transfer(${from[0]}, ${to[0]}, ${amount}, operator)`, op, "forced_transfer", address(from[1]), address(to[1]), i128(amount), address(op));

  await forced("from-frozen", "forced_transfer from a frozen address", ["carol", carol], ["alice", alice], 1);
  await forced("to-frozen", "forced_transfer to a frozen address", ["alice", alice], ["carol", carol], 1);
  await forced("to-unverified", "forced_transfer to an address the identity verifier rejects", ["alice", alice], ["mallory", mallory], 1);
  await probe("transfer-to-frozen", "can a frozen address receive an ordinary transfer", "transfer(alice, carol, 1)", alice, "transfer", address(alice), address(carol), i128(1));
  await probe("transfer-to-unverified", "ordinary transfer to an unverified address", "transfer(alice, mallory, 1)", alice, "transfer", address(alice), address(mallory), i128(1));

  const bobBalance = BigInt(before.holders["bob"]!.balance);
  await invoke(server, operator, token, "freeze_partial_tokens", address(bob), i128(bobBalance - 5n), address(op));
  try {
    await sleep(3000);
    await forced("from-partly-frozen", `forced_transfer of 10 when only 5 are free (${bobBalance - 5n} frozen)`, ["bob", bob], ["alice", alice], 10);
  } finally {
    await invoke(server, operator, token, "unfreeze_partial_tokens", address(bob), i128(bobBalance - 5n), address(op));
  }
  await invoke(server, operator, token, "pause", address(op));
  try {
    await sleep(3000);
    await forced("while-paused", "forced_transfer while the token is paused", ["alice", alice], ["bob", bob], 1);
    await probe("freeze-while-paused", "set_address_frozen while the token is paused", "set_address_frozen(bob, true, operator)", op, "set_address_frozen", address(bob), bool(true), address(op));
  } finally {
    await invoke(server, operator, token, "unpause", address(op));
  }
  return { method: "simulateTransaction against the demo token (OpenZeppelin stellar-tokens 0.7.1); the partly-frozen and paused variants first put the token in that state and undo it", registry, observations };
};

/** Names (first topic) of the contract events a simulation reports. */
function eventNames(events: rpc.Api.SimulateTransactionSuccessResponse["events"]): string[] {
  const names: string[] = [];
  for (const d of events ?? []) {
    const body = d.event.body as unknown as { v0?: { topics: xdr.ScVal[] } };
    if (d.event.type.name !== "contract") continue;
    const first = body.v0?.topics[0] as unknown as { sym?: { toString(): string } } | undefined;
    names.push(String(first?.sym ?? "?"));
  }
  return names;
}

// ----------------------------------------------------------------

mkdirSync(OUT, { recursive: true });
const mc = await makerChecker();
const adapter = await adapterPlans();
const sem = await semantics();
await sleep(5000);
const after = await state();
if (JSON.stringify(after) !== JSON.stringify(before)) throw new Error(`state not restored:\nbefore ${JSON.stringify(before)}\nafter  ${JSON.stringify(after)}`);

const head = { network: "testnet", script: SCRIPT, token, containsSecrets: false, disclaimer: "DEMO-ONLY testnet run with fictional people. Not audited, not DTC-certified." };
const write = (name: string, value: unknown) => writeFileSync(`${OUT}${name}`, JSON.stringify(value, null, 2) + "\n");
write("maker-checker-run.json", { schema: "sik.controls-run/1", ...head, ...mc, stateBefore: before, stateAfter: after });
write("adapter-run.json", { ...head, finishedAt: now(), asset: { code: record.token.symbol, issuer: token }, ...adapter });
write("sep57-semantics.json", { schema: "sik.sep57-semantics/1", ...head, capturedAt: now(), ...sem });
log(`recorded in ${OUT}; state restored (supply ${after.totalSupply})`);
