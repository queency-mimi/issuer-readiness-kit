// SPDX-License-Identifier: Apache-2.0
// The slower half of a reading: how the contract form behaves and who holds the asset now.
import type { Details } from "../../../packages/irk/src/asset/details.ts";
import { Skeleton, StatusLabel } from "../ui/kit";
import { Panel, Row } from "./panel.tsx";

const RESULT = { pass: "pass", fail: "fail", "not-checked": "skipped" } as const;

const Line = ({ result, title, detail }: { result: keyof typeof RESULT; title: string; detail: string }) => (
  <li className="grid grid-cols-1 gap-x-4 gap-y-1 border-b border-line px-4 py-3 last:border-b-0 md:grid-cols-[10rem_minmax(0,1fr)]">
    <p className="text-sm">
      <StatusLabel status={RESULT[result]} />
    </p>
    <div className="min-w-0">
      <p className="text-sm font-medium text-ink">{title}</p>
      <p className="mt-0.5 break-words text-sm text-ink-2">{detail}</p>
    </div>
  </li>
);

const grouped = (amount: string): string => {
  const [whole = "0", part = ""] = amount.split(".");
  const trimmed = part.replace(/0+$/, "");
  return `${whole.replace(/\B(?=(\d{3})+(?!\d))/g, ",")}${trimmed ? `.${trimmed}` : ""}`;
};

export function DetailPanels({ details }: { details: Details | null }) {
  if (!details) {
    return (
      <div className="mt-6">
        <p className="mb-2 text-sm text-ink-3">Reading who holds it and how it behaves. This can take a minute for a widely held asset.</p>
        <Skeleton className="h-40" />
      </div>
    );
  }
  const { behaviour, holders } = details;
  return (
    <>
      <Panel title="Does it behave as the token standard says?">
        {behaviour.status === "run" ? (
          <ul role="list">
            {behaviour.probes.map((p) => (
              <Line key={p.id} result={p.status} title={p.title} detail={p.detail} />
            ))}
          </ul>
        ) : (
          <p className="px-4 py-3 text-sm text-ink-2">Not checked. {behaviour.reason}</p>
        )}
        <p className="border-t border-line px-4 py-3 text-xs text-ink-3">{behaviour.notRead} further properties are not checked: they need a transaction or a supply figure, and this page sends nothing.</p>
      </Panel>

      <Panel title="Who holds it now?">
        {holders ? (
          <>
            <ul role="list">
              <Row word={grouped(holders.supply.total)} title="Supply, in all places" detail={`In accounts ${grouped(holders.supply.inAccounts)}; in contracts ${grouped(holders.supply.inContracts)}; in liquidity pools ${grouped(holders.supply.inPools)}; in claimable balances ${grouped(holders.supply.inClaimable)}.`} />
              <Row word={grouped(String(holders.accounts.authorized))} title="Accounts that have added it and are approved" detail={`Limited: ${holders.accounts.limited}. Not approved or frozen: ${holders.accounts.unauthorized}.`} />
              {holders.listed.largest && <Row word={holders.listed.largest} title="Share of supply held by the largest account" detail={`The ten largest accounts hold ${holders.listed.largestTen}. ${holders.listed.withBalance} accounts hold more than zero.`} />}
              <Line result={holders.listed.result} title="Holder list adds up" detail={holders.listed.detail} />
            </ul>
            <p className="border-t border-line px-4 py-3 text-xs text-ink-3">As of now, not a past record date. Totals and shares only: no holder is named.</p>
          </>
        ) : (
          <p className="px-4 py-3 text-sm text-ink-2">Not checked. The holders could not be read. Try again in a moment.</p>
        )}
      </Panel>
    </>
  );
}
