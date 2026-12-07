// SPDX-License-Identifier: Apache-2.0
// Node-only (reads the holders-at-ledger schema from disk). Browser code imports "@sik/dtc-kit-reconciliation/browser".
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { Ajv2020 } from "ajv/dist/2020.js";
import addFormats from "ajv-formats";
import { canonicalBytes, sha256Prefixed } from "@sik/canonical";
import type { CapturedPosition, LedgerId, PositionSource } from "@sik/dtc-kit-core";

/**
 * CONTRACT: the HoldersSnapshot JSON shape is owned by the holders-at-ledger project
 * (docs/holders-at-ledger/README.md, Specification section 3; schema schemas/holders-at-ledger/holders-snapshot.schema.json, $id
 * urn:sik:holders-at-ledger:schema:holders-snapshot:1.0.0). This package does NOT redefine it: the input is
 * `unknown` and is validated against that project's published schema, read from disk (DTC_HAL_SCHEMA, or the
 * in-repo copy under schemas/holders-at-ledger/). Only the members needed here are read after validation.
 */
export const HAL_SCHEMA_DEFAULT_PATH = fileURLToPath(new URL("../../../schemas/holders-at-ledger/holders-snapshot.schema.json", import.meta.url));

export class SnapshotRejected extends Error {
  readonly code: "SCHEMA" | "SCHEMA_UNAVAILABLE" | "ASSET_MISMATCH" | "NETWORK_MISMATCH" | "HASH_MISMATCH" | "UNRECONCILED" | "WRONG_INSTANT";
  constructor(code: SnapshotRejected["code"], message: string) {
    super(`${code}: ${message}`);
    this.name = "SnapshotRejected";
    this.code = code;
  }
}

let validator: ((d: unknown) => boolean) & { errors?: { instancePath: string; message?: string; params?: unknown }[] | null } = undefined as never;

function validate(doc: unknown, schemaPath: string): void {
  if (!validator) {
    if (!existsSync(schemaPath)) throw new SnapshotRejected("SCHEMA_UNAVAILABLE", `holders-at-ledger schema not found at ${schemaPath}; set DTC_HAL_SCHEMA`);
    const ajv = new Ajv2020({ allErrors: true, strict: false });
    addFormats.default(ajv);
    validator = ajv.compile(JSON.parse(readFileSync(schemaPath, "utf8")));
  }
  if (!validator(doc)) {
    const problems = (validator.errors ?? []).map((e) => `${e.instancePath || "/"} ${e.message ?? "invalid"} ${JSON.stringify(e.params ?? {})}`);
    throw new SnapshotRejected("SCHEMA", problems.join("; "));
  }
}

/** Ledger ids a Stellar snapshot can stand for, and the `network.name` each one requires. */
const NETWORK_OF: Record<string, string> = { "stellar-pubnet": "public", "stellar-testnet": "testnet" };

/** Recompute both hashes (SPEC section 4); a snapshot edited after it was sealed is refused. */
function verifyHashes(doc: Record<string, unknown>): void {
  const { provenance: _p, holdersHash, snapshotHash, ...hashed } = doc;
  const hash = (v: unknown) => sha256Prefixed(canonicalBytes(v));
  if (hash(doc["holders"]) !== holdersHash) throw new SnapshotRejected("HASH_MISMATCH", "holdersHash does not match the holders list");
  if (hash(hashed) !== snapshotHash) throw new SnapshotRejected("HASH_MISMATCH", "snapshotHash does not match the document");
}

interface ValidatedSnapshot {
  network: { name: string };
  provenance?: { requested?: { kind?: string; valueUnix?: number; nextLedgerClosedAtUnix?: number } };
  asset: { canonical: string; decimals: number };
  at: { ledgerSequence: number; closedAt: string };
  holders: { address: string; holderType: string; balance: string }[];
  reconciliation: { status: string; holdersSum: string };
  snapshotHash: string;
  holdersHash: string;
}

