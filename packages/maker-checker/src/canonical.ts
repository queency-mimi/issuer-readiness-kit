// SPDX-License-Identifier: Apache-2.0
// SPEC section 3.1 canonical JSON. The byte format is the kit's shared @sik/canonical; this
// module keeps maker-checker's error code and its domain-tagged hash (SPEC 3.3).
import { CanonicalError, canonicalize as shared } from "@sik/canonical";
import { MkrError } from "./errors.ts";
import { taggedHash } from "./hash.ts";
import type { Hex32 } from "./hash.ts";

/** Canonical text of a value; refuses anything outside the subset with MKR_E_CANON_UNSUPPORTED_VALUE. */
export function canonicalize(value: unknown): string {
  try {
    return shared(value);
  } catch (e) {
    if (e instanceof CanonicalError) throw new MkrError("MKR_E_CANON_UNSUPPORTED_VALUE", e.message, { path: e.path });
    throw e;
  }
}

/** UTF-8 bytes of `canonicalize(value)`. */
export function canonicalBytes(value: unknown): Uint8Array {
  return new TextEncoder().encode(canonicalize(value));
}

/** Tagged SHA-256 of the canonical bytes (SPEC 3.3). */
export function canonicalTaggedHash(tag: string, value: unknown): Hex32 {
  return taggedHash(tag, canonicalBytes(value));
}
