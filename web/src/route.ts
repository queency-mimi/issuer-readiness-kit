// SPDX-License-Identifier: Apache-2.0
// Hash routes (#/<token>/<view>) so the built console works from any static host or a folder.

export const VIEWS = ["overview", "receive", "invariants", "controls", "record-date", "dtc", "pack", "live"] as const;
export type View = (typeof VIEWS)[number];

export interface Route {
  token: string;
  view: View;
}

export function parseRoute(hash: string, tokens: readonly string[]): Route {
  const [token, view] = hash.replace(/^#\/?/, "").split("/");
  return {
    token: token && tokens.includes(token) ? token : tokens[0]!,
    view: (VIEWS as readonly string[]).includes(view ?? "") ? (view as View) : "overview",
  };
}

export const href = (r: Route): string => `#/${r.token}/${r.view}`;
