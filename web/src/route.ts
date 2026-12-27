// SPDX-License-Identifier: Apache-2.0
// Hash routes so the built console works from any static host or a folder: the first page is home,
// #/check/<network>/<CODE:ISSUER> for any asset, #/<token>/<view> for the sample tokens.

export const VIEWS = ["home", "bridge", "check", "overview", "receive", "invariants", "controls", "record-date", "dtc", "pack", "certificate", "live"] as const;
export type View = (typeof VIEWS)[number];

export interface Route {
  token: string;
  view: View;
  /** Only on the check view. */
  network?: "mainnet" | "testnet";
  asset?: string;
}

export function parseRoute(hash: string, tokens: readonly string[]): Route {
  const [token, view, ...rest] = hash.replace(/^#\/?/, "").split("/");
  if (!token) return { token: tokens[0]!, view: "home" };
  if (token === "bridge") return { token: tokens[0]!, view: "bridge" };
  if (token === "check") {
    const asset = rest.join("/");
    return { token: tokens[0]!, view: "check", network: view === "testnet" ? "testnet" : "mainnet", ...(asset ? { asset: safeDecode(asset) } : {}) };
  }
  return {
    token: tokens.includes(token) ? token : tokens[0]!,
    view: view !== "check" && view !== "bridge" && view !== "home" && (VIEWS as readonly string[]).includes(view ?? "") ? (view as View) : "overview",
  };
}

const safeDecode = (s: string): string => {
  try {
    return decodeURIComponent(s);
  } catch {
    return s;
  }
};

export const href = (r: Route): string =>
  r.view === "home" ? "#/" : r.view === "bridge" ? "#/bridge" : r.view !== "check" ? `#/${r.token}/${r.view}` : r.asset ? `#/check/${r.network ?? "mainnet"}/${encodeURIComponent(r.asset).replace("%3A", ":")}` : "#/check";
