// SPDX-License-Identifier: Apache-2.0
import { useEffect, useState } from "react";
import { PACKS, SECTION_NAMES, TOKEN_NAMES, type SectionId } from "./data.ts";
import { Logo } from "./Logo.tsx";
import { href, parseRoute, type Route, type View } from "./route.ts";
import { AppShell, GateBadge } from "./ui/kit";
import { BridgeView } from "./views/Bridge.tsx";
import { CertificateView } from "./views/Certificate.tsx";
import { CheckView } from "./views/Check.tsx";
import { LiveView } from "./views/Live.tsx";
import { Overview } from "./views/Overview.tsx";
import { PackView } from "./views/Pack.tsx";
import { SectionView } from "./views/Section.tsx";

const TOKENS = Object.keys(PACKS);

const NAV: [View, string][] = [["bridge", "Bridge"], ["check", "Check an asset"], ["overview", "Sample report"], ...(Object.entries(SECTION_NAMES) as [SectionId, string][]), ["pack", "Evidence pack"], ["certificate", "Signed certificate"], ["live", "Live testnet"]];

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

export function App() {
  const route = useRoute();
  const pack = PACKS[route.token]!;
  return (
    <AppShell
      project={{ name: "Counterfoil", code: "Counterfoil", mark: <Logo />, family: "Bridge and issuer checks", href: "#/bridge" }}
      gates={
        <>
          <GateBadge kind="unaudited" />
          <GateBadge kind="mainnet-read-only" />
        </>
      }
      nav={NAV.map(([view, label]) => ({ label, href: href({ ...route, view }), active: view === route.view }))}
    >
      {route.view !== "live" && route.view !== "check" && route.view !== "bridge" && route.view !== "certificate" && (
        <label className="mb-4 flex items-center gap-2 text-sm text-ink-2">
          Sample token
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
        </label>
      )}
      {route.view === "bridge" ? (
        <BridgeView />
      ) : route.view === "check" ? (
        <CheckView network={route.network ?? "mainnet"} asset={route.asset} />
      ) : route.view === "overview" ? (
        <Overview pack={pack} route={route} />
      ) : route.view === "pack" ? (
        <PackView pack={pack} />
      ) : route.view === "certificate" ? (
        <CertificateView />
      ) : route.view === "live" ? (
        <LiveView />
      ) : (
        <SectionView key={`${route.token}-${route.view}`} pack={pack} id={route.view} />
      )}
    </AppShell>
  );
}
