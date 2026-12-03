// SPDX-License-Identifier: Apache-2.0
// "Can these addresses receive it?" for the asset on screen. The list stays in this page: it is not stored
// and never goes into the link.
import { useRef, useState, type FormEvent } from "react";
import type { AssetReport } from "../../../packages/irk/src/asset/inspect.ts";
import type { ReceiveAnswer } from "../../../packages/irk/src/asset/receive.ts";
import type { Source } from "../../../packages/irk/src/asset/report.ts";
import { Button, Skeleton, StatusLabel } from "../ui/kit";

const WORD = {
  yes: { status: "pass", label: "Can receive" },
  no: { status: "fail", label: "Cannot receive" },
  unknown: { status: "skipped", label: "Not checked" },
} as const;

type State = { phase: "idle" } | { phase: "asking" } | { phase: "failed"; message: string } | { phase: "answered"; answers: ReceiveAnswer[] };

const summary = (answers: ReceiveAnswer[]): string => {
  const n = (a: ReceiveAnswer["answer"]) => answers.filter((x) => x.answer === a).length;
  return `${n("yes")} can receive, ${n("no")} cannot, ${n("unknown")} not checked`;
};

export interface Asked {
  wallets: ReceiveAnswer[];
  sources: Source[];
}

export function Wallets({ report, onAsked }: { report: AssetReport; onAsked: (asked: Asked | null) => void }) {
  const [text, setText] = useState("");
  const [state, setState] = useState<State>({ phase: "idle" });
  const latest = useRef(0);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    const turn = ++latest.current;
    setState({ phase: "asking" });
    onAsked(null);
    try {
      const [{ checkReceivers, parseAddresses }, { recorder }] = await Promise.all([import("../../../packages/irk/src/asset/receive.ts"), import("../../../packages/irk/src/asset/report.ts")]);
      // Answers about other people's accounts are not kept in a saved report, only their hashes.
      const asked = recorder(globalThis.fetch.bind(globalThis), false);
      const answers = await checkReceivers({ ...report.asset, network: report.network, contractStatus: report.contract.status, addresses: parseAddresses(text) }, asked.fetch);
      if (turn === latest.current) {
        setState({ phase: "answered", answers });
        onAsked({ wallets: answers, sources: asked.sources });
      }
    } catch (e) {
      if (turn === latest.current) setState({ phase: "failed", message: e instanceof Error ? e.message : String(e) });
    }
  };

  return (
    <section className="mt-6">
      <h2 className="mb-2 text-base font-semibold text-ink">Can these wallets receive it?</h2>
      <form onSubmit={submit} className="rounded-md border border-line bg-surface p-4">
        <label htmlFor="wallets" className="block text-sm font-medium text-ink">
          Wallet or contract addresses, one per line
        </label>
        <textarea id="wallets" value={text} onChange={(e) => setText(e.target.value)} rows={4} placeholder={"G...\nC..."} spellCheck={false} autoComplete="off" required className="mt-2 block w-full rounded-sm border border-line-strong bg-canvas px-2 py-1.5 font-mono text-xs text-ink" />
        <div className="mt-3 flex flex-wrap items-center gap-3">
          <Button type="submit" variant="primary" disabled={state.phase === "asking"}>
            {state.phase === "asking" ? "Checking" : "Check wallets"}
          </Button>
          <p className="min-w-[14rem] flex-1 text-xs text-ink-3">Addresses are looked up on the public Stellar network. This page does not store them or put them in the link.</p>
        </div>
      </form>

      <div className="mt-3" aria-live="polite">
        {state.phase === "asking" && <Skeleton className="h-24" />}
        {state.phase === "failed" && (
          <p role="alert" className="text-sm text-critical-ink">
            {state.message}
          </p>
        )}
        {state.phase === "answered" && (
          <div className="overflow-hidden rounded-md border border-line bg-surface">
            <p className="border-b border-line px-4 py-3 text-xs text-ink-3 tabular">{summary(state.answers)}</p>
            <ul role="list">
              {state.answers.map((a) => (
                <li key={a.address} className="grid grid-cols-1 gap-x-4 gap-y-1 border-b border-line px-4 py-3 last:border-b-0 md:grid-cols-[10rem_minmax(0,1fr)]">
                  <p className="text-sm">
                    <StatusLabel status={WORD[a.answer].status} label={WORD[a.answer].label} />
                  </p>
                  <div className="min-w-0">
                    <p className="break-all font-mono text-xs text-ink">{a.address}</p>
                    <p className="mt-0.5 break-words text-sm text-ink-2">{a.detail}</p>
                  </div>
                </li>
              ))}
            </ul>
          </div>
        )}
      </div>
    </section>
  );
}
