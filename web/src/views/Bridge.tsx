// SPDX-License-Identifier: Apache-2.0
import { useCallback, useEffect, useRef, useState } from "react";
import { ArrowRight } from "@phosphor-icons/react";
import deployment from "../../../fixtures/rail/deployment.testnet.json";
import drill from "../../../fixtures/rail/drill.testnet.json";
import recorded from "../../../fixtures/rail/transfers.testnet.json";
import { deskStatus, getTransfer, readSupply, startTransfer, tokens, type DeskStatus, type Direction, type Step, type Supply, type Transfer } from "../rail.ts";
import { Button, DataTable, GateBadge, GateNotice, Hash, PageHeader, Skeleton, StatusLabel } from "../ui/kit";

const CHAINS = { "to-evm": ["Stellar", "Monad"], "to-stellar": ["Monad", "Stellar"] } as const;
const DIRECTIONS: Direction[] = ["to-evm", "to-stellar"];
const link = (hash: string) => (hash.startsWith("0x") ? `https://testnet.monadscan.com/tx/${hash}` : `https://stellar.expert/explorer/testnet/tx/${hash}`);
const seconds = (ms: number) => (ms / 1000).toFixed(1);
/** Proofs take minutes, and tenths of a second say nothing there. */
const lapse = (ms: number) => {
  const whole = Math.round(ms / 1000);
  return whole < 60 ? `${seconds(ms)} s` : `${Math.floor(whole / 60)} min ${whole % 60} s`;
};

interface Row {
  key: string;
  direction: Direction;
  amount: string;
  seconds: number;
  burn: string;
  mint: string;
  proof?: string;
  note?: string;
}
const RECORDED: Row[] = recorded.transfers
  .map((t) => ({ key: t.burn, direction: (t.direction === "stellar-to-monad" ? "to-evm" : "to-stellar") as Direction, amount: t.amount, seconds: t.seconds, burn: t.burn, mint: t.mint, ...("proof" in t ? { proof: t.proof } : {}), ...("note" in t ? { note: t.note } : {}) }) as Row)
  .reverse();
/** The page opens on a transfer that shows every step. */
const LAST = RECORDED.find((r) => r.proof) ?? RECORDED[0]!;

const rowOf = (t: Transfer): Row | null => {
  const [burn, mint, proof] = (["burned", "arrived", "proven"] as const).map((n) => t.steps.find((s) => s.name === n));
  return burn?.hash && mint?.hash ? { key: burn.hash, direction: t.direction, amount: t.amount, seconds: Number(seconds(mint.ms)), burn: burn.hash, mint: mint.hash, ...(proof?.hash ? { proof: proof.hash } : {}), note: "Sent from this page." } : null;
};

/** Milliseconds since the burn, smooth between polls, frozen once the tokens arrive. */
function useClock(t: Transfer | null): number | null {
  const [, redraw] = useState(0);
  const got = useRef({ ms: null as number | null, at: 0 });
  const moving = t?.state === "running" && t.ms !== null && !t.steps.some((s) => s.name === "arrived");
  useEffect(() => {
    got.current = { ms: t?.ms ?? null, at: performance.now() };
  }, [t]);
  useEffect(() => {
    if (!moving) return;
    const id = setInterval(() => redraw((n) => n + 1), 100);
    return () => clearInterval(id);
  }, [moving]);
  if (!moving || got.current.ms === null) return t?.ms ?? null;
  return Math.max(t!.ms!, got.current.ms + performance.now() - got.current.at);
}

const PROGRESS = { none: 0, burned: 0.36, approved: 0.68, arrived: 1, final: 1 } as const;

function Track({ direction, at, amount }: { direction: Direction; at: number; amount: string }) {
  const [from, to] = CHAINS[direction];
  return (
    <div aria-hidden className="grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-4">
      <span className="text-lg font-semibold text-ink">{from}</span>
      <div className="relative h-9">
        <div className="absolute inset-x-0 top-1/2 h-0.5 -translate-y-1/2 overflow-hidden rounded-bar bg-line-strong">
          <div className="h-full origin-left bg-accent transition-transform duration-500 ease-settle motion-reduce:transition-none" style={{ transform: `scaleX(${at})` }} />
        </div>
        <div className="absolute inset-y-0 left-0 right-12 transition-transform duration-500 ease-settle motion-reduce:transition-none" style={{ transform: `translateX(${at * 100}%)` }}>
          <span className="grid h-9 w-12 place-items-center rounded-sm border border-accent bg-surface text-sm font-semibold text-accent tabular shadow-1">{amount}</span>
        </div>
      </div>
      <span className={at === 1 ? "text-lg font-semibold text-ink" : "text-lg font-semibold text-ink-3"}>{to}</span>
    </div>
  );
}

