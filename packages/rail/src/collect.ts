// SPDX-License-Identifier: Apache-2.0
// Gathers signatures until there are enough. This code is trusted with nothing: a wrong signature or
// message only makes the mint fail on-chain. It still checks them, to fail early and say why.
import { recoverAddress, type Address, type Hex } from "viem";
import type { Side } from "./deployment.ts";
import { digest } from "./message.ts";
import type { Attestation } from "./signer.ts";

export type Ask = (source: Side, nonce: bigint) => Promise<Attestation | null>;

/** Asks a signer service. `null` means "not yet"; a refusal throws. */
export function httpSigner(base: string): Ask {
  return async (source, nonce) => {
    const r = await fetch(`${base}/attest/${source}/${nonce}`, { signal: AbortSignal.timeout(15_000) });
    if (r.status === 425) return null;
    const body = (await r.json()) as Attestation & { error?: string };
    if (!r.ok) throw new Error(`${base}: ${body.error ?? r.status}`);
    return body;
  };
}

export interface Approved {
  message: Hex;
  /** Exactly `threshold` signatures, ordered by signer address as both contracts require. */
  signatures: Hex[];
  signers: Address[];
}

export interface CollectOptions {
  signers: readonly Address[];
  threshold: number;
  timeoutMs?: number;
  pollMs?: number;
}

/** Each signer is polled on its own, so one that hangs never delays the ones that have already answered. */
export async function collect(asks: readonly Ask[], source: Side, nonce: bigint, o: CollectOptions): Promise<Approved> {
  const known = new Set(o.signers.map((s) => s.toLowerCase()));
  const votes = new Map<Hex, Map<string, Hex>>();
  const problems = new Map<number, string>();
  let open = true;

  return new Promise<Approved>((resolve, reject) => {
    const finish = (settle: () => void) => {
      if (!open) return;
      open = false;
      clearTimeout(timer);
      settle();
    };
    const timer = setTimeout(() => {
      const why = [...problems.values()].join("; ") || "the burn is not final yet";
      finish(() => reject(new Error(`not enough signatures for ${source} burn ${nonce}: ${why}`)));
    }, o.timeoutMs ?? 120_000);

    asks.forEach(async (ask, i) => {
      while (open) {
        try {
          const a = await ask(source, nonce);
          if (a) {
            const signer = (await recoverAddress({ hash: digest(a.message), signature: a.signature })).toLowerCase();
            if (!known.has(signer)) throw new Error(`signature by ${signer}, which is not a signer of this rail`);
            const sigs = (votes.get(a.message) ?? new Map<string, Hex>()).set(signer, a.signature);
            votes.set(a.message, sigs);
            if (sigs.size >= o.threshold) {
              const chosen = [...sigs].sort(([x], [y]) => (x < y ? -1 : 1)).slice(0, o.threshold);
              finish(() => resolve({ message: a.message, signatures: chosen.map(([, s]) => s), signers: chosen.map(([x]) => x as Address) }));
            }
            return;
          }
          problems.delete(i);
        } catch (e) {
          problems.set(i, (e as Error).message);
        }
        await new Promise((r) => setTimeout(r, o.pollMs ?? 500));
      }
    });
  });
}
