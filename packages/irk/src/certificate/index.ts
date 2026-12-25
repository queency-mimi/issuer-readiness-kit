// SPDX-License-Identifier: Apache-2.0
// Readiness certificates on testnet: what the recorded deployment is, how to read a certificate, and
// how to send a listing request the network refuses.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { address, simulate, TESTNET_PASSPHRASE, TESTNET_RPC } from "@sik/demo-token/chain";
import { Address, Contract, Keypair, rpc, SorobanDataBuilder, TransactionBuilder, xdr } from "@stellar/stellar-sdk";
import { certificateFrom, REFUSALS, type Certificate, type CertificateRecord, type Deployed } from "./compare.ts";

export * from "./compare.ts";

export const RECORD_PATH = fileURLToPath(new URL("../../../../fixtures/testnet/readiness-certificate.json", import.meta.url));

export function readRecord(path: string = RECORD_PATH): CertificateRecord {
  const doc = JSON.parse(readFileSync(path, "utf8")) as CertificateRecord;
  if (doc.schema !== "sik.readiness-certificate-run/1" || doc.network !== "testnet") throw new Error(`${path}: not a testnet certificate record`);
  return doc;
}

/** `anyAccount` only has to exist; nothing is signed. */
export async function readCertificate(server: rpc.Server, anyAccount: string, contractId: string, reviewer: string, token: string): Promise<Certificate | null> {
  const r = await simulate(server, anyAccount, contractId, "get", address(reviewer), address(token));
  if (!r.ok) throw new Error(`get: ${r.error}`);
  if (!r.value) return null;
  return certificateFrom(r.value);
}

/** The contract error code in a failed transaction, from the RPC's JSON form, or null when it failed for something else. */
export function refusalCode(transactionJson: string): number | null {
  const code = /"contract":\s*(\d+)\b/.exec(transactionJson.replaceAll('\\"', '"'))?.[1];
  return code === undefined ? null : Number(code);
}

const contractKey = (contractId: string, key: xdr.ScVal) =>
  xdr.LedgerKey.contractData(new xdr.LedgerKeyContractData({ contract: new Address(contractId).toScAddress(), key, durability: xdr.ContractDataDurability.persistent }));
const code = (sha256: string) => xdr.LedgerKey.contractCode(new xdr.LedgerKeyContractCode({ hash: Buffer.from(sha256, "hex") }));

/**
 * Asks a market to list a token, expecting a refusal, and returns the failed transaction and the
 * reason. A refused call has no simulated footprint, so the entries it reads are named here.
 */
export async function submitRefusedListing(
  server: rpc.Server,
  sender: Keypair,
  on: { certificates: Deployed; market: Deployed; reviewer: string; token: string },
): Promise<{ hash: string; code: number }> {
  const instance = xdr.ScVal.scvLedgerKeyContractInstance();
  const data = new SorobanDataBuilder()
    .setFootprint(
      [
        contractKey(on.market.contractId, instance),
        code(on.market.wasmSha256),
        contractKey(on.certificates.contractId, instance),
        code(on.certificates.wasmSha256),
        contractKey(on.certificates.contractId, xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("Certificate"), address(on.reviewer), address(on.token)])),
      ],
      [contractKey(on.market.contractId, xdr.ScVal.scvVec([xdr.ScVal.scvSymbol("Listed"), address(on.token)]))],
    )
    .setResources(20_000_000, 60_000, 1_000)
    .setResourceFee(20_000_000n)
    .build();
  const tx = new TransactionBuilder(await server.getAccount(sender.publicKey()), { fee: "30000000", networkPassphrase: TESTNET_PASSPHRASE })
    .addOperation(new Contract(on.market.contractId).call("list", address(on.token)))
    .setSorobanData(data)
    .setTimeout(120)
    .build();
  tx.sign(sender);
  const sent = await server.sendTransaction(tx);
  if (sent.status === "ERROR") throw new Error("the network did not take the transaction");
  const done = await server.pollTransaction(sent.hash, { attempts: 40 });
  if (done.status !== "FAILED") throw new Error(`expected ${sent.hash} to be refused: ${done.status}`);
  const answer = await fetch(TESTNET_RPC, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "getTransaction", params: { hash: sent.hash, xdrFormat: "json" } }),
  });
  const why = refusalCode(await answer.text());
  if (why === null || !REFUSALS[why]) throw new Error(`${sent.hash} failed for another reason`);
  return { hash: sent.hash, code: why };
}