function StepLine({ n, word, detail, step, active }: { n: number; word: string; detail: string; step: Step | undefined; active: boolean }) {
  return (
    <li className="grid grid-cols-[4.75rem_minmax(0,1fr)] items-baseline gap-x-3 border-t border-line py-2.5 text-sm">
      <span className={step ? "font-semibold text-ink tabular" : "text-ink-3"}>{step ? lapse(step.ms) : active ? "Now" : `Step ${n}`}</span>
      <span className="min-w-0">
        <span className={step || active ? "font-medium text-ink" : "text-ink-3"}>{word}</span>
        <span className="block text-ink-3">{detail}</span>
        {step?.hash && <Hash value={step.hash} href={link(step.hash)} />}
      </span>
    </li>
  );
}

function Mover({ desk, onChange }: { desk: DeskStatus | null | undefined; onChange: () => void }) {
  const [direction, setDirection] = useState<Direction>("to-evm");
  const [transfer, setTransfer] = useState<Transfer | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [asking, setAsking] = useState(false);
  const running = transfer?.state === "running";

  // Someone else's transfer is worth watching too.
  useEffect(() => {
    if (!transfer && desk?.current) {
      setTransfer(desk.current);
      setDirection(desk.current.direction);
    }
  }, [desk, transfer]);

  useEffect(() => {
    if (!running) return;
    let open = true;
    let misses = 0;
    const id = setInterval(async () => {
      try {
        const next = await getTransfer(transfer.id);
        misses = 0;
        if (!open) return;
        setTransfer(next);
        if (next.state !== "running") onChange();
      } catch {
        if (open && ++misses === 10) setProblem("The demo server stopped answering. The transfer may still finish.");
      }
    }, 300);
    return () => {
      open = false;
      clearInterval(id);
    };
  }, [running, transfer?.id, onChange]);

  // The tokens have arrived; the validators' confirmation follows minutes later.
  const unconfirmed = transfer?.state === "done" && transfer.direction === "to-evm" && !transfer.steps.some((s) => s.name === "proven");
  useEffect(() => {
    if (!unconfirmed) return;
    let open = true;
    const id = setInterval(
      () =>
        void getTransfer(transfer.id).then(
          (next) => {
            if (!open || !next.steps.some((s) => s.name === "proven")) return;
            setTransfer(next);
            onChange();
          },
          () => {}, // asked again in five seconds
        ),
      5_000,
    );
    return () => {
      open = false;
      clearInterval(id);
    };
  }, [unconfirmed, transfer?.id, onChange]);

  const send = async () => {
    setProblem(null);
    setAsking(true);
    try {
      setTransfer(await startTransfer(direction));
    } catch (e) {
      setProblem(e instanceof Error ? e.message : String(e));
      onChange();
    } finally {
      setAsking(false);
    }
  };

  const clock = useClock(transfer);
  const step = (name: Step["name"]) => transfer?.steps.find((s) => s.name === name);
  const [burned, approved, arrived, proven] = [step("burned"), step("approved"), step("arrived"), step("proven")];
  const offline = desk === null && !transfer;
  const shown = offline ? LAST.direction : direction;
  const [from, to] = CHAINS[shown];
  const reached = arrived ? "arrived" : approved ? "approved" : burned ? "burned" : "none";
  const headline = offline
    ? `Last recorded transfer, ${from} to ${to}`
    : !transfer
      ? "Ready"
      : arrived
        ? `Arrived on ${to}`
        : transfer.state === "failed"
          ? "Did not arrive"
          : approved
            ? `Minting on ${to}`
            : burned
              ? "Two of three signers are checking the burn"
              : clock === null
                ? "Preparing"
                : `Burning on ${from}`;

  return (
    <section aria-label="Send a transfer" className="grid overflow-hidden rounded-md border border-line bg-surface lg:grid-cols-[minmax(0,7fr)_minmax(0,5fr)]">
      <div className="flex flex-col gap-8 p-5 sm:p-7">
        <Track direction={shown} at={offline ? 1 : PROGRESS[reached]} amount={transfer?.amount ?? (offline ? LAST.amount : (desk?.amount ?? "5"))} />
        <div>
          <p className="text-hero font-semibold tracking-hero text-ink tabular" role="timer">
            {offline ? LAST.seconds.toFixed(1) : clock === null ? "0.0" : seconds(clock)}
            <span className="ml-2 text-xl font-medium tracking-normal text-ink-3">seconds</span>
          </p>
          <p aria-live="polite" className="mt-1 text-md text-ink-2">
            {headline}
          </p>
        </div>
        {offline ? (
          <p className="max-w-prose text-sm text-ink-2">
            This copy of the page has no demo server behind it, so it shows recorded transfers only. Run <code className="font-mono text-xs">pnpm demo</code> with the deployment keys to send one yourself.
          </p>
        ) : (
          <div className="flex flex-col gap-3">
            <div className="flex flex-wrap items-center gap-3">
              <div role="radiogroup" aria-label="Direction" className="inline-flex rounded-sm border border-line-strong bg-sunken p-0.5">
                {DIRECTIONS.map((d) => (
                  <button
                    key={d}
                    type="button"
                    role="radio"
                    aria-checked={direction === d}
                    disabled={running || asking}
                    onClick={() => {
                      setDirection(d);
                      setTransfer(null);
                      setProblem(null);
                    }}
                    className={`inline-flex h-9 items-center gap-1.5 rounded-xs px-3 text-sm transition-colors duration-[120ms] ease-settle disabled:opacity-60 ${direction === d ? "bg-surface font-medium text-ink shadow-1" : "text-ink-2 hover:text-ink"}`}
                  >
                    {CHAINS[d][0]} <ArrowRight aria-label="to" /> {CHAINS[d][1]}
                  </button>
                ))}
              </div>
              <Button variant="primary" className="h-10 px-5" disabled={!desk || running || asking || desk.closed !== null} onClick={() => void send()}>
                {running || asking ? "Sending" : `Send ${desk?.amount ?? ""} tokens`}
              </Button>
            </div>
            <p className="text-xs text-ink-3">You need no wallet. The demo moves its own test tokens, which have no value.</p>
          </div>
        )}
        {(problem ?? transfer?.error ?? desk?.closed) && (
          <p role="alert" className="text-sm text-critical-ink">
            {problem ?? transfer?.error ?? desk?.closed}
          </p>
        )}
      </div>
      <ol className="flex flex-col justify-center border-t border-line bg-sunken/50 px-5 py-4 sm:px-7 lg:border-l lg:border-t-0 [&>li:first-child]:border-t-0">
        {offline ? (
          <>
            <li className="flex items-baseline justify-between gap-3 py-2.5 text-sm">
              <span className="font-medium text-ink">Burned on {from}</span>
              <Hash value={LAST.burn} href={link(LAST.burn)} head={6} tail={4} />
            </li>
            <li className="flex items-baseline justify-between gap-3 border-t border-line py-2.5 text-sm">
              <span className="font-medium text-ink">Arrived on {to}</span>
              <Hash value={LAST.mint} href={link(LAST.mint)} head={6} tail={4} />
            </li>
            {LAST.proof && (
              <li className="flex items-baseline justify-between gap-3 border-t border-line py-2.5 text-sm">
                <span className="font-medium text-ink">Confirmed by Stellar&apos;s validators</span>
                <Hash value={LAST.proof} href={link(LAST.proof)} head={6} tail={4} />
              </li>
            )}
          </>
        ) : (
          <>
            <StepLine n={1} word={`Burned on ${from}`} detail="The tokens stop existing here." step={burned} active={running && !burned} />
            <StepLine n={2} word="Two of three signers approve" detail={approved?.signers ? `${approved.signers.map((s) => s.slice(0, 6)).join(" and ")} looked the burn up themselves.` : "Each looks the burn up itself."} step={approved} active={running && !!burned && !approved} />
            <StepLine n={3} word={`Arrived on ${to}`} detail="The same amount is created there." step={arrived} active={running && !!approved && !arrived} />
            {direction === "to-evm" ? (
              <StepLine
                n={4}
                word="Stellar's own validators confirm it"
                detail={proven ? "Monad checked their signatures itself." : arrived ? "They publish their signatures every few minutes. Your tokens are already there." : "Monad checks their signatures, not our word."}
                step={proven}
                active={!!arrived && !proven}
              />
            ) : (
              <li className="border-t border-line py-2.5 text-sm text-ink-3">This way back relies on the signers alone. Only Stellar to Monad is confirmed by validators.</li>
            )}
          </>
        )}
      </ol>
    </section>
  );
}

