#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Capture the Snapshot Explorer fixtures (HAL-048) from a local state index.
# Offline when the lake objects of the index window are in the cache dir
# (the lake URL below is deliberately unusable so nothing is fetched).
# usage: scripts/holders-at-ledger/capture-explorer.sh [index] [cache-dir]
set -euo pipefail
cd "$(dirname "$0")/../.."
INDEX=${1:-.cache/index.redb}
CACHE=${2:-.cache/lake}
BIN=target/release/holders-at-ledger
OUT=fixtures/holders-at-ledger/explorer
[ -x "$BIN" ] || cargo build --release -p sik-holders-at-ledger-cli
rm -rf "$OUT"/snapshots
start=$(date -u +%s)
/usr/bin/time -f '%e s wall, %U s user, %S s sys, %M KiB max RSS' \
  nice -n 10 "$BIN" snapshot-batch --plan "$OUT/plan.json" --index "$INDEX" --cache-dir "$CACHE" \
  --lake-url file:///nonexistent-offline --out-dir "$OUT/snapshots" --workers 3 2> "$OUT/capture.log" || { cat "$OUT/capture.log"; exit 1; }
cat "$OUT/capture.log"
# Every file must verify in Rust and in the independent Python verifier.
n=0
for f in "$OUT"/snapshots/*/*.json; do
  "$BIN" verify "$f" > /dev/null 2>&1 || { echo "rust verify failed: $f"; exit 1; }
  python3 -I scripts/holders-at-ledger/verify-snapshot.py "$f" > /dev/null || { echo "python verify failed: $f"; exit 1; }
  n=$((n+1))
done
echo "verified $n snapshots (Rust + Python)"
python3 -I - "$OUT" "$start" "$INDEX" <<'PY'
import json, sys, datetime, hashlib, os
out, start, index = sys.argv[1], int(sys.argv[2]), sys.argv[3]
log = open(os.path.join(out, "capture.log")).read().strip().splitlines()
prov = {
  "script": "scripts/holders-at-ledger/capture-explorer.sh (holders-at-ledger snapshot-batch --plan fixtures/holders-at-ledger/explorer/plan.json --index .cache/index.redb --cache-dir .cache/lake --workers 3)",
  "capturedAt": datetime.datetime.fromtimestamp(start, datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
  "network": "public",
  "ledgers": "65289616-65290900",
  "sources": [
    "State index .cache/index.redb rebuilt 2026-11-08 from 1,285 cached pubnet lake objects (fixtures/holders-at-ledger/state/ingest-rebuild-1285.provenance.json)",
    "RC-03 supply events read from the same cached lake objects (https://aws-public-blockchain.s3.amazonaws.com/v1.1/stellar/ledgers/pubnet/, fetched 2026-11-03/04)"
  ],
  "run": log,
  "verifiedBy": ["holders-at-ledger verify", "scripts/holders-at-ledger/verify-snapshot.py"],
  "planSha256": hashlib.sha256(open(os.path.join(out, "plan.json"), "rb").read()).hexdigest(),
}
json.dump(prov, open(os.path.join(out, "snapshots.provenance.json"), "w"), indent=2)
open(os.path.join(out, "snapshots.provenance.json"), "a").write("\n")
PY
rm -f "$OUT/capture.log"
