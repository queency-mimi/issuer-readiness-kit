// SPDX-License-Identifier: Apache-2.0
// The one canonical form the kit hashes. crates/canonical is the Rust twin; both are held to
// fixtures/canonical/vectors.json.
//
// RFC 8785 (JCS) subset: objects, arrays, strings, booleans and integers within +-(2^53-1).
// Everything else fails closed: null, non-integers, undefined, bigint, lone surrogates, array
// holes, symbol keys and exotic prototypes. Amounts that need more range are decimal strings.
// Ordering and escaping are done here; JSON.stringify is not used.
//
// A parsed document cannot show whether a number was written `1` or `1.0`: JSON.parse gives the
// same value. The Rust twin sees the difference and refuses `1.0`. Producers write integers.
import { sha256 } from "@noble/hashes/sha2.js";
import { bytesToHex } from "@noble/hashes/utils.js";

/** A value outside the canonical subset. `path` is a JSON-pointer-like location. */
export class CanonicalError extends Error {
  readonly path: string;
  constructor(path: string, what: string) {
    super(`unsupported value at ${path || "/"}: ${what}`);
    this.name = "CanonicalError";
    this.path = path;
  }
}

export function canonicalize(value: unknown): string {
  const out: string[] = [];
  write(value, out, "");
  return out.join("");
}

/** UTF-8 bytes of `canonicalize(value)`. */
export function canonicalBytes(value: unknown): Uint8Array {
  return new TextEncoder().encode(canonicalize(value));
}

/** `sha256:<hex>` of the bytes. */
export function sha256Prefixed(bytes: Uint8Array): string {
  return `sha256:${bytesToHex(sha256(bytes))}`;
}

/** `sha256:<hex>` of the canonical bytes of `value`. */
export function canonicalHash(value: unknown): string {
  return sha256Prefixed(canonicalBytes(value));
}

function fail(path: string, what: string): never {
  throw new CanonicalError(path, what);
}

function write(v: unknown, out: string[], path: string): void {
  switch (typeof v) {
    case "boolean":
      out.push(v ? "true" : "false");
      return;
    case "number":
      if (!Number.isSafeInteger(v)) fail(path, Number.isFinite(v) ? (Number.isInteger(v) ? "integer beyond 2^53-1" : "non-integer number") : String(v));
      // Safe integers: decimal digits with optional minus; -0 is written as 0 (RFC 8785 / ECMAScript).
      out.push(Object.is(v, -0) ? "0" : String(v));
      return;
    case "string":
      out.push(quote(v, path));
      return;
    case "object": {
      if (v === null) fail(path, "null");
      if (Array.isArray(v)) {
        out.push("[");
        for (let i = 0; i < v.length; i++) {
          if (i > 0) out.push(",");
          if (!(i in v)) fail(`${path}/${i}`, "array hole");
          write(v[i], out, `${path}/${i}`);
        }
        out.push("]");
        return;
      }
      const proto = Object.getPrototypeOf(v);
      if (proto !== Object.prototype && proto !== null) fail(path, "object with a non-plain prototype");
      const obj = v as Record<string, unknown>;
      if (Object.getOwnPropertySymbols(obj).length > 0) fail(path, "symbol key");
      const keys = Object.keys(obj);
      for (const k of keys) checkString(k, `${path}/${k}`);
      // Sort by UTF-16 code units (RFC 8785 3.2.3): plain < / > comparison of JS strings does exactly that.
      keys.sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
      out.push("{");
      keys.forEach((k, i) => {
        if (i > 0) out.push(",");
        const val = obj[k];
        if (val === undefined) fail(`${path}/${k}`, "undefined");
        out.push(quote(k, path), ":");
        write(val, out, `${path}/${k}`);
      });
      out.push("}");
      return;
    }
    default:
      fail(path, typeof v);
  }
}

function checkString(s: string, path: string): void {
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c >= 0xd800 && c <= 0xdbff) {
      const n = s.charCodeAt(i + 1);
      if (!(n >= 0xdc00 && n <= 0xdfff)) fail(path, "lone high surrogate");
      i++;
    } else if (c >= 0xdc00 && c <= 0xdfff) fail(path, "lone low surrogate");
  }
}

const SHORT: Record<number, string> = { 0x08: "\\b", 0x09: "\\t", 0x0a: "\\n", 0x0c: "\\f", 0x0d: "\\r", 0x22: '\\"', 0x5c: "\\\\" };

/** RFC 8785 3.2.2.2: escape only `"`, `\` and C0 controls; everything else literal. */
function quote(s: string, path: string): string {
  checkString(s, path);
  let r = '"';
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    const short = SHORT[c];
    if (short !== undefined) r += short;
    else if (c < 0x20) r += "\\u" + c.toString(16).padStart(4, "0");
    else r += s[i];
  }
  return r + '"';
}
