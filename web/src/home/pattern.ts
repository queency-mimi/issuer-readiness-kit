// SPDX-License-Identifier: Apache-2.0
// The fine lines of the slip, drawn from a report's fingerprint. The same fingerprint always gives the same lines, so
// two halves drawn from the same report meet at the tear, and two drawn from different reports do not. It is a picture
// of the comparison, never the comparison itself: that is made on the full fingerprints.

export const SLIP = { width: 640, height: 132, tear: 224, lines: 13 } as const;

/** Eight numbers from 0 to 1, read from the first 16 bytes of the fingerprint. */
export function seedOf(hash: string): number[] {
  const hex = hash.replace(/^sha256:/, "");
  if (!/^[0-9a-f]{64}$/.test(hex)) throw new Error("not a SHA-256 fingerprint");
  return Array.from({ length: 8 }, (_, i) => parseInt(hex.slice(i * 4, i * 4 + 4), 16) / 0xffff);
}

const height = (s: readonly number[], line: number, x: number): number => {
  const t = x / SLIP.width;
  const across = line / (SLIP.lines - 1) - 0.5;
  const wave = (cycles: number, phase: number) => Math.sin(2 * Math.PI * (cycles * t + phase));
  // Bounded so that no line ever leaves the slip: 0.5 * 0.56 + 0.17 + 0.04 is under one half.
  const spread = 0.26 + 0.3 * wave(1.5 + 2 * s[0]!, s[1]!) * wave(0.5 + s[2]!, s[3]!);
  const drift = 0.17 * wave(1.5 + 2 * s[4]!, s[5]!) + 0.04 * wave(3 + 2 * s[6]!, s[7]! + line * 0.04);
  return SLIP.height * (0.5 + across * spread + drift);
};

/** One SVG path per line, for the part of the slip from `from` to `to`. */
export function linesOf(seed: readonly number[], from: number, to: number): string[] {
  const steps = Math.ceil((to - from) / 5);
  return Array.from({ length: SLIP.lines }, (_, line) =>
    Array.from({ length: steps + 1 }, (_, i) => {
      const x = from + ((to - from) * i) / steps;
      return `${i ? "L" : "M"}${x.toFixed(1)} ${height(seed, line, x).toFixed(1)}`;
    }).join(""),
  );
}
