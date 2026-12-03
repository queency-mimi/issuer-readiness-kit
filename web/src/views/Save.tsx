// SPDX-License-Identifier: Apache-2.0
// Keep what is on screen: a page to read or print, and the data behind it, under one hash.
import type { ReportBody } from "../../../packages/irk/src/asset/report.ts";
import { download } from "../download.ts";
import { Button } from "../ui/kit";

export function Save({ body }: { body: ReportBody | null }) {
  const save = async (kind: "html" | "json") => {
    if (!body) return;
    const { seal, renderAssetHtml } = await import("../../../packages/irk/src/asset/report.ts");
    // Dated by the reading, not the click: the page and the data saved from one reading share one hash.
    const report = seal(body, body.asset.readAt);
    const name = `${report.asset.asset.code}-${report.asset.network}-report.${kind}`;
    if (kind === "html") download(name, "text/html", renderAssetHtml(report));
    else download(name, "application/json", `${JSON.stringify(report, null, 2)}\n`);
  };
  return (
    <div className="mt-8 rounded-md border border-line bg-surface p-4">
      <p className="text-sm font-medium text-ink">Keep this report</p>
      <p className="mt-1 text-sm text-ink-2">
        A page to read or print, and the data with what was read to produce it. Both carry the same seal, which shows the file was not altered, not who made it.
        {body?.wallets?.length ? " They include the wallet addresses you checked." : ""}
      </p>
      <div className="mt-3 flex flex-wrap items-center gap-2">
        <Button variant="primary" disabled={!body} onClick={() => void save("html")}>
          Save page
        </Button>
        <Button disabled={!body} onClick={() => void save("json")}>
          Save data
        </Button>
        {!body && <span className="text-xs text-ink-3">Ready when the reading finishes.</span>}
      </div>
    </div>
  );
}