type SupplyState = { phase: "reading" } | { phase: "read"; supply: Supply } | { phase: "failed" };

function SupplyCheck({ turn }: { turn: number }) {
  const [state, setState] = useState<SupplyState>({ phase: "reading" });
  const [again, setAgain] = useState(0);
  useEffect(() => {
    let open = true;
    readSupply({ stellarRail: deployment.stellar.rail, evmToken: deployment.evm.token, evmRail: deployment.evm.rail, evmChainId: deployment.evm.chainId }).then(
      (supply) => open && setState({ phase: "read", supply }),
      () => open && setState({ phase: "failed" }),
    );
    return () => {
      open = false;
    };
  }, [turn, again]);
  const s = state.phase === "read" ? state.supply : null;
  const waiting = s ? s.left - s.there : 0n;
  return (
    <section className="mt-10">
      <h2 className="text-lg font-semibold tracking-tight text-ink">Nothing extra exists</h2>
      <p className="mt-1 max-w-prose text-sm text-ink-2">Your browser just asked both chains directly. The first two numbers must match, or the first may be larger while a transfer is on its way. The third has already arrived and still waits for Stellar&apos;s validators to confirm it.</p>
      {state.phase === "failed" ? (
        <div className="mt-4 flex flex-wrap items-center gap-3 rounded-md border border-line bg-surface p-4 text-sm text-ink-2">
          One of the two chains did not answer, so this is not checked.
          <Button onClick={() => { setState({ phase: "reading" }); setAgain((n) => n + 1); }}>Ask again</Button>
        </div>
      ) : !s ? (
        <Skeleton className="mt-4 h-24" />
      ) : (
        <dl className="mt-4 grid gap-x-10 gap-y-4 rounded-md border border-line bg-surface p-5 sm:grid-cols-[auto_auto_auto_minmax(0,1fr)] sm:items-end">
          <div>
            <dt className="text-sm text-ink-2">Left Stellar and not returned</dt>
            <dd className="mt-1 text-2xl font-semibold text-ink tabular">{tokens(s.left)}</dd>
          </div>
          <div>
            <dt className="text-sm text-ink-2">Exists on Monad</dt>
            <dd className="mt-1 text-2xl font-semibold text-ink tabular">{tokens(s.there)}</dd>
          </div>
          <div>
            <dt className="text-sm text-ink-2">Waiting for the validators</dt>
            <dd className="mt-1 text-2xl font-semibold text-ink tabular">{tokens(s.unproven)}</dd>
          </div>
          <div className="text-sm sm:text-right">
            <dt className="sr-only">Result</dt>
            <dd>
              {waiting === 0n ? <StatusLabel status="pass" label="They match" /> : waiting > 0n ? <StatusLabel status="running" label={`${tokens(waiting)} on the way`} /> : <StatusLabel status="fail" label={`${tokens(-waiting)} too many on Monad`} />}
            </dd>
          </div>
        </dl>
      )}
    </section>
  );
}

