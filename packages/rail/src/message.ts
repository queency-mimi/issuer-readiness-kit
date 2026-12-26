// SPDX-License-Identifier: Apache-2.0
// The one message both chains sign and check. Byte-identical to contracts/rail/src/message.rs and
// contracts/rail-evm/src/RailMessage.sol; all three are tested against fixtures/rail/vectors.json.
import { StrKey } from "@stellar/stellar-sdk";
import { getAddress, keccak256, type Address, type Hex } from "viem";

export const MESSAGE_LENGTH = 290;
export const KIND = { stellarAccount: 0, stellarContract: 1, evm: 2 } as const;

const TAG = "49524b4d"; // "IRKM"
const VERSION = 1n;

export interface Message {
  sourceNetwork: Hex;
  destNetwork: Hex;
  sourceRail: Hex;
  destRail: Hex;
  nonce: bigint;
  burnToken: Hex;
  mintToken: Hex;
  amount: bigint;
  senderKind: number;
  sender: Hex;
  recipientKind: number;
  recipient: Hex;
}

/** Name and width in bytes, in wire order, after the 8-byte tag and version. */
const FIELDS = [
  ["sourceNetwork", 32],
  ["destNetwork", 32],
  ["sourceRail", 32],
  ["destRail", 32],
  ["nonce", 8],
  ["burnToken", 32],
  ["mintToken", 32],
  ["amount", 16],
  ["senderKind", 1],
  ["sender", 32],
  ["recipientKind", 1],
  ["recipient", 32],
] as const;

function fixed(value: bigint, bytes: number, name: string): string {
  const hex = value.toString(16);
  if (value < 0n || hex.length > bytes * 2) throw new Error(`${name} does not fit in ${bytes} bytes`);
  return hex.padStart(bytes * 2, "0");
}

export function encode(m: Message): Hex {
  let out = TAG + fixed(VERSION, 4, "version");
  for (const [name, width] of FIELDS) {
    const v = m[name];
    if (typeof v === "string") {
      if (!/^0x[0-9a-f]{64}$/.test(v)) throw new Error(`${name} must be 32 lowercase hex bytes`);
      out += v.slice(2);
    } else {
      out += fixed(BigInt(v), width, name);
    }
  }
  return `0x${out}`;
}

export function decode(bytes: Hex): Message {
  if (!/^0x[0-9a-f]*$/.test(bytes) || bytes.length !== 2 + MESSAGE_LENGTH * 2) throw new Error("wrong message length or characters");
  if (bytes.slice(2, 18) !== TAG + fixed(VERSION, 4, "version")) throw new Error("wrong message tag or version");
  const m: Record<string, unknown> = {};
  let at = 18;
  for (const [name, width] of FIELDS) {
    const hex: Hex = `0x${bytes.slice(at, at + width * 2)}`;
    at += width * 2;
    m[name] = width === 32 ? hex : width === 1 ? Number(hex) : BigInt(hex);
  }
  return m as unknown as Message;
}

export const digest = (bytes: Hex): Hex => keccak256(bytes);

// --- addresses ---

const toHex = (b: Uint8Array): Hex => `0x${Buffer.from(b).toString("hex")}`;

/** Splits a G... or C... address into its kind and 32 raw bytes. */
export function stellarParts(address: string): { kind: number; raw: Hex } {
  if (StrKey.isValidEd25519PublicKey(address)) return { kind: KIND.stellarAccount, raw: toHex(StrKey.decodeEd25519PublicKey(address)) };
  if (StrKey.isValidContract(address)) return { kind: KIND.stellarContract, raw: toHex(StrKey.decodeContract(address)) };
  // An M... address carries a customer id the message has no room for; dropping it silently would lose a deposit.
  throw new Error(`not a Stellar account (G...) or contract (C...) address: ${address}`);
}

export const evmWord = (address: Address): Hex => `0x${getAddress(address).slice(2).toLowerCase().padStart(64, "0")}`;
export const chainWord = (chainId: number): Hex => `0x${fixed(BigInt(chainId), 32, "chain id")}`;

export function describeAddress(kind: number, raw: Hex): string {
  const bytes = Buffer.from(raw.slice(2), "hex");
  if (kind === KIND.stellarAccount) return StrKey.encodeEd25519PublicKey(bytes);
  if (kind === KIND.stellarContract) return StrKey.encodeContract(bytes);
  if (kind === KIND.evm && /^0x0{24}/.test(raw)) return getAddress(`0x${raw.slice(26)}`);
  throw new Error(`unknown address kind ${kind}`);
}
