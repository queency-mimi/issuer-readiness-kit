// SPDX-License-Identifier: Apache-2.0
// The counterfoil. The stub is what a reviewer signed on testnet; the slip is the report someone shows you. The lines
// on each half come from that half's own fingerprint, so an edited report stops meeting its stub.
import { useEffect, useMemo, useRef, useState } from "react";
import type { EvidencePack } from "../data.ts";
import { SLIP, linesOf, seedOf } from "./pattern.ts";

/** Eases the drawn lines to a new fingerprint. */
function useSeed(hash: string): readonly number[] {
  const target = useMemo(() => seedOf(hash), [hash]);
  const [seed, setSeed] = useState(target);
  const shown = useRef(target);
  useEffect(() => {
    const from = shown.current;
    if (from === target) return;
    const show = (next: number[]) => setSeed((shown.current = next));
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return show(target);
    const began = performance.now();
    let frame = requestAnimationFrame(function draw(now) {
      const t = Math.min(1, Math.max(0, now - began) / 520);
      const k = 1 - (1 - t) ** 3;
      show(t === 1 ? target : target.map((v, i) => from[i]! + (v - from[i]!) * k));
      if (t < 1) frame = requestAnimationFrame(draw);
    });
    return () => cancelAnimationFrame(frame);
  }, [target]);
  return seed;
}

function Lines({ hash, from, to }: { hash: string; from: number; to: number }) {
  const seed = useSeed(hash);
  return (
    <svg aria-hidden viewBox={`${from} 0 ${to - from} ${SLIP.height}`} preserveAspectRatio="none" className="block h-24 w-full text-accent sm:h-[132px]">
      {linesOf(seed, from, to).map((d, i) => (
        <path key={i} d={d} fill="none" stroke="currentColor" strokeWidth={1.25} strokeOpacity={0.75} vectorEffect="non-scaling-stroke" />
      ))}
    </svg>
  );
}

const short = (hash: string) => hash.replace(/^sha256:/, "").slice(0, 8);

export interface Signed {
  hash: string;
  failed: number;
  notChecked: number;
}

export function Slip({ pack, hash, signed, matches }: { pack: EvidencePack; hash: string; signed: Signed; matches: boolean }) {
  const part = "min-w-0 bg-surface pb-4 pt-4 transition-transform duration-[320ms] ease-settle sm:pb-5 sm:pt-5";
  return (
    <div className="slip-pair grid" style={{ gridTemplateColumns: `${SLIP.tear}fr ${SLIP.width - SLIP.tear}fr` }}>
      <section aria-label="The stub: what the reviewer signed" className={`${part} slip-stub rounded-l-lg ${matches ? "" : "-translate-x-1 -rotate-1"}`}>
        <h3 className="px-4 text-sm font-semibold text-ink sm:px-5">
          Signed<span className="hidden sm:inline"> on Stellar</span>
        </h3>
        <p className="px-4 font-mono text-xs text-ink-3 sm:px-5">{short(signed.hash)}</p>
        <div className="my-3 sm:my-4">
          <Lines hash={signed.hash} from={0} to={SLIP.tear} />
        </div>
        <p className="px-4 text-sm text-ink-2 tabular sm:px-5">
          <span className="block font-semibold text-ink">{signed.failed} failed</span>
          {signed.notChecked} not checked
        </p>
      </section>
      <section aria-label="The slip: the report you are shown" className={`${part} slip-body rounded-r-lg ${matches ? "" : "translate-x-2 translate-y-1.5 rotate-1"}`}>
        <h3 className="truncate px-4 text-sm font-semibold text-ink sm:px-6">Readiness report</h3>
        <p className="px-4 font-mono text-xs text-ink-3 sm:px-6">{short(hash)}</p>
        <div className="my-3 sm:my-4">
          <Lines hash={hash} from={SLIP.tear} to={SLIP.width} />
        </div>
        <p className="flex flex-wrap gap-x-6 px-4 text-sm text-ink-2 tabular sm:px-6">
          <span>
            <span className={`block font-semibold ${matches ? "text-ink" : "text-critical-ink"}`}>{pack.summary.fail} failed</span>
            {pack.summary.notChecked} not checked
          </span>
          <span className="hidden sm:block">
            <span className="block font-semibold text-ink">{pack.summary.pass} passed</span>
            Demo token, testnet
          </span>
        </p>
      </section>
    </div>
  );
}
