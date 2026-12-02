#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Regenerate the SEP-41 token behaviour census (SPEC section 11).
#
#   bash scripts/token-invariants/census.sh            # capture (mainnet, read-only) + analyze -> fixtures/token-invariants/report/census.{json,md}
#   bash scripts/token-invariants/census.sh --offline  # analyze the committed fixtures only (no network)
#
# Extra arguments after `--` go to `token-census capture` (e.g. -- --min-holders 50).
# Capture reads Stellar Expert, the Hubble seed file on GitHub, stellar-rpc
# (getHealth/getLedgerEntries/getEvents/simulateTransaction) and the public Galexie
# data lake. It signs nothing and sends nothing. Raw ledger files are cached under
# .cache/census/ (git-ignored); observations go to fixtures/token-invariants/census/.
set -euo pipefail
cd "$(dirname "$0")/../.."
offline=0
if [ "${1:-}" = "--offline" ]; then offline=1; shift; fi
[ "${1:-}" = "--" ] && shift
# Debug build; Cargo.toml optimises ruzstd and stellar-xdr 28 even in dev (ledger parsing).
nice cargo build -q -j 4 -p sik-token-invariants-census
BIN=./target/debug/token-census
if [ "$offline" = 0 ]; then
  nice "$BIN" capture --fixtures fixtures/token-invariants/census --cache .cache/census "$@"
fi
"$BIN" analyze --fixtures fixtures/token-invariants/census --out fixtures/token-invariants/report
echo "census: fixtures/token-invariants/report/census.{json,md}"
