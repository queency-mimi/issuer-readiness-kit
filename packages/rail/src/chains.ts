// SPDX-License-Identifier: Apache-2.0
// Reads of burns from each chain, taken only from final state. A read returns the message bytes the
// source contract recorded, or null when that burn is not final or does not exist.
import { Address as StellarAddress, nativeToScVal, rpc, scValToNative, xdr } from "@stellar/stellar-sdk";
import { createPublicClient, http, parseAbi, type Address, type Hex } from "viem";
import { digest } from "./message.ts";

export const RAIL_ABI = parseAbi([
  "struct Vote { uint256 validator; bytes statement; bytes32 r; bytes32 s; }",
  "struct EventProof { Vote[] votes; bytes txSet; bytes[] headers; bytes results; uint256 resultIndex; bytes outcome; uint256 eventIndex; }",
  "struct Config { address[] signers; uint32 threshold; uint128 cap; uint64 window; }",
  "function burn(uint8 recipientKind, bytes32 recipient, uint128 amount) returns (uint64)",
  "function mint(bytes message, bytes[] signatures)",
  "function prove(bytes message, EventProof proof)",
  "function proven(uint64 nonce) view returns (bool)",
  "function unproven() view returns (uint128)",
  "function verifier() view returns (address)",
  "function setPeer(bytes32 network, bytes32 rail, bytes32 token)",
  "function pause()",
  "function proposeConfig(Config c)",
  "function applyConfig(Config c)",
  "function cancel()",
  "function delay() view returns (uint64)",
  "function unpause()",
  "function burned(uint64 nonce) view returns (bytes32 digest, uint64 blockNumber)",
  "function minted(uint64 nonce) view returns (bytes32)",
  "function nextNonce() view returns (uint64)",
  "function token() view returns (address)",
  "function available() view returns (uint256)",
  "function paused() view returns (bool)",
  "function config() view returns (Config)",
  "error IsPaused()",
  "error BadAmount()",
  "error BadRecipient()",
  "error UnknownNetwork()",
  "error PeerAlreadySet()",
  "error BadPeer()",
  "error BadMessage()",
  "error WrongDestination()",
  "error UntrustedSource()",
  "error WrongToken()",
  "error AlreadyMinted()",
  "error AlreadyProven()",
  "error TooMuchUnproven()",
  "error BadVotes()",
  "error BadTransactionSet()",
  "error BadHeader()",
  "error UnknownProtocol()",
  "error BadResults()",
  "error BadOutcome()",
  "error WrongEvent()",
  "error BadXdr()",
  "error BadSignatures()",
  "error CapExceeded()",
  "error BadConfig()",
  "error NothingPending()",
  "error TooEarly()",
  "error NotAllowed()",
  "error Frozen(address holder)",
  "event Burned(uint64 indexed nonce, address indexed from, bytes message)",
  "event Minted(uint64 indexed nonce, address indexed to, uint256 amount, bytes32 digest)",
  "event Proven(uint64 indexed nonce, bytes32 digest)",
  "event FalseMint(uint64 indexed nonce, bytes32 mintedDigest, bytes32 provenDigest)",
]);

export type ReadBurn = (nonce: bigint) => Promise<Hex | null>;

// Healthy providers answer in under a second. A hung request is dropped early so the signer can be asked again.
const TIMEOUT = 3_000;

/** Key of a persistent entry in contracts/rail: an enum variant and its fields. */
export function railKey(rail: string, variant: string, ...fields: xdr.ScVal[]): xdr.LedgerKey {
  return xdr.LedgerKey.contractData(
    new xdr.LedgerKeyContractData({
      contract: new StellarAddress(rail).toScAddress(),
      key: xdr.ScVal.scvVec([xdr.ScVal.scvSymbol(variant), ...fields]),
      durability: xdr.ContractDataDurability.persistent,
    }),
  );
}

export async function readRail(server: rpc.Server, key: xdr.LedgerKey): Promise<unknown> {
  const { entries } = await server.getLedgerEntries(key);
  const entry = entries[0];
  if (!entry) return null;
  if (entry.val.type !== "contractData") throw new Error("unexpected ledger entry");
  return scValToNative(entry.val.contractData.val);
}

/** A closed Stellar ledger is final, and RPC serves only closed ledgers. */
export function stellarBurns(url: string, passphrase: string, rail: string): ReadBurn {
  const server = new rpc.Server(url, { timeout: TIMEOUT });
  let checked = false;
  return async (nonce) => {
    if (!checked) {
      const network = await server.getNetwork();
      if (network.passphrase !== passphrase) throw new Error("Stellar RPC serves another network");
      checked = true;
    }
    const message = await readRail(server, railKey(rail, "Burned", nativeToScVal(nonce, { type: "u64" })));
    return message === null ? null : `0x${Buffer.from(message as Uint8Array).toString("hex")}`;
  };
}

/** Reads at the `finalized` block only, then finds the event in the block the contract recorded. */
export function evmBurns(url: string, chainId: number, rail: Address): ReadBurn {
  const client = createPublicClient({ transport: http(url, { timeout: TIMEOUT, retryCount: 0 }) });
  let checked = false;
  return async (nonce) => {
    if (!checked) {
      if ((await client.getChainId()) !== chainId) throw new Error("EVM RPC serves another chain");
      checked = true;
    }
    const [recorded, blockNumber] = await client.readContract({ address: rail, abi: RAIL_ABI, functionName: "burned", args: [nonce], blockTag: "finalized" });
    if (BigInt(recorded) === 0n) return null;
    const logs = await client.getContractEvents({ address: rail, abi: RAIL_ABI, eventName: "Burned", args: { nonce }, fromBlock: blockNumber, toBlock: blockNumber, strict: true });
    const message = logs[0]?.args.message;
    if (!message) return null;
    if (logs.length !== 1 || digest(message) !== recorded) throw new Error("the event and the contract record disagree");
    return message;
  };
}

