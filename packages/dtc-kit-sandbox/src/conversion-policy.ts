// SPDX-License-Identifier: Apache-2.0
// Who may approve a sandbox conversion order, expressed as a maker-checker PolicyDoc and decided by
// maker-checker's policy engine. The people, the contract and the rule are fictional; DTC publishes no such
// policy.
import { NETWORK_PASSPHRASES, requirePolicyDoc } from "@sik/maker-checker/policy";
import type { PolicyDoc } from "@sik/maker-checker/policy";

/** Stand-in token contract the sandbox's mint and burn orders are evaluated against. Not deployed anywhere. */
export const SANDBOX_TOKEN_CONTRACT = "CDL5PV6X27L5PV6X27L5PV6X27L5PV6X27L5PV6X27L5PV6X27L5OZE2";

/** The default policy: ann proposes; ben or cho approves. Minting and burning only. */
export const SANDBOX_CONVERSION_POLICY: PolicyDoc = requirePolicyDoc(
  JSON.stringify({
    version: 1,
    id: "sandbox-conversions",
    name: "Sandbox conversion approvals (FICTIONAL)",
    network: { name: "testnet", passphrase: NETWORK_PASSPHRASES.testnet },
    validity: { notBefore: "2026-01-01T00:00:00Z", expiresAt: "2036-01-01T00:00:00Z" },
    principals: [
      { id: "ann", label: "Ann (FICTIONAL maker)", roles: ["maker"], attestation: ["host-asserted"] },
      { id: "ben", label: "Ben (FICTIONAL checker)", roles: ["checker"], attestation: ["host-asserted"] },
      { id: "cho", label: "Cho (FICTIONAL checker)", roles: ["checker"], attestation: ["host-asserted"] },
    ],
    separation: { makerCannotSign: true },
    requestTtlSeconds: 86400,
    authEntryTtlLedgers: 720,
    rules: [
      {
        id: "allow-conversions",
        effect: "allow",
        match: { targets: [{ contract: SANDBOX_TOKEN_CONTRACT, functions: [{ name: "burn", amountArg: 1 }, { name: "mint", amountArg: 1 }] }] },
        makers: ["ann"],
        approval: { checkers: { min: 1, from: ["ben", "cho"] } },
      },
    ],
  }),
);
