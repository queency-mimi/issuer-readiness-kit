// SPDX-License-Identifier: Apache-2.0
import { useRef, useState, type FormEvent } from "react";
import demo from "../../../fixtures/testnet/demo-token.json";
import type { LiveAnswer } from "../live.ts";
import { Button, EmptyState, GateBadge, PageHeader, ProvenanceChip, Skeleton, StatTile, StatusLabel } from "../ui/kit";

const ACCOUNTS = demo.accounts;
const EXAMPLES = [
  ["bob", "Verified holder"],
  ["carol", "Frozen holder"],
  ["mallory", "Never verified"],
] as const;

type State = { phase: "idle" } | { phase: "asking" } | { phase: "failed"; message: string } | { phase: "answered"; answer: LiveAnswer; address: string; at: string };

export function LiveView() {
  const [address, setAddress] = useState<string>(ACCOUNTS.bob.address);
  const [state, setState] = useState<State>({ phase: "idle" });
  const latest = useRef(0);

  const ask = async (destination: string) => {
    const turn = ++latest.current;
    setState({ phase: "asking" });
    try {
      // The Stellar SDK is large; it is only loaded when someone asks.
      const { askToken } = await import("../live.ts");
      const answer = await askToken({ token: demo.token.contractId, sender: ACCOUNTS.alice.address, destination });
      if (turn === latest.current) setState({ phase: "answered", answer, address: destination, at: new Date().toISOString() });
    } catch (e) {
      if (turn === latest.current) setState({ phase: "failed", message: e instanceof Error ? e.message : String(e) });
    }
  };
  const submit = (e: FormEvent) => {
    e.preventDefault();
    void ask(address.trim());
  };

  return (
    <>
      <PageHeader title="Live testnet" lede="Ask the demo token, right now, whether an address can receive it." meta={<GateBadge kind="testnet-only" description="Reads the testnet demo token. Nothing is signed or sent." />} />
      <form onSubmit={submit} className="rounded-md border border-line bg-surface p-4">
        <label htmlFor="address" className="block text-sm font-medium text-ink">
          Account or contract address
        </label>
        <div className="mt-2 flex flex-col gap-2 sm:flex-row">
          <input id="address" value={address} onChange={(e) => setAddress(e.target.value)} spellCheck={false} autoComplete="off" className="h-8 min-w-0 flex-1 rounded-sm border border-line-strong bg-canvas px-2 font-mono text-xs text-ink" />
          <Button type="submit" variant="primary" disabled={state.phase === "asking"}>
            {state.phase === "asking" ? "Asking" : "Check"}
          </Button>
        </div>
        <div className="mt-3 flex flex-wrap items-center gap-1.5">
          <span className="text-xs text-ink-3">Demo wallets:</span>
          {EXAMPLES.map(([role, label]) => (
            <Button
              key={role}
              variant="ghost"
              onClick={() => {
                setAddress(ACCOUNTS[role].address);
                void ask(ACCOUNTS[role].address);
              }}
            >
              {label}
            </Button>
          ))}
        </div>
      </form>

      <div className="mt-6" aria-live="polite">
        {state.phase === "idle" && <EmptyState title="Nothing asked yet">Enter an address or pick a demo wallet. The answer comes from a simulated transfer on testnet.</EmptyState>}
        {state.phase === "asking" && (
          <div className="grid gap-3 md:grid-cols-3">
            <Skeleton className="h-28" />
            <Skeleton className="h-28" />
            <Skeleton className="h-28" />
          </div>
        )}
        {state.phase === "failed" && (
          <EmptyState tone="error" title="No answer" detail={state.message} action={<Button onClick={() => void ask(address.trim())}>Retry</Button>}>
            The testnet read did not complete.
          </EmptyState>
        )}
        {state.phase === "answered" && (
          <>
            <div className="rounded-md border border-line bg-surface p-4">
              <p className="text-lg">
                <StatusLabel status={state.answer.canReceive ? "pass" : "fail"} label={state.answer.canReceive ? "Can receive" : "Cannot receive"} />
              </p>
              <p className="mt-1 break-words text-sm text-ink-2">{state.answer.reason}</p>
              <p className="mt-1 break-all font-mono text-xs text-ink-3">{state.address}</p>
              <div className="mt-3">
                <ProvenanceChip kind="live" ledger={state.answer.ledger} date={state.at} source="soroban-testnet.stellar.org" />
              </div>
            </div>
            <div className="mt-3 grid gap-3 md:grid-cols-3">
              <StatTile label="Balance" value={Number(state.answer.balance)} unit={demo.token.symbol} />
              <StatTile label="Frozen" value={state.answer.frozen ? "Yes" : "No"} />
              <StatTile label="Total supply" value={Number(state.answer.totalSupply)} unit={demo.token.symbol} />
            </div>
          </>
        )}
      </div>
    </>
  );
}
