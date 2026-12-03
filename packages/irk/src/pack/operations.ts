// SPDX-License-Identifier: Apache-2.0
// The OpenZeppelin SEP-57 entry points that act on holders or the whole token without a holder asking.

export const ADMIN_FUNCTIONS: readonly string[] = ["mint", "burn", "forced_transfer", "recover_balance", "set_address_frozen", "freeze_partial_tokens", "unfreeze_partial_tokens", "pause", "unpause"];

export interface TokenOperations {
  schema: "sik.token-operations/1";
  network: "testnet";
  token: string;
  rpcUrl: string;
  fromLedger: number;
  toLedger: number;
  transactionsWithEvents: number;
  capturedAt: string;
  operations: { hash: string; ledger: number; function: string }[];
}
