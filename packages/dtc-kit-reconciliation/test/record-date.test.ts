// SPDX-License-Identifier: Apache-2.0
// M16 end to end: a testnet HoldersSnapshot of the demo token, taken at DTC's record-date capture instant,
// goes through capture and reconciliation. Participant books, the credit and the DTC balance export are
// synthetic (DTC-shaped, not DTC-certified); only the token balances are real testnet state.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";
import { capturePositions } from "@sik/dtc-kit-core";
import { SnapshotRejected, holdersSnapshotPositionSource, positionsFromHoldersSnapshot, reconcile, type AllocationInput } from "../src/index.ts";
import { profile, trust } from "./helpers.ts";

const read = (p: string) => JSON.parse(readFileSync(new URL(`../../../fixtures/testnet/${p}`, import.meta.url), "utf8"));
const demo = read("demo-token.json") as { token: { contractId: string }; accounts: Record<string, { address: string }> };
const doc = () => read("record-date/holders-2026-12-02.json") as Record<string, any>;
const expect = { ledger: "stellar-testnet", asset: demo.token.contractId };
const args = { ledger: "stellar-testnet", cusip: "SBX000AA0", recordDate: "2026-12-02", kind: "interest" as const };
const rejects = (code: string) => (e: unknown) => e instanceof SnapshotRejected && e.code === code;
const address = (name: string) => demo.accounts[name]!.address;
const dtcExport = [["alice", 900n], ["bob", 600n], ["carol", 250n]].map(([n, tokens]) => ({ walletAddress: address(n as string), tokens: tokens as bigint }));

describe("record date on testnet (M16)", () => {
  it("captures at 20:00 New York time and reconciles with no breaks", async () => {
    const source = holdersSnapshotPositionSource(doc(), expect);
    const capture = await capturePositions(source, args, profile);
    assert.equal(Date.parse(capture.capturedAt), Date.parse("2026-12-03T01:00:00Z"));
    assert.equal(source.snapshot.ledgerSeq, 6047190);
    assert.equal(source.snapshot.holdersSum, 1750n);

    const input: AllocationInput = {
      books: {
        participant: "SBX-9002",
        clients: [{ clientId: "C-1" }, { clientId: "C-2" }],
        wallets: [
          { ledger: "stellar-testnet", address: address("alice"), kind: "client", clientId: "C-1" },
          { ledger: "stellar-testnet", address: address("bob"), kind: "client", clientId: "C-2" },
          { ledger: "stellar-testnet", address: address("carol"), kind: "internal" },
        ],
      },
      positions: capture.positions,
      credit: { participant: "SBX-9002", cusip: args.cusip, eventId: "CA-TESTNET-1", eventKind: "interest", recordDate: capture.recordDate, payDate: "2026-12-04", amount: 43_750n, currency: "USD", receivedAt: "2026-12-04T15:00:00Z" },
      trust,
    };
    const report = reconcile(input, dtcExport, { rate: { numerator: 25n, denominator: 1n }, snapshotSupply: source.snapshot.holdersSum, independentSupply: 1750n, captureAt: capture.capturedAt, snapshotAt: capture.capturedAt, trust });
    assert.deepEqual(report.breaks, []);
    assert.equal(report.clean, true);
    assert.deepEqual(report.plan?.lines.map((l) => [l.subLedger, l.tokens, l.amount]), [["C-1", 900n, 22_500n], ["C-2", 600n, 15_000n], ["HOUSE", 250n, 6_250n]]);
  });

  it("refuses to answer for an instant the snapshot does not prove", async () => {
    const source = holdersSnapshotPositionSource(doc(), expect);
    await assert.rejects(() => capturePositions(source, { ...args, recordDate: "2026-12-01" }, profile), rejects("WRONG_INSTANT"));
    await assert.rejects(() => source.positionsAt("stellar-testnet", args.cusip, "2026-12-03T01:00:02Z"), rejects("WRONG_INSTANT"));
  });

  it("refuses an edited snapshot, the wrong network and an unreconciled one", () => {
    const edited = doc();
    edited["holders"][0].balance = "901";
    assert.throws(() => positionsFromHoldersSnapshot(edited, expect), rejects("HASH_MISMATCH"));
    const relabelled = doc();
    relabelled["at"].ledgerSequence += 1;
    assert.throws(() => positionsFromHoldersSnapshot(relabelled, expect), rejects("HASH_MISMATCH"));
    assert.throws(() => positionsFromHoldersSnapshot(doc(), { ...expect, ledger: "stellar-pubnet" }), rejects("NETWORK_MISMATCH"));
  });
});
