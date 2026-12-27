// SPDX-License-Identifier: Apache-2.0
import { useEffect, useState, type ReactNode } from "react";
import { PACKS, SECTION_NAMES, TOKEN_NAMES, type SectionId } from "./data.ts";
import { HomeView } from "./home/Home.tsx";
import { href, parseRoute, type Route, type View } from "./route.ts";
import { Shell } from "./Shell.tsx";
import { BridgeView } from "./views/Bridge.tsx";
import { CertificateView } from "./views/Certificate.tsx";
import { CheckView } from "./views/Check.tsx";
import { LiveView } from "./views/Live.tsx";
import { Overview } from "./views/Overview.tsx";
import { PackView } from "./views/Pack.tsx";
import { SectionView } from "./views/Section.tsx";

const TOKENS = Object.keys(PACKS);

/** The parts of one token's report. They share a token picker. */
const REPORT_TABS: [View, string][] = [["overview", "Summary"], ...(Object.entries(SECTION_NAMES) as [SectionId, string][]), ["pack", "Evidence pack"], ["live", "Live testnet"]];
const inReport = (view: View) => REPORT_TABS.some(([v]) => v === view);

function useRoute(): Route {
  const [route, setRoute] = useState(() => parseRoute(location.hash, TOKENS));
  useEffect(() => {
    const onChange = () => {
      setRoute(parseRoute(location.hash, TOKENS));
      window.scrollTo(0, 0);
    };
    window.addEventListener("hashchange", onChange);
    return () => window.removeEventListener("hashchange", onChange);
  }, []);
  return route;
}

function ReportFrame({ route, children }: { route: Route; children: ReactNode }) {
  return (
    <>
      <div className="mb-8 flex flex-col gap-3 border-b border-line pb-3 lg:flex-row lg:items-center lg:justify-between">
        <nav aria-label="Parts of the report" className="-mx-1 flex gap-1 overflow-x-auto px-1">
          {REPORT_TABS.map(([view, label]) => (
            <a
              key={view}
              href={href({ ...route, view })}
              aria-current={view === route.view ? "page" : undefined}
              className={`whitespace-nowrap rounded-sm px-2.5 py-1.5 text-sm transition-colors duration-[120ms] ease-settle ${view === route.view ? "bg-surface font-medium text-ink shadow-1" : "text-ink-2 hover:text-ink"}`}
            >
              {label}
            </a>
          ))}
        </nav>
        {route.view !== "live" && <label className="flex shrink-0 items-center gap-2 text-sm text-ink-2">
          Token
          <select
            value={route.token}
            onChange={(e) => {
              location.hash = href({ ...route, token: e.target.value });
            }}
            className="h-8 min-w-0 rounded-sm border border-line-strong bg-surface px-2 text-sm text-ink"
          >
            {TOKENS.map((t) => (
              <option key={t} value={t}>
                {TOKEN_NAMES[t]}
              </option>
            ))}
          </select>
        </label>}
      </div>
      {children}
    </>
  );
}

function Page({ route }: { route: Route }) {
  const pack = PACKS[route.token]!;
  if (route.view === "home") return <HomeView />;
  if (route.view === "check") return <CheckView network={route.network ?? "mainnet"} asset={route.asset} />;
  if (route.view === "certificate") return <CertificateView />;
  if (route.view === "bridge") return <BridgeView />;
  return (
    <ReportFrame route={route}>
      {route.view === "live" ? <LiveView /> : route.view === "overview" ? <Overview pack={pack} route={route} /> : route.view === "pack" ? <PackView pack={pack} /> : <SectionView key={`${route.token}-${route.view}`} pack={pack} id={route.view} />}
    </ReportFrame>
  );
}

export function App() {
  const route = useRoute();
  const tab = (label: string, view: View, active = route.view === view) => ({ label, href: href({ token: TOKENS[0]!, view }), active });
  return (
    <Shell tabs={[tab("Check", "check"), tab("Sign", "certificate"), tab("Move", "bridge"), tab("Sample report", "overview", inReport(route.view))]}>
      <Page route={route} />
    </Shell>
  );
}
