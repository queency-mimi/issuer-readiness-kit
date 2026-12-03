// SPDX-License-Identifier: Apache-2.0
import type { ResolvedProfile } from "@sik/dtc-kit-profile-spec/pure";
import { DTC_REASONS } from "@sik/dtc-kit-profile-spec/reasons";
import type { DtcReason } from "@sik/dtc-kit-profile-spec/reasons";
import type { DtcReasonCodeFor } from "@sik/dtc-kit-profile-spec/reasons";
import { CONTROL_ROW, REGISTERED_ONLY_ROW, TAXONOMY_ROW, isControlState, restrictionFor } from "./control-state.ts";
import { parseHhMm, zonedParts } from "./time.ts";
import { rowValue, trustLabel } from "./trust.ts";
import type { IsoInstant, LedgerId, Tokens, TrustLabel } from "./types.ts";
import type { WalletRecord } from "./wallet-registration.ts";

const HOURS_ROW = "operations.transfer-and-processing-hours";
const WHOLE_ROW = "token.whole-tokens-only";

export type PrecheckReason = DtcReasonCodeFor<"transfer-precheck">;

/**
 * The pre-check's codes from the kit's shared list, with their chain-neutral rows. Rows are data: if DTCC
 * publishes a different rule the row changes, the code does not. `rows` decides the trust label of any
 * result using the code.
 */
export const PRECHECK_REASONS = Object.fromEntries(
  (Object.entries(DTC_REASONS) as [string, DtcReason][])
    .filter(([, r]) => r.checkedBy.includes("transfer-precheck"))
    .map(([code, r]) => [code, { rows: r.rows }]),
) as Record<PrecheckReason, { rows: readonly string[] }>;

export interface TransferIntent {
  from: WalletRecord;
  /** `undefined` means the destination address is not in the registry at all. */
  to: WalletRecord | undefined;
  /** Destination ledger when it differs from the source ledger (cross-network burn/mint). */
  toLedger?: LedgerId;
  /** Whole tokens. A non-integer is unrepresentable, so fractional input arrives via `rawQuantity`. */
  tokens: Tokens;
  /** Original text from the caller, to detect "1.5" before it is coerced. */
  rawQuantity?: string;
  at: IsoInstant;
}

export interface PrecheckOptions {
  /** Ledgers DTC operates a burn/mint pair between. Without it DTC_CROSS_NETWORK_NO_BRIDGE is not evaluated. */
  dtcLedgers?: readonly LedgerId[];
}

export interface PrecheckResult {
  allowed: boolean;
  reasons: PrecheckReason[];
  trust: TrustLabel;
}

/** True when a decimal string has a non-zero fractional part ("1.5" yes, "1.0" and "2" no). */
export function isFractional(raw: string): boolean {
  const m = /^\s*\d*\.(\d+)\s*$/.exec(raw);
  return m !== null && /[1-9]/.test(m[1] ?? "");
}

interface Window {
  timezone: string;
  days: string[];
  start: string;
  end: string;
}

/** Inside the processing window of row operations.transfer-and-processing-hours? Unknown row -> false. */
export function insideProcessingWindow(at: IsoInstant, profile: ResolvedProfile): boolean {
  const w = rowValue<{ processingWindow?: Window }>(profile, HOURS_ROW)?.processingWindow;
  if (!w) return false;
  const p = zonedParts(Date.parse(at), w.timezone);
  if (!w.days.includes(p.weekday)) return false;
  const minutes = p.hour * 60 + p.minute;
  const s = parseHhMm(w.start);
  const e = parseHhMm(w.end);
  return minutes >= s.hour * 60 + s.minute && minutes < e.hour * 60 + e.minute;
}

/**
 * Chain-neutral transfer pre-check: would DTC's rules (as modelled in the profile) let this transfer happen?
 * Returns EVERY reason that applies, in SPEC 2.2 order; `trust` is the weakest status over the rows of the
 * reasons that fired, or over every row consulted when the transfer is allowed. (DTC-005)
 */
export function precheckTransfer(intent: TransferIntent, profile: ResolvedProfile, opts: PrecheckOptions = {}): PrecheckResult {
  const reasons: PrecheckReason[] = [];
  const consulted = new Set<string>([REGISTERED_ONLY_ROW, TAXONOMY_ROW, CONTROL_ROW]);
  const { from, to } = intent;
  if (!to) {
    reasons.push("DTC_DEST_NOT_REGISTERED");
  } else if (to.status === "Failed Compliance") {
    reasons.push("DTC_DEST_FAILED_COMPLIANCE");
  } else if (to.status === "Processing" || to.status === "Failed") {
    reasons.push("DTC_DEST_STATUS_NOT_COMPLETED");
  }
  if (restrictionFor(from.status, profile).blocksOutbound) reasons.push("DTC_SOURCE_RESTRICTED");
  if (to && isControlState(to.status) && restrictionFor(to.status, profile).blocksInbound) reasons.push("DTC_DEST_RESTRICTED");
  if (intent.rawQuantity !== undefined) {
    consulted.add(WHOLE_ROW);
    if (isFractional(intent.rawQuantity)) reasons.push("DTC_AMOUNT_NOT_WHOLE_TOKENS");
  }
  if (intent.toLedger !== undefined && intent.toLedger !== from.ledger) {
    consulted.add(HOURS_ROW);
    if (!insideProcessingWindow(intent.at, profile)) reasons.push("DTC_CROSS_NETWORK_OUTSIDE_HOURS");
    if (opts.dtcLedgers && !opts.dtcLedgers.includes(intent.toLedger)) reasons.push("DTC_CROSS_NETWORK_NO_BRIDGE");
  }
  const rows = reasons.length > 0 ? reasons.flatMap((r) => [...PRECHECK_REASONS[r].rows]) : [...consulted];
  return { allowed: reasons.length === 0, reasons, trust: trustLabel(profile, rows) };
}
