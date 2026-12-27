// SPDX-License-Identifier: Apache-2.0
// A reviewer signed the demo token's exact report on testnet. The visitor hides a failure and sees that the
// certificate no longer fits, and that a strict market refuses the token either way.
import { useState } from "react";
import { differences } from "../../../packages/irk/src/certificate/compare.ts";
import { RECORD as record, SIGNED, edited, honest } from "../home/report.ts";
import { Slip } from "../home/Slip.tsx";
import type { CertificateAnswer } from "../live.ts";
import { Button, EmptyState, GateBadge, GateNotice, PageHeader, ProvenanceChip, Skeleton, StatusTable } from "../ui/kit";

type State = { phase: "idle" } | { phase: "asking" } | { phase: "failed"; message: string; hide: boolean } | { phase: "answered"; answer: CertificateAnswer; problems: string[]; hidden: string | null; at: string };

const txUrl = (hash: string) => `https://stellar.expert/explorer/testnet/tx/${hash}`;

export function CertificateView() {
  const [state, setState] = useState<State>({ phase: "idle" });
  const [shown, setShown] = useState(honest);
  const ask = async (hide: boolean) => {
    setShown(hide ? edited() : honest());
    setState({ phase: "asking" });
    try {
      const { askCertificate } = await import("../live.ts");
      const answer = await askCertificate(record);
      const report = hide ? edited() : honest();
      setState({ phase: "answered", answer, problems: differences(report.pack, report.hash, answer.certificate), hidden: report.hidden, at: new Date().toISOString() });
    } catch (e) {
      setState({ phase: "failed", message: e instanceof Error ? e.message : String(e), hide });
    }
  };

  return (
    <>
      <PageHeader
        title="No signed report, no listing"
        lede="A reviewer puts their name to one exact report, until a date. A market can then turn away any token without one."
        meta={<GateBadge kind="testnet-only" description="Reads testnet. Nothing is signed or sent." />}
      />
      <GateNotice title="The reviewer here is this project">
        <p>No outside reviewer has signed a certificate yet. A certificate shows who signed which report. It is not an audit, and it does not show that the report is right.</p>
      </GateNotice>

      <div className="mt-10 grid items-center gap-x-14 gap-y-8 lg:grid-cols-[minmax(0,7fr)_minmax(0,5fr)]">
        <Slip pack={shown.pack} hash={shown.hash} signed={SIGNED} matches={shown.problems.length === 0} />
        <div>
          <h2 className="text-xl font-semibold tracking-tight text-ink">Try to get past it</h2>
          <p className="mt-2 text-sm text-ink-2">This is our demo token&apos;s own report, failures included. The lines are drawn from each half&apos;s fingerprint, so they only meet when the report is the one that was signed.</p>
          <div className="mt-5 flex flex-wrap gap-2">
            <Button variant="primary" className="h-10 px-4" onClick={() => void ask(true)} disabled={state.phase === "asking"}>
              Hide one failure
            </Button>
            <Button className="h-10 px-4" onClick={() => void ask(false)} disabled={state.phase === "asking"}>
              Check the real report
            </Button>
          </div>
        </div>
      </div>
      <div className="mt-8" aria-live="polite">
        {state.phase === "idle" && <EmptyState title="Nothing checked yet">Your browser compares the report with the certificate on testnet, then asks two demo markets.</EmptyState>}
        {state.phase === "asking" && <Skeleton className="h-36" />}
        {state.phase === "failed" && (
          <EmptyState tone="error" title="No answer" detail={state.message} action={<Button onClick={() => void ask(state.hide)}>Retry</Button>}>
            The testnet read did not complete.
          </EmptyState>
        )}
        {state.phase === "answered" && (
          <>
            <StatusTable
              rows={[
                {
                  id: "report",
                  name: state.hidden ? `The report with failure ${state.hidden} hidden` : "The real report",
                  status: state.problems.length ? "fail" : "pass",
                  detail: state.problems.length ? `Does not match the certificate: ${state.problems.join("; ")}.` : "Exactly what the reviewer signed.",
                },
                {
                  id: "strict",
                  name: "A market that accepts no failures",
                  status: state.answer.strictMarket ? "fail" : "pass",
                  detail: state.answer.strictMarket ? `Refuses the token: ${state.answer.strictMarket}.` : "Accepts the token.",
                },
                {
                  id: "test",
                  name: `A test market that accepts ${record.testMarket.maxFailed} known failures`,
                  status: state.answer.testMarket ? "fail" : "pass",
                  detail: state.answer.testMarket ? `Refuses the token: ${state.answer.testMarket}.` : `Accepts the token until ${state.answer.certificate.expiresAt.toISOString().slice(0, 10)}.`,
                },
              ]}
            />
            <div className="mt-3">
              <ProvenanceChip kind="live" ledger={state.answer.ledger} date={state.at} source="soroban-testnet.stellar.org" />
            </div>
          </>
        )}
      </div>

      <h2 className="mt-8 text-lg font-semibold tracking-tight text-ink">The recorded run</h2>
      <ol className="mt-3 divide-y divide-line border-y border-line">
        {record.steps.map((s) => (
          <li key={s.hash} className="flex items-baseline justify-between gap-4 py-2.5 text-sm">
            <span className="min-w-0">
              <span className="block text-ink">{s.title}</span>
              <span className="block text-ink-2">{s.result}</span>
            </span>
            <a href={txUrl(s.hash)} target="_blank" rel="noreferrer" className="shrink-0 font-mono text-xs text-accent underline-offset-2 hover:underline">
              {s.hash.slice(0, 8)}
            </a>
          </li>
        ))}
      </ol>
      <p className="mt-3 text-sm text-ink-2">
        Run the same checks yourself with <code className="font-mono text-xs">pnpm demo:certificate</code>.
      </p>
    </>
  );
}
