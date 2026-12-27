// SPDX-License-Identifier: Apache-2.0
// A reviewer signed the demo token's exact report on testnet. The visitor hides a failure and sees that the
// certificate no longer fits, and that a strict market refuses the token either way.
import { useState } from "react";
import { canonicalBytes, sha256Prefixed } from "@sik/canonical";
import record from "../../../fixtures/testnet/readiness-certificate.json";
import { differences, hideFailure } from "../../../packages/irk/src/certificate/compare.ts";
import { PACKS, type EvidencePack } from "../data.ts";
import type { CertificateAnswer } from "../live.ts";
import { Button, EmptyState, GateBadge, GateNotice, PageHeader, ProvenanceChip, Skeleton, StatTile, StatusTable } from "../ui/kit";

type State = { phase: "idle" } | { phase: "asking" } | { phase: "failed"; message: string; hide: boolean } | { phase: "answered"; answer: CertificateAnswer; problems: string[]; hidden: string | null; at: string };

const txUrl = (hash: string) => `https://stellar.expert/explorer/testnet/tx/${hash}`;
const REPORT = PACKS.demo!;

const hashOf = (pack: EvidencePack): string => {
  const { packHash: _own, ...body } = pack;
  return sha256Prefixed(canonicalBytes(body));
};

export function CertificateView() {
  const [state, setState] = useState<State>({ phase: "idle" });
  const ask = async (hide: boolean) => {
    setState({ phase: "asking" });
    try {
      const { askCertificate } = await import("../live.ts");
      const answer = await askCertificate(record);
      const shown = hide ? hideFailure(REPORT) : { pack: REPORT, line: null };
      setState({ phase: "answered", answer, problems: differences(shown.pack, hashOf(shown.pack), answer.certificate), hidden: shown.line, at: new Date().toISOString() });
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

      <div className="mt-6 grid gap-3 sm:grid-cols-3">
        <StatTile label="Passed" value={REPORT.summary.pass} />
        <StatTile label="Failed" value={REPORT.summary.fail} />
        <StatTile label="Not checked" value={REPORT.summary.notChecked} />
      </div>
      <p className="mt-2 text-sm text-ink-2">The demo token&apos;s own report, failures included.</p>

      <h2 className="mt-8 text-lg font-semibold tracking-tight text-ink">Try to get round it</h2>
      <div className="mt-3 flex flex-wrap gap-2">
        <Button variant="primary" onClick={() => void ask(true)} disabled={state.phase === "asking"}>
          Hide one failure
        </Button>
        <Button onClick={() => void ask(false)} disabled={state.phase === "asking"}>
          Check the real report
        </Button>
      </div>
      <div className="mt-4" aria-live="polite">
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
