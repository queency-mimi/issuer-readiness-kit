#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Read-only capture of the standards text and OZ source files the catalogue is derived from, with
# provenance. Network: GitHub API via `gh` (authenticated read-only calls). No writes anywhere.
#   usage: capture-standards.sh <out-dir>     (default: target/standards-capture, git-ignored)
set -euo pipefail
out="${1:-$(dirname "$0")/../../target/standards-capture}"
mkdir -p "$out"
fetch() { # repo path ref outfile
  gh api "repos/$1/contents/$2?ref=$3" --jq .content | base64 -d > "$out/$4"
}
fetch stellar/stellar-protocol ecosystem/sep-0041.md master sep-0041.md
fetch stellar/stellar-protocol ecosystem/sep-0057.md master sep-0057.md
fetch OpenZeppelin/stellar-contracts packages/tokens/src/fungible/mod.rs v0.8.0 oz-fungible-mod.rs
fetch OpenZeppelin/stellar-contracts packages/tokens/src/fungible/extensions/allowlist/mod.rs v0.8.0 oz-allowlist-mod.rs
fetch OpenZeppelin/stellar-contracts packages/tokens/src/fungible/extensions/allowlist/storage.rs v0.8.0 oz-allowlist-storage.rs
fetch OpenZeppelin/stellar-contracts packages/tokens/src/fungible/extensions/blocklist/mod.rs v0.8.0 oz-blocklist-mod.rs
fetch OpenZeppelin/stellar-contracts packages/tokens/src/fungible/extensions/blocklist/storage.rs v0.8.0 oz-blocklist-storage.rs
fetch OpenZeppelin/stellar-contracts packages/tokens/src/rwa/mod.rs v0.8.0 oz-rwa-mod.rs
cat > "$out/standards.provenance.json" <<P
{
  "script": "scripts/token-invariants/capture-standards.sh",
  "capturedAt": "$(date -u +%Y-%m-%dT%H:%M:%SZ)",
  "sources": [
    "stellar/stellar-protocol ecosystem/sep-0041.md @ master (file last changed 4db3e802b2929c865a27bd43f2544c979150137d)",
    "stellar/stellar-protocol ecosystem/sep-0057.md @ master (file last changed 2b45c64ef4efee873a405fb261113b13bc381758)",
    "OpenZeppelin/stellar-contracts @ v0.8.0 (ddc327eb92d63709436da3a8455f641c2d5476c5), packages/tokens/src/..."
  ],
  "licences": "OZ stellar-contracts: MIT (repo licence read 2026-10-31). stellar-protocol: GitHub reports no licence and the repo has no root LICENSE file [U]; SEP text is read and quoted briefly in docs only, never redistributed. Captures stay in git-ignored target/ (G-LICENCE).",
  "notes": "Read-only captures for review; do not copy code from the OZ files."
}
P
echo "wrote $out"
