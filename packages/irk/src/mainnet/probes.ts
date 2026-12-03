// SPDX-License-Identifier: Apache-2.0
// The token invariants that can be observed on a live asset without writing anything: each is a simulation
// of the asset's Stellar Asset Contract. The rest of sep41-core needs real transactions and is not checked.
import { Asset, Networks, StrKey } from "@stellar/stellar-sdk";
import type { MainnetTarget } from "./targets.ts";
import type { Simulate, Simulated } from "../asset/simulate.ts";

export type ProbeStatus = "pass" | "fail" | "not-checked";

export interface Probe {
  id: string;
  title: string;
  status: ProbeStatus;
  detail: string;
  ledger?: number;
}

const TITLES: Record<string, string> = {
  "IV-S41-04": "Insufficient balance fails atomically",
  "IV-S41-05": "Negative amounts rejected",
  "IV-S41-17": "Authorisation requirements",
  "IV-S41-18": "Unknown address has balance 0",
  "IV-S41-19": "Metadata is stable",
  "IV-S41-22": "Read-only functions are pure",
};

const NEEDS_A_WRITE: [string, string][] = [
  ["IV-S41-01", "Transfer conserves balances"],
  ["IV-S41-02", "Self-transfer neither mints nor burns"],
  ["IV-S41-03", "Balances never negative"],
  ["IV-S41-06", "Zero-amount operations change nothing"],
  ["IV-S41-07", "Approve overwrites"],
  ["IV-S41-08", "Allowance is a limit, not a reservation"],
  ["IV-S41-09", "transfer_from consumes allowance exactly"],
  ["IV-S41-10", "transfer_from checks allowance and balance atomically"],
  ["IV-S41-11", "Expired allowance reads as zero"],
  ["IV-S41-12", "Approve rejects past expiry unless amount is 0"],
  ["IV-S41-13", "Burn is exact"],
  ["IV-S41-14", "burn_from consumes allowance exactly"],
  ["IV-S41-15", "Mint is exact"],
  ["IV-S41-16", "Clawback is exact"],
  ["IV-S41-21", "Muxed destination credits the base address"],
];

type Probed = Pick<MainnetTarget, "code" | "issuer">;

export const sacId = (t: Probed, passphrase: string = Networks.PUBLIC): string => new Asset(t.code, t.issuer).contractId(passphrase);

/** The probes that can be answered by simulation alone; every other line needs a transaction or a supply. */
export const READ_ONLY_PROBES: readonly string[] = Object.keys(TITLES);

const randomContract = (): string => StrKey.encodeContract(crypto.getRandomValues(new Uint8Array(32)) as Parameters<typeof StrKey.encodeContract>[0]);

const say = (s: Simulated) => (s.error ? `refused: ${s.error}` : `succeeded, value ${String(s.value)}`);

/** `otherAccount` is any existing account that is not the issuer; it is only used as a simulation source. */
export async function probeSac(target: Probed, otherAccount: string, simulate: Simulate, passphrase: string = Networks.PUBLIC): Promise<Probe[]> {
  const token = sacId(target, passphrase);
  const [nobody, nobodyElse] = [randomContract(), randomContract()];
  const call = (fn: string, args: unknown[] = []) => simulate(token, fn, args, otherAccount);
  const probe = (id: string, ok: boolean, detail: string, ledger: number): Probe => ({ id, title: TITLES[id]!, status: ok ? "pass" : "fail", detail, ledger });

  const meta = async () => ({ name: await call("name"), symbol: await call("symbol"), decimals: await call("decimals") });
  const first = await meta();
  const unknown = await call("balance", [nobody]);
  const second = await meta();
  const values = (m: Awaited<ReturnType<typeof meta>>) => [m.name.value, m.symbol.value, m.decimals.value];
  const reads = [...Object.values(first), unknown, ...Object.values(second)];
  const negative = await call("transfer", [target.issuer, nobody, -1n]);
  const overdraw = await call("transfer", [nobody, nobodyElse, 1n]);
  const approve = await call("approve", [target.issuer, nobody, 0n, 0]);

  const expected = [`${target.code}:${target.issuer}`, target.code, 7];
  const done: Probe[] = [
    probe("IV-S41-19", JSON.stringify(values(first)) === JSON.stringify(expected) && JSON.stringify(values(second)) === JSON.stringify(expected), `name, symbol, decimals read twice: ${JSON.stringify(values(first))} then ${JSON.stringify(values(second))}`, second.decimals.ledger),
    probe("IV-S41-22", reads.every((r) => !r.error && r.writes === 0 && r.contractEvents === 0 && r.authorisers.length === 0), `${reads.length} reads: no writes, events or signatures`, second.decimals.ledger),
    probe("IV-S41-18", !unknown.error && unknown.value === 0n, `balance of a random contract address ${say(unknown)}`, unknown.ledger),
    // #8 NegativeAmountError; #10 BalanceError.
    probe("IV-S41-05", negative.contractErrorCode === 8, `transfer of -1 ${say(negative)}`, negative.ledger),
    // #11 BalanceDeauthorizedError: an auth_required asset refuses before it looks at the balance.
    overdraw.contractErrorCode === 11
      ? { id: "IV-S41-04", title: TITLES["IV-S41-04"]!, status: "not-checked", detail: "the sender was refused as unauthorised (#11) before any balance check", ledger: overdraw.ledger }
      : probe("IV-S41-04", overdraw.contractErrorCode === 10, `transfer of 1 from an address holding nothing ${say(overdraw)}`, overdraw.ledger),
    probe("IV-S41-17", !approve.error && approve.authorisers.length === 1 && approve.authorisers[0] === target.issuer, approve.error ? say(approve) : `approve needs a signature from: ${approve.authorisers.join(", ") || "nobody"}`, approve.ledger),
  ];
  const skipped: Probe[] = [
    ...NEEDS_A_WRITE.map(([id, title]): Probe => ({ id, title, status: "not-checked", detail: "needs a transaction; mainnet is read-only" })),
    { id: "IV-S41-20", title: "Supply equals sum of balances", status: "not-checked", detail: "a Stellar Asset Contract has no total supply; see the record-date result" },
  ];
  return [...done, ...skipped].sort((a, b) => a.id.localeCompare(b.id));
}
