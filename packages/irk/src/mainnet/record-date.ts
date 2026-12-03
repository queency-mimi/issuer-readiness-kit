// SPDX-License-Identifier: Apache-2.0
// What a mainnet record-date run may publish: status, coverage and hashes, never the holder list.

export interface RecordDateSummary {
  asset: string;
  network: string;
  ledgerSequence: number;
  closedAt: string;
  indexWindow: [number, number];
  status: string;
  /** Why the snapshot is not complete, as the snapshot itself says. Empty when `exact`. */
  reasons: string[];
  checks: { id: string; status: string }[];
  /** Holder entries the window happened to show. Only a holder count when `status` is `exact`. */
  entriesSeen: number;
  holdersHash: string;
  snapshotHash: string;
}

export function summarise(s: Record<string, any>): RecordDateSummary { // eslint-disable-line
  return {
    asset: s["asset"].canonical,
    network: s["network"].name,
    ledgerSequence: s["at"].ledgerSequence,
    closedAt: s["at"].closedAt,
    indexWindow: s["provenance"].replay.indexWindow,
    status: s["reconciliation"].status,
    reasons: [...new Set(Object.values(s["coverage"] as Record<string, { reason?: string }>).flatMap((c) => (c.reason ? [c.reason] : [])))],
    checks: s["reconciliation"].checks,
    entriesSeen: s["holders"].length,
    holdersHash: s["holdersHash"],
    snapshotHash: s["snapshotHash"],
  };
}
