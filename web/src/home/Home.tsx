// SPDX-License-Identifier: Apache-2.0
// The first page: who this is for, why now, and the three things it does, each shown with recorded results. It needs
// no network. Every figure comes from the committed evidence.
import { useMemo, useState, type CSSProperties, type FormEvent, type ReactNode } from "react";
import { ArrowRight } from "@phosphor-icons/react";
import drill from "../../../fixtures/rail/drill.testnet.json";
import transfer from "../../../fixtures/rail/page-transfer.testnet.json";
import { SECTION_NAMES, count, type EvidencePack, type Result } from "../data.ts";
import { href } from "../route.ts";
import { Button, StatusLabel } from "../ui/kit";
import { RECORD, SIGNED, edited, honest } from "./report.ts";
import { Slip } from "./Slip.tsx";

const DTCC = "https://www.dtcc.com/press-releases/2026/tokenization-service-to-connect-with-stellar-public-blockchain-as-dtc-advances-multi-chain-strategy";
const OCC = "https://www.occ.gov/news-issuances/bulletins/2026/bulletin-2026-50.html";
const link = "text-accent underline underline-offset-3 decoration-accent/40 hover:decoration-accent";

const More = ({ to, children }: { to: string; children: ReactNode }) => (
  <a href={to} className="group mt-5 inline-flex items-center gap-1.5 rounded-xs text-sm font-medium text-accent">
    {children}
    <ArrowRight aria-hidden className="transition-transform duration-[200ms] ease-settle group-hover:translate-x-0.5" />
  </a>
);

function AssetForm() {
  const [asset, setAsset] = useState("");
  const go = (e: FormEvent) => {
    e.preventDefault();
    location.hash = href({ token: "", view: "check", network: "mainnet", asset: asset.trim() });
  };
  return (
    <form onSubmit={go} className="mt-8 max-w-[34rem]">
      <label htmlFor="home-asset" className="text-sm font-medium text-ink">
        Your asset&apos;s code and issuer address
      </label>
      <div className="mt-2 flex flex-col gap-2 sm:flex-row">
        <input id="home-asset" value={asset} onChange={(e) => setAsset(e.target.value)} placeholder="CODE:ISSUER" required spellCheck={false} autoComplete="off" className="h-11 min-w-0 rounded-sm sm:flex-1 border border-line-strong bg-surface px-3 font-mono text-sm text-ink placeholder:text-ink-3" />
        <Button type="submit" variant="primary" className="h-11 justify-center px-5 text-base">
          Check my token
        </Button>
      </div>
      <p className="mt-2 text-sm text-ink-3">Stablecoins and any other classic Stellar asset. No account or wallet needed.</p>
    </form>
  );
}

/** The signed stub and the report beside it. Hiding a failure changes the report's fingerprint, so they part. */
function Tear() {
  const [hide, setHide] = useState(false);
  const reports = useMemo(() => ({ honest: honest(), edited: edited() }), []);
  const shown = hide ? reports.edited : reports.honest;
  const matches = shown.problems.length === 0;
  return (
    <div>
      <Slip pack={shown.pack} hash={shown.hash} signed={SIGNED} matches={matches} />
      <div className="mt-6 flex flex-col gap-3 sm:flex-row sm:items-center sm:gap-5">
        <Button variant={hide ? "secondary" : "primary"} className="h-10 shrink-0 justify-center px-4" onClick={() => setHide(!hide)}>
          {hide ? "Put it back" : "Hide a failure"}
        </Button>
        <p aria-live="polite" className="min-h-10 text-sm text-ink-2">
          {matches ? (
            <>
              <StatusLabel status="pass" label="The two halves match" />
              <span className="block">This is the exact report the reviewer signed.</span>
            </>
          ) : (
            <>
              <StatusLabel status="fail" label="The two halves no longer match" />
              <span className="block">One failure was changed to a pass. Anyone comparing the two can see it.</span>
            </>
          )}
        </p>
      </div>
    </div>
  );
}

const DATES = [
  { when: "18 January 2027", what: "The US stablecoin law, the GENIUS Act, takes effect.", source: OCC, by: "OCC" },
  { when: "First half of 2027", what: "DTC-tokenized assets are expected on Stellar. Candidates include Russell 1000 stocks, index funds and US Treasuries.", source: DTCC, by: "DTCC" },
];

