// SPDX-License-Identifier: Apache-2.0
// Paste any classic asset: who its issuer says they are and what they can do to holders. Reads public data
// from the browser. Nothing is signed, sent or stored.
import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import type { Details } from "../../../packages/irk/src/asset/details.ts";
import type { Answer, AssetReport, Network, Power } from "../../../packages/irk/src/asset/inspect.ts";
import { keysDetail, keysWord } from "../../../packages/irk/src/asset/report.ts";
import type { Source } from "../../../packages/irk/src/asset/report.ts";
import { href } from "../route.ts";
import { Button, EmptyState, PageHeader, ProvenanceChip, Skeleton, StatusLabel } from "../ui/kit";
import { DetailPanels } from "./Details.tsx";
import { Feedback } from "./Feedback.tsx";
import { Panel, Row } from "./panel.tsx";
import { Save } from "./Save.tsx";
import { Wallets, type Asked } from "./Wallets.tsx";

// A third party's asset, offered only so the page can be tried. No affiliation.
const EXAMPLE = "USDY:GAJMPX5NBOG6TQFPQGRABJEEB2YE7RFRLUKJDZAZGAD5GFX4J7TADAZ6";

/** One reading, with the fetch that keeps adding to what was read. */
interface Reading {
  report: AssetReport;
  fetch: typeof fetch;
  sources: Source[];
}

type State = { phase: "idle" } | { phase: "asking" } | { phase: "failed"; message: string } | ({ phase: "answered" } & Reading);

const WORD: Record<Answer, string> = { yes: "Yes", no: "No", unknown: "Unknown" };

const IDENTITY = {
  pass: { status: "pass", label: "Website agrees" },
  fail: { status: "fail", label: "Website does not list it" },
  "not-checked": { status: "skipped", label: "Not checked" },
} as const;

function Report({ reading }: { reading: Reading }) {
  const { report } = reading;
  const [details, setDetails] = useState<Details | null>(null);
  const [asked, setAsked] = useState<Asked | null>(null);
  useEffect(() => {
    let current = true;
    void import("../../../packages/irk/src/asset/details.ts")
      .then(({ readDetails }) => readDetails(report, reading.fetch))
      .then((d) => {
        if (current) setDetails(d);
      })
      .catch(() => {
        if (current) setDetails({ holders: null, behaviour: { status: "not-checked", reason: "This part of the reading did not complete. Check the asset again.", probes: [], notRead: 16 } });
      });
    return () => {
      current = false;
    };
  }, [report, reading]);
  const identity = IDENTITY[report.identity.result];
  return (
    <>
      <h2 className="text-xl font-semibold tracking-tight text-ink">
        {report.asset.code} <span className="text-base font-normal text-ink-3">on {report.network}</span>
      </h2>
      <p className="mt-1 break-all font-mono text-xs text-ink-3">{report.asset.issuer}</p>
      <div className="mt-3">
        <ProvenanceChip kind="live" ledger={report.ledger} date={report.readAt} source="public Stellar endpoints" />
      </div>

      <Panel title="Who the issuer says they are">
        <div className="px-4 py-3">
          <p className="text-sm">
            <StatusLabel status={identity.status} label={identity.label} />
          </p>
          <p className="mt-1 break-words text-sm text-ink-2">{report.identity.detail}</p>
        </div>
      </Panel>

      <Panel title="What the issuer can do">
        <ul role="list">
          {report.powers.map((p: Power) => (
            <Row key={p.id} word={p.label ?? WORD[p.answer]} title={p.question} detail={p.detail} />
          ))}
        </ul>
      </Panel>

      <Panel title="How many keys it takes">
        <ul role="list">
          {report.levels.map((l) => (
            <Row key={l.level} word={keysWord(l)} title={l.allows} detail={keysDetail(l, report.keys)} />
          ))}
        </ul>
      </Panel>

      {report.contract.status === "other" && (
        <Panel title="Someone else can also act">
          <p className="px-4 py-3 text-sm text-ink-2">
            The contract form of this asset is administered by <span className="break-all font-mono text-xs">{report.contract.admin}</span>, not by the issuer account. What that party can do depends on its own keys or code, which this page does not examine.
          </p>
        </Panel>
      )}
      {report.contract.status === "unknown" && <p className="mt-4 text-sm text-ink-2">The contract form of this asset could not be read, so another administrator cannot be ruled out.</p>}

      <DetailPanels details={details} />
      <Wallets report={report} onAsked={setAsked} />
      <Save body={details ? { asset: report, ...details, wallets: asked?.wallets ?? null, sources: [...reading.sources, ...(asked?.sources ?? [])] } : null} />

      <p className="mt-6 text-sm text-ink-3">
        An observation from public data, with no affiliation, endorsement or certification. Not checked here: how particular wallet apps behave, behaviour that needs a transaction, holders at a past date, whether past actions were approved, and any DTC-shaped requirement.
      </p>
    </>
  );
}