export interface MappedSnapshot {
  /** Balances in the asset's BASE units (lossless). For a decimals-0 DTC token these are whole tokens. */
  positions: CapturedPosition[];
  /** Claimable balances and liquidity pools: holders of supply, but not wallets a registry can register. */
  excluded: { address: string; holderType: string; balance: bigint }[];
  ledger: LedgerId;
  ledgerSeq: number;
  closedAt: string;
  decimals: number;
  /** The snapshot's own hash (sha256:...), the value to compare in a reconciliation. */
  supplyHash: string;
  holdersHash: string;
  holdersSum: bigint;
  reconciliation: string;
}

/** Map a HoldersSnapshot document to record-date positions (DTC-032). */
export function positionsFromHoldersSnapshot(snapshot: unknown, expect: { ledger: LedgerId; asset: string }, opts: { schemaPath?: string } = {}): MappedSnapshot {
  validate(snapshot, opts.schemaPath ?? process.env["DTC_HAL_SCHEMA"] ?? HAL_SCHEMA_DEFAULT_PATH);
  verifyHashes(snapshot as Record<string, unknown>);
  const s = snapshot as ValidatedSnapshot;
  if (NETWORK_OF[expect.ledger] !== s.network.name) throw new SnapshotRejected("NETWORK_MISMATCH", `snapshot is from the ${s.network.name} network, expected ${expect.ledger}`);
  if (s.asset.canonical !== expect.asset) throw new SnapshotRejected("ASSET_MISMATCH", `snapshot is for ${s.asset.canonical}, expected ${expect.asset}`);
  const positions: CapturedPosition[] = [];
  const excluded: MappedSnapshot["excluded"] = [];
  for (const h of s.holders) {
    const balance = BigInt(h.balance);
    if (h.holderType === "account" || h.holderType === "contract") positions.push({ address: h.address, tokens: balance });
    else excluded.push({ address: h.address, holderType: h.holderType, balance });
  }
  return {
    positions,
    excluded,
    ledger: expect.ledger,
    ledgerSeq: s.at.ledgerSequence,
    closedAt: s.at.closedAt,
    decimals: s.asset.decimals,
    supplyHash: s.snapshotHash,
    holdersHash: s.holdersHash,
    holdersSum: BigInt(s.reconciliation.holdersSum),
    reconciliation: s.reconciliation.status,
  };
}

/**
 * A HoldersSnapshot as the record-date `PositionSource` (M16). It answers only for the instant it proves:
 * the snapshot must be `exact`, closed at or before the instant, and either closed exactly then or record
 * that the next ledger closed after it. The next close time comes from provenance, which is not hashed:
 * it is the snapshot producer's statement, checkable against the ledger N+1 header.
 */
export function holdersSnapshotPositionSource(snapshot: unknown, expect: { ledger: LedgerId; asset: string }, opts: { schemaPath?: string } = {}): PositionSource & { snapshot: MappedSnapshot } {
  const mapped = positionsFromHoldersSnapshot(snapshot, expect, opts);
  if (mapped.reconciliation !== "exact") throw new SnapshotRejected("UNRECONCILED", `a record-date capture needs an exact snapshot, this one is ${mapped.reconciliation}`);
  const requested = (snapshot as ValidatedSnapshot).provenance?.requested;
  return {
    snapshot: mapped,
    async positionsAt(ledger, _cusip, at) {
      if (ledger !== mapped.ledger) throw new SnapshotRejected("NETWORK_MISMATCH", `snapshot is for ${mapped.ledger}, asked for ${ledger}`);
      const instant = Date.parse(at) / 1000;
      const closed = Date.parse(mapped.closedAt) / 1000;
      const next = requested?.nextLedgerClosedAtUnix;
      if (!(closed === instant || (closed < instant && next !== undefined && instant < next))) {
        throw new SnapshotRejected("WRONG_INSTANT", `snapshot closed ${mapped.closedAt} does not show it holds the state at ${at}; take it with --at ${at}`);
      }
      return mapped.positions;
    },
  };
}