const CELL: Record<Result, string> = { pass: "bg-accent", fail: "bg-critical", "not-checked": "border border-line-strong" };
const ORDER: Result[] = ["fail", "pass", "not-checked"];

function Questions({ pack }: { pack: EvidencePack }) {
  return (
    <ul role="list" className="border-t border-line">
      {pack.sections.map((s) => (
        <li key={s.id} className="border-b border-line">
          <a href={href({ token: "demo", view: s.id })} className="group grid gap-x-8 gap-y-3 py-4 sm:grid-cols-[minmax(0,1fr)_15rem] sm:items-center">
            <span className="min-w-0">
              <span className="block font-medium text-ink group-hover:text-accent">{SECTION_NAMES[s.id]}</span>
              <span className="block text-sm text-ink-2">{s.question}</span>
            </span>
            <span>
              <span aria-hidden className="flex flex-wrap gap-[3px]">
                {ORDER.flatMap((r) => s.lines.filter((l) => l.result === r).map((l) => <span key={l.id} className={`size-2 rounded-[2px] ${CELL[r]}`} />))}
              </span>
              <span className="mt-1.5 block text-xs text-ink-3 tabular">
                {count(s.lines, "pass")} pass, {count(s.lines, "fail")} fail, {count(s.lines, "not-checked")} not checked
              </span>
            </span>
          </a>
        </li>
      ))}
    </ul>
  );
}

const RUN = [2, 3, 4, 5, 6].map((i) => RECORD.steps[i]!);

function SignedRun() {
  return (
    <ol className="border-t border-line">
      {RUN.map((s) => (
        <li key={s.hash} className="flex items-baseline justify-between gap-6 border-b border-line py-3.5 text-sm">
          <span className="min-w-0">
            <span className="block font-medium text-ink">{s.title}</span>
            <span className="block text-ink-2">{s.result}</span>
          </span>
          <a href={`https://stellar.expert/explorer/testnet/tx/${s.hash}`} target="_blank" rel="noreferrer" className={`shrink-0 text-xs ${link}`}>
            See it on Stellar
          </a>
        </li>
      ))}
    </ol>
  );
}

const ms = (name: string) => transfer.transfer.steps.find((s) => s.name === name)!.ms;
const END = ms("proven");
const seconds = (n: number) => (n / 1000).toFixed(1);
const STOPS = [
  { at: ms("burned"), word: "Destroyed on Stellar" },
  { at: ms("arrived"), word: "Created on Monad" },
  { at: END, word: "Confirmed by Stellar's validators" },
];
/** The transfer that started the bridge: 30 minutes, by the owner's account. */
const TIMES_LONGER = Math.round((30 * 60_000) / END);

function Timeline() {
  return (
    <figure>
      <div aria-hidden className="relative h-3 rounded-bar bg-line">
        <div className="absolute inset-y-0 left-0 rounded-bar bg-accent" style={{ width: `${(ms("arrived") / END) * 100}%` }} />
        <div className="absolute inset-y-0 rounded-r-bar bg-accent/35" style={{ left: `${(ms("arrived") / END) * 100}%`, right: 0 }} />
        {STOPS.map((s) => (
          <span key={s.word} className="absolute -top-1.5 h-6 w-0.5 bg-ink" style={{ left: `calc(${(s.at / END) * 100}% - 1px)` }} />
        ))}
      </div>
      {/* On wide screens each label stands under its own mark. */}
      <ol className="mt-6 grid gap-5 sm:gap-x-0 sm:grid-cols-[var(--marks)]" style={{ "--marks": `${(ms("burned") / END) * 100}% ${((ms("arrived") - ms("burned")) / END) * 100}% minmax(0,1fr)` } as CSSProperties}>
        {STOPS.map((s, i) => (
          <li key={s.word} className={["sm:text-right", "sm:col-start-3 sm:row-start-1", "sm:col-start-3 sm:row-start-1 sm:justify-self-end sm:text-right"][i]}>
            <span className={`block font-semibold tracking-tight tabular ${i === 1 ? "text-3xl text-accent" : "text-xl text-ink sm:pt-4"}`}>{seconds(s.at)} s</span>
            <span className="block text-sm text-ink-2">{s.word}</span>
          </li>
        ))}
      </ol>
      <figcaption className="mt-6 max-w-prose text-sm text-ink-2">
        One recorded test transfer, drawn to scale. The USDT0 transfer that led us to build this took 30 minutes. On this scale its line would be {TIMES_LONGER} times as long.
      </figcaption>
    </figure>
  );
}

