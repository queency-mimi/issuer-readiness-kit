#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# NETWORK, read-only. Download a small contiguous range of ledger objects from the public
# Galexie lake into a local mirror laid out like the bucket, plus a provenance file.
#   usage: capture-lake-slice.sh <first-ledger> <count> <out-dir>
# Refuses counts above 50 so nobody downloads the lake by accident (TESTING.md rule 6).
set -euo pipefail
first="$1"; count="$2"; out="$3"
if (( count < 1 || count > 50 )); then echo "count must be 1..50" >&2; exit 2; fi
bucket="https://aws-public-blockchain.s3.amazonaws.com"
ua="sik-holders-at-ledger/0.0.0 (read-only research tool)"
mkdir -p "$out"
total=0; urls=()
for ((s = first; s < first + count; s++)); do
  start=$(( s / 64000 * 64000 )); end=$(( start + 63999 ))
  part=$(printf '%08X--%d-%d' $(( 0xFFFFFFFF - start )) "$start" "$end")
  file=$(printf '%08X--%d.xdr.zst' $(( 0xFFFFFFFF - s )) "$s")
  key="v1.1/stellar/ledgers/pubnet/$part/$file"
  mkdir -p "$out/$(dirname "$key")"
  curl -sSf -A "$ua" -o "$out/$key" "$bucket/$key"
  n=$(stat -c %s "$out/$key"); total=$(( total + n )); urls+=("\"$bucket/$key\"")
  sleep 0.2
done
last=$(( first + count - 1 ))
cat > "$out/slice.provenance.json" <<JSON
{
  "script": "scripts/holders-at-ledger/capture-lake-slice.sh",
  "capturedAt": "$(date -u +%Y-%m-%dT%H:%M:%SZ)",
  "sources": [$(IFS=,; echo "${urls[*]}")],
  "network": "public",
  "ledgers": "$first-$last",
  "bytes": $total,
  "notes": "read-only anonymous GETs of the public AWS Open Data bucket; objects stored unmodified under their bucket keys (zstd LedgerCloseMetaBatch)"
}
JSON
echo "captured ledgers $first-$last ($total bytes) into $out"