const DRILL = [
  [drill.theft, "500 fake tokens created on Monad", "We signed with our own keys, as if a thief had stolen two of the three."],
  [drill.alarm, "The watcher raised the alarm", "It found a mint with no burn behind it."],
  [drill.monadPaused, "Monad side paused", "No more tokens can be created there."],
  [drill.stellarPaused, "Stellar side paused", "Both sides are stopped. A second theft was refused."],
] as const;

function Drill() {
  return (
    <section className="mt-10">
      <h2 className="text-lg font-semibold tracking-tight text-ink">What happens when someone steals the keys</h2>
      <p className="mt-1 max-w-prose text-sm text-ink-2">We robbed a throwaway copy of the earlier bridge on 26 December 2026. Nobody touched it after that: it stopped itself in {drill.stellarPaused.seconds} seconds. This was one run, not a guarantee.</p>
      <ol className="mt-4 rounded-md border border-line bg-surface px-5 [&>li:first-child]:border-t-0">
        {DRILL.map(([event, word, detail]) => (
          <li key={word} className="grid grid-cols-[4.5rem_minmax(0,1fr)_auto] items-baseline gap-x-3 border-t border-line py-3 text-sm">
            <span className="font-semibold text-ink tabular">{event.seconds.toFixed(1)} s</span>
            <span className="min-w-0">
              <span className="font-medium text-ink">{word}</span>
              <span className="block text-ink-3">{detail}</span>
            </span>
            {"hash" in event && <Hash value={event.hash} href={link(event.hash)} head={6} tail={4} />}
          </li>
        ))}
      </ol>
    </section>
  );
}