export function CheckView({ network, asset }: { network: Network; asset?: string }) {
  const [text, setText] = useState(asset ?? "");
  const [chosen, setChosen] = useState<Network>(network);
  const [state, setState] = useState<State>({ phase: "idle" });
  const latest = useRef(0);

  const run = useCallback(async (input: string, on: Network) => {
    const turn = ++latest.current;
    setState({ phase: "asking" });
    try {
      // The Stellar SDK is large; it is only loaded when someone asks.
      const [{ inspectAsset, parseAsset }, { recorder }] = await Promise.all([import("../../../packages/irk/src/asset/inspect.ts"), import("../../../packages/irk/src/asset/report.ts")]);
      const kept = recorder(globalThis.fetch.bind(globalThis));
      const report = await inspectAsset({ ...parseAsset(input), network: on }, kept.fetch);
      if (turn === latest.current) setState({ phase: "answered", report, fetch: kept.fetch, sources: kept.sources });
    } catch (e) {
      // A browser reports a failed connection as a TypeError with an unhelpful message.
      const message = e instanceof TypeError ? "The network could not be reached. Check your connection and try again." : e instanceof Error ? e.message : String(e);
      if (turn === latest.current) setState({ phase: "failed", message });
    }
  }, []);

  // A link to a checked asset runs the check when opened.
  useEffect(() => {
    setText(asset ?? "");
    setChosen(network);
    if (asset) void run(asset, network);
    else {
      latest.current++;
      setState({ phase: "idle" });
    }
  }, [asset, network, run]);

  const submit = (e: FormEvent) => {
    e.preventDefault();
    const target = href({ token: "", view: "check", network: chosen, asset: text.trim() });
    // The same link again changes nothing, so ask directly.
    if (location.hash === target) void run(text.trim(), chosen);
    else location.hash = target;
  };

  return (
    <>
      <PageHeader title="Check your token" lede="See your stablecoin or asset as a holder or an auditor would, from public data." />
      <p className="mb-4 max-w-[70ch] text-sm text-ink-2">
        New: a reviewer can sign a report, and a market can turn away a token without one.{" "}
        <a href="#/demo/certificate" className="text-accent underline-offset-2 hover:underline">
          See it refuse a token on testnet
        </a>
        .
      </p>
      <form onSubmit={submit} className="rounded-md border border-line bg-surface p-5">
        <label htmlFor="asset" className="block text-sm font-medium text-ink">
          Asset code and issuer address
        </label>
        <div className="mt-2 flex flex-col gap-2 sm:flex-row">
          <input id="asset" value={text} onChange={(e) => setText(e.target.value)} placeholder="CODE:ISSUER" spellCheck={false} autoComplete="off" required className="h-11 min-w-0 rounded-sm border border-line-strong bg-canvas px-3 font-mono text-sm text-ink sm:flex-1" />
          <select aria-label="Network" value={chosen} onChange={(e) => setChosen(e.target.value as Network)} className="h-11 rounded-sm border border-line-strong bg-surface px-3 text-sm text-ink">
            <option value="mainnet">Mainnet</option>
            <option value="testnet">Testnet</option>
          </select>
          <Button type="submit" variant="primary" className="h-11 justify-center px-5" disabled={state.phase === "asking"}>
            {state.phase === "asking" ? "Reading" : "Check"}
          </Button>
        </div>
        <p className="mt-3 text-xs text-ink-3">
          No account or wallet needed. Your browser reads the Stellar network and the issuer's website; this page stores nothing.{" "}
          <a className="text-accent underline underline-offset-2" href={href({ token: "", view: "check", network: "mainnet", asset: EXAMPLE })}>
            Try an example
          </a>{" "}
          (a third party's asset, no affiliation).
        </p>
      </form>

      <div className="mt-6" aria-live="polite">
        {state.phase === "asking" && (
          <div className="flex flex-col gap-3">
            <Skeleton className="h-16" />
            <Skeleton className="h-56" />
          </div>
        )}
        {state.phase === "failed" && (
          <EmptyState tone="error" title="No report" detail={state.message} action={<Button onClick={() => void run(text.trim(), chosen)}>Retry</Button>}>
            The asset could not be checked.
          </EmptyState>
        )}
        {/* A new reading starts every part afresh: answers belong to one asset at one time. */}
        {state.phase === "answered" && <Report key={`${state.report.network}:${state.report.asset.code}:${state.report.asset.issuer}:${state.report.readAt}`} reading={state} />}
      </div>
      <Feedback />
    </>
  );
}
