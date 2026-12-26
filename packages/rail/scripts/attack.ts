// SPDX-License-Identifier: Apache-2.0
// Tries to steal from our own testnet deployment and shows what the Stellar contract answers. Each
// attempt is simulated against live state and nothing is submitted. The last one uses every signer key,
// as if all of them had been stolen. Needs one completed EVM-to-Stellar transfer (burn 0) to replay.
import { Contract, rpc, TransactionBuilder } from "@stellar/stellar-sdk";
import { testnetServer, TESTNET_PASSPHRASE } from "@sik/demo-token/chain";
import type { Hex } from "viem";
import { privateKeyToAccount } from "viem/accounts";
import { bytesVal, decode, digest, encode, signaturesVal, type Message } from "../src/index.ts";
import { keys, record, localSigners } from "./env.ts";

const d = record();
const k = keys();
const server = testnetServer();
const stolen = [k.evm.signer1, k.evm.signer2, k.evm.signer3].map((x) => privateKeyToAccount(x)).sort((a, b) => (a.address.toLowerCase() < b.address.toLowerCase() ? -1 : 1));
const real = (await localSigners(d).map((x) => x.signer)[0]!.attest("evm", 0n)).message;
const forged = (change: Partial<Message>): Hex => encode({ ...decode(real), nonce: 1_000_000n, ...change });

async function attempt(message: Hex, by: typeof stolen): Promise<string> {
  const signatures = await Promise.all(by.map((a) => a.sign({ hash: digest(message) })));
  const tx = new TransactionBuilder(await server.getAccount(d.accounts.alice), { fee: "100", networkPassphrase: TESTNET_PASSPHRASE })
    .addOperation(new Contract(d.stellar.rail).call("mint", bytesVal(message), signaturesVal(signatures)))
    .setTimeout(60)
    .build();
  const r = await server.simulateTransaction(tx);
  if (!rpc.Api.isSimulationError(r)) return "ACCEPTED";
  return `#${/Error\(Contract, #(\d+)\)/.exec(r.error)?.[1] ?? r.error.slice(0, 120)}`;
}

const two = stolen.slice(0, 2);
const cases: [string, string, string, Hex, typeof stolen][] = [
  ["mint a completed transfer a second time", "#11", "AlreadyMinted", real, two],
  ["approve with one signer", "#12", "BadSignatures", forged({}), stolen.slice(0, 1)],
  ["approve with the same signer twice", "#12", "BadSignatures", forged({}), [stolen[0]!, stolen[0]!]],
  ["claim the burn came from a copycat contract", "#9", "UntrustedSource", forged({ sourceRail: `0x${"00".repeat(12)}${"ee".repeat(20)}` }), two],
  ["steal all signer keys and mint more than ever left Stellar", "#14", "MoreThanLeft", forged({ amount: 9_000n * 10_000_000n }), two],
];
let failed = false;
for (const [what, code, name, message, by] of cases) {
  const got = await attempt(message, by);
  failed ||= got !== code;
  console.log(`${got === code ? "blocked" : "NOT AS EXPECTED"}  ${what}: ${got === code ? name : got}`);
}
// The control: a fully approved mint within the limit is accepted, so the refusals above mean something.
const control = await attempt(forged({ amount: 1n }), two);
failed ||= control !== "ACCEPTED";
console.log(`control  stolen keys, amount within what left Stellar: ${control} (this is the loss the design still allows, up to the cap)`);
process.exit(failed ? 1 : 0);