/** The transaction in which Monad checked the validators' signatures, or why there is none. */
function Confirmed({ row }: { row: Row }) {
  if (row.proof) return <Hash value={row.proof} href={link(row.proof)} head={6} tail={4} />;
  return <span className="whitespace-nowrap text-ink-3">{row.direction === "to-evm" ? "waiting" : "signers only"}</span>;
}

export function BridgeView() {
  const [desk, setDesk] = useState<DeskStatus | null | undefined>(undefined);
  const [turn, setTurn] = useState(0);
  const refresh = useCallback(() => {
    void deskStatus().then(setDesk);
    setTurn((n) => n + 1);
  }, []);
  useEffect(() => {
    void deskStatus().then(setDesk);
    const id = setInterval(() => void deskStatus().then(setDesk), 10_000);
    return () => clearInterval(id);
  }, []);

  const rows = [...(desk?.recent ?? []).map(rowOf).filter((r) => r !== null), ...RECORDED].filter((r, i, all) => all.findIndex((x) => x.key === r.key) === i);
  return (
    <>
      <PageHeader title="Move a token between Stellar and Monad in seconds" lede="It is destroyed on one chain and created on the other. No pool, no wrapped copy." meta={<GateBadge kind="testnet-only" description="Both chains are test networks. The tokens have no value." />} />
      <Mover desk={desk} onChange={refresh} />
      <SupplyCheck turn={turn} />
      <Drill />
      <section className="mt-10">
        <h2 className="mb-4 text-lg font-semibold tracking-tight text-ink">Recorded transfers</h2>
        <DataTable<Row>
          rows={rows}
          rowKey={(r) => r.key}
          columns={[
            { key: "direction", header: "Direction", cell: (r) => (<><span className="whitespace-nowrap">{CHAINS[r.direction][0]} to {CHAINS[r.direction][1]}</span>{r.note && <span className="mt-0.5 block max-w-prose text-xs text-ink-3">{r.note}</span>}<span className="mt-0.5 block text-xs text-ink-3 md:hidden">Validators: <Confirmed row={r} /></span></>) },
            { key: "amount", header: "Tokens", numeric: true, hideOnMobile: true, cell: (r) => r.amount },
            { key: "seconds", header: "Seconds", numeric: true, sortValue: (r) => r.seconds, cell: (r) => r.seconds.toFixed(1) },
            { key: "burn", header: "Burned", hideOnMobile: true, cell: (r) => <Hash value={r.burn} href={link(r.burn)} head={6} tail={4} /> },
            { key: "mint", header: "Arrived", cell: (r) => <Hash value={r.mint} href={link(r.mint)} head={6} tail={4} /> },
            { key: "proof", header: "Validators", hideOnMobile: true, cell: (r) => <Confirmed row={r} /> },
          ]}
          footer="Timed from sending the burn to seeing the tokens arrive, on one laptop. Slow ones are included."
        />
      </section>
      <div className="mt-10">
        <GateNotice title="What is still weak">
          <ul role="list" className="mt-1 space-y-1">
            <li>One person runs all three signers, on one machine.</li>
            <li>A thief with two signer keys can create up to {(10_000).toLocaleString("en-US")} test tokens on Monad, in total, however long they wait.</li>
            <li>Monad to Stellar relies on the signers alone. Stellar never releases more than has left it.</li>
            <li>The Stellar Development Foundation runs all three testnet validators.</li>
            <li>Nobody outside the project has audited it. It runs on test networks only.</li>
          </ul>
        </GateNotice>
      </div>
    </>
  );
}
