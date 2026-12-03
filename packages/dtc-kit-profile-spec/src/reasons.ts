// SPDX-License-Identifier: Apache-2.0
// The kit's one list of DTC reason codes (browser-safe). dtc-kit's transfer pre-check and
// preflight-harness's wallet readiness evaluator both report from it.
//
// `rows` are chain-neutral requirement rows (profile dtc-generic); `stellarRows` exist only in
// dtc-stellar and describe the Stellar mechanism. A result is only as trusted as the weakest row
// behind it (G-DTCC), so a code says nothing DTCC has published unless its rows do.

export interface DtcReason {
  meaning: string;
  rows: readonly string[];
  stellarRows: readonly string[];
  /** Which evaluators can report the code. */
  checkedBy: readonly ("transfer-precheck" | "wallet-readiness")[];
}

const CONTROL = "wallet.control-state-semantics";
const TAXONOMY = "wallet.registration-status-taxonomy";
const HOURS = "operations.transfer-and-processing-hours";
const TWO_STEP = "distribution_control.registration-two-step";

export const DTC_REASONS = {
  DTC_DEST_NOT_REGISTERED: { meaning: "The destination is not a Registered Wallet", rows: ["token.transfer-only-to-registered-wallets"], stellarRows: [], checkedBy: ["transfer-precheck"] },
  DTC_DEST_FAILED_COMPLIANCE: { meaning: "The destination failed compliance screening", rows: [TAXONOMY], stellarRows: [], checkedBy: ["transfer-precheck"] },
  DTC_DEST_STATUS_NOT_COMPLETED: { meaning: "The destination's registration is not completed", rows: [TAXONOMY], stellarRows: [], checkedBy: ["transfer-precheck"] },
  DTC_SOURCE_RESTRICTED: { meaning: "A control state blocks transfers out of the source wallet", rows: [CONTROL], stellarRows: [], checkedBy: ["transfer-precheck"] },
  DTC_DEST_RESTRICTED: { meaning: "A control state blocks transfers into the destination wallet", rows: [CONTROL], stellarRows: ["authorities.chill-freeze-mechanism"], checkedBy: ["transfer-precheck", "wallet-readiness"] },
  DTC_AMOUNT_NOT_WHOLE_TOKENS: { meaning: "The amount is not a whole number of tokens", rows: ["token.whole-tokens-only"], stellarRows: ["token.whole-token-enforcement-stellar"], checkedBy: ["transfer-precheck", "wallet-readiness"] },
  DTC_CROSS_NETWORK_OUTSIDE_HOURS: { meaning: "A cross-network move outside the processing window", rows: [HOURS], stellarRows: [], checkedBy: ["transfer-precheck"] },
  DTC_CROSS_NETWORK_NO_BRIDGE: { meaning: "No burn/mint pair is operated for the destination network", rows: [HOURS], stellarRows: [], checkedBy: ["transfer-precheck"] },
  DTC_WALLET_UNFUNDED: { meaning: "The address does not exist on the ledger", rows: ["wallet.address-not-validated-by-dtc"], stellarRows: [], checkedBy: ["wallet-readiness"] },
  DTC_TRUSTLINE_NOT_CREATED: { meaning: "The wallet has not created the trustline", rows: [], stellarRows: [TWO_STEP], checkedBy: ["wallet-readiness"] },
  DTC_TRUSTLINE_NOT_AUTHORIZED: { meaning: "The trustline exists but is not authorised", rows: [], stellarRows: [TWO_STEP], checkedBy: ["wallet-readiness"] },
  DTC_ASSET_NOT_DISTRIBUTION_CONTROLLED: { meaning: "Nothing stops transfers to wallets that are not registered", rows: ["token.transfer-only-to-registered-wallets"], stellarRows: ["distribution_control.mechanism"], checkedBy: ["wallet-readiness"] },
  DTC_ASSET_NO_CLAWBACK: { meaning: "The asset cannot support a root override", rows: ["authorities.dtc-override-root-wallet"], stellarRows: ["authorities.force-transfer-mechanism"], checkedBy: ["wallet-readiness"] },
  DTC_WALLET_KIND_NOT_ESTABLISHED: { meaning: "Whether this kind of address can be registered is not established", rows: [], stellarRows: ["wallet.contract-address-registrable", "wallet.stellar-address-binding"], checkedBy: ["wallet-readiness"] },
  DTC_RESERVE_SHORT: { meaning: "Not enough XLM reserve to add the trustline", rows: [], stellarRows: ["network.fee-payer"], checkedBy: ["wallet-readiness"] },
  DTC_IDENTITY_NOT_VERIFIED: { meaning: "The token's identity verifier does not accept the wallet", rows: [], stellarRows: ["token.form"], checkedBy: ["wallet-readiness"] },
} as const satisfies Record<string, DtcReason>;

export type DtcReasonCode = keyof typeof DTC_REASONS;

/** The codes one evaluator can report. */
export type DtcReasonCodeFor<E extends DtcReason["checkedBy"][number]> = {
  [C in DtcReasonCode]: E extends (typeof DTC_REASONS)[C]["checkedBy"][number] ? C : never;
}[DtcReasonCode];
