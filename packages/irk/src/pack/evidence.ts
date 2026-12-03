// SPDX-License-Identifier: Apache-2.0
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

export const REPO_ROOT = fileURLToPath(new URL("../../../../", import.meta.url));

export const sha256File = (bytes: Uint8Array): string => `sha256:${createHash("sha256").update(bytes).digest("hex")}`;

/** Reads evidence files and remembers each one's hash, so the pack lists exactly what it was built from. */
export class Evidence {
  readonly files = new Map<string, string>();
  readonly root: string;
  constructor(root: string = REPO_ROOT) {
    this.root = root.endsWith("/") ? root : `${root}/`;
  }
  text(path: string): string {
    const bytes = readFileSync(this.root + path);
    this.files.set(path, sha256File(bytes));
    return bytes.toString("utf8");
  }
  json<T = any>(path: string): T { // eslint-disable-line
    return JSON.parse(this.text(path)) as T;
  }
  list(): { path: string; sha256: string }[] {
    return [...this.files].map(([path, sha256]) => ({ path, sha256 })).sort((a, b) => a.path.localeCompare(b.path));
  }
}
