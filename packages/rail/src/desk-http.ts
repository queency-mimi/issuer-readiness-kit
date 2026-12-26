// SPDX-License-Identifier: Apache-2.0
// Serves the desk and the built web page from one origin. The visitor picks a direction and nothing else.
import { readFile } from "node:fs/promises";
import { createServer, type Server } from "node:http";
import { extname, resolve, sep } from "node:path";
import { DIRECTIONS, type Desk, type Direction } from "./desk.ts";

const TYPES: Record<string, string> = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2", ".svg": "image/svg+xml", ".json": "application/json", ".txt": "text/plain; charset=utf-8", ".png": "image/png" };

/** Other websites must not be able to start transfers from a visitor's browser. */
const sameOrigin = (origin: string | undefined, host: string | undefined): boolean => {
  if (origin === undefined) return true;
  try {
    return new URL(origin).host === host;
  } catch {
    return false;
  }
};

export function deskServer(desk: Desk | null, dist: string): Server {
  const root = resolve(dist);
  return createServer(async (req, res) => {
    const json = (status: number, body: unknown) => {
      res.writeHead(status, { "content-type": "application/json", "cache-control": "no-store" });
      res.end(JSON.stringify(body));
    };
    const path = (req.url ?? "/").split("?")[0]!;
    if (path.startsWith("/api/")) {
      if (!desk) return json(503, { error: "This copy has no signer keys, so it cannot send." });
      if (req.method === "GET" && path === "/api/status") return json(200, desk.status());
      const one = /^\/api\/transfers\/(\d{1,9})$/.exec(path);
      if (req.method === "GET" && one) {
        const t = desk.get(Number(one[1]));
        return t ? json(200, t) : json(404, { error: "no such transfer" });
      }
      const start = /^\/api\/transfers\/(to-[a-z]+)$/.exec(path);
      if (req.method === "POST" && start && (DIRECTIONS as readonly string[]).includes(start[1]!)) {
        if (!sameOrigin(req.headers.origin, req.headers.host)) return json(403, { error: "cross-site request refused" });
        const t = desk.start(start[1] as Direction);
        return typeof t === "string" ? json(409, { error: t }) : json(202, t);
      }
      return json(404, { error: "not found" });
    }
    if (req.method !== "GET") return json(405, { error: "GET only" });
    let file: string;
    try {
      file = resolve(root, `.${decodeURIComponent(path === "/" ? "/index.html" : path)}`);
    } catch {
      return json(400, { error: "bad path" });
    }
    if (!file.startsWith(root + sep)) return json(404, { error: "not found" });
    try {
      const body = await readFile(file);
      res.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream", "x-content-type-options": "nosniff" });
      res.end(body);
    } catch {
      json(404, { error: "not found" });
    }
  });
}