const Title = ({ children }: { children: ReactNode }) => <h2 className="text-2xl font-semibold tracking-tight text-ink">{children}</h2>;

export function HomeView() {
  const report = useMemo(() => honest().pack, []);
  const total = report.summary.pass + report.summary.fail + report.summary.notChecked;
  return (
    <>
      <div className="grid items-center gap-x-14 gap-y-12 lg:grid-cols-[minmax(0,6fr)_minmax(0,7fr)]">
        <div>
          <h1 className="max-w-[15ch] text-[2.5rem] font-semibold leading-[1.06] tracking-hero text-ink sm:text-[3.25rem]">Get your token ready for Stellar</h1>
          <p className="mt-5 max-w-[46ch] text-md text-ink-2">Stocks, funds and Treasuries are expected on Stellar in 2027. Check your stablecoin or tokenized asset, have the result signed, and move it there in seconds.</p>
          <AssetForm />
        </div>
        <Tear />
      </div>

      <dl className="mt-16 grid gap-x-14 gap-y-8 border-y border-line py-8 sm:grid-cols-[minmax(0,6fr)_minmax(0,7fr)] lg:mt-20">
        {DATES.map((d) => (
          <div key={d.when}>
            <dt className="text-xl font-semibold tracking-tight text-ink">{d.when}</dt>
            <dd className="mt-1 max-w-[52ch] text-sm text-ink-2">
              {d.what}{" "}
              <a href={d.source} target="_blank" rel="noreferrer" className={link}>
                {d.by}
              </a>
            </dd>
          </div>
        ))}
      </dl>

      <section className="mt-20 grid gap-x-14 gap-y-8 lg:grid-cols-[minmax(0,4fr)_minmax(0,9fr)]">
        <div>
          <Title>Check what holds up</Title>
          <p className="mt-3 text-base text-ink-2">Five questions a holder, a transfer agent or an auditor will ask. Every line says pass, fail or not checked. Not checked never counts as a pass.</p>
          <p className="mt-3 text-sm text-ink-3">
            Shown here: our own demo token, {total} lines, with the {report.summary.fail} failures it really has.
          </p>
          <More to={href({ token: "demo", view: "overview" })}>Open this report</More>
        </div>
        <Questions pack={report} />
      </section>

      <section className="mt-20 grid gap-x-14 gap-y-8 lg:grid-cols-[minmax(0,8fr)_minmax(0,5fr)]">
        <div className="lg:order-2">
          <Title>Have it signed, so any edit shows</Title>
          <p className="mt-3 text-base text-ink-2">A reviewer signs the exact report on Stellar, until a set date. A market can then refuse any token whose report is unsigned, expired, taken back, or has too many failures.</p>
          <p className="mt-3 text-sm text-ink-3">Recorded on testnet. The reviewer is this project, and the markets are demos.</p>
          <More to={href({ token: "demo", view: "certificate" })}>Try to get past it</More>
        </div>
        <SignedRun />
      </section>

      <section className="mt-20 rounded-lg border border-line bg-surface p-6 sm:p-10">
        <div className="grid gap-x-14 gap-y-3 lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]">
          <Title>Move it between Stellar and Monad in seconds</Title>
          <p className="max-w-prose text-base text-ink-2">
            The token is destroyed on one side and the same amount is created on the other, so there is no pool to rob. In a theft drill with our own keys, on a spare copy, both sides stopped by themselves after {drill.stellarPaused.seconds.toFixed(1)} seconds.
          </p>
        </div>
        <div className="mt-10">
          <Timeline />
        </div>
        <More to={href({ token: "demo", view: "bridge" })}>See whether both sides match right now</More>
      </section>

      <section className="mt-20 grid gap-x-14 gap-y-6 lg:grid-cols-[minmax(0,4fr)_minmax(0,9fr)]">
        <Title>What is not finished</Title>
        <ul role="list" className="grid gap-x-10 gap-y-3 text-sm text-ink-2 sm:grid-cols-2">
          <li>No issuer uses it yet, and nobody outside the project has audited it.</li>
          <li>DTCC has not published its Stellar requirements, so most of those lines read not checked.</li>
          <li>No outside reviewer has signed a report yet.</li>
          <li>The bridge moves test tokens only. One person runs all three of its signers.</li>
        </ul>
      </section>
    </>
  );
}
