#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Read-only capture of time->ledger vectors from Stellar Expert and the Galexie lake
# (HEAD requests only). Writes fixtures/holders-at-ledger/time/resolver-vectors.json and its provenance file.
# Network: anonymous GET/HEAD. No login, no keys, no body downloads from the lake.
set -euo pipefail
cd "$(dirname "$0")/../.."
SE=https://api.stellar.expert/explorer/public
LAKE=https://aws-public-blockchain.s3.amazonaws.com
out=fixtures/holders-at-ledger/time/resolver-vectors.json
se() { curl -sS -m 30 "$SE/ledger/sequence-from-timestamp?timestamp=$1"; }
key() { python3 -I - "$1" <<'PY'
import sys
seq=int(sys.argv[1]); per=64000; start=seq//per*per
print(f"v1.1/stellar/ledgers/pubnet/{0xFFFFFFFF-start:08X}--{start}-{start+per-1}/{0xFFFFFFFF-seq:08X}--{seq}.xdr.zst")
PY
}
head_close() { curl -sS -m 30 -I "$LAKE/$(key "$1")" | tr -d '\r' | awk -F': ' 'tolower($1)=="x-amz-meta-start-ledger-close-time"{print $2}'; }
rows=()
for t in 1767225595 1767225596 1767225597 1767225600; do
  r=$(se "$t"); seq=$(python3 -I -c 'import json,sys;print(json.load(sys.stdin)["sequence"])' <<<"$r")
  lc=$(head_close "$seq")
  rows+=("{\"queryUnix\":$t,\"stellarExpert\":$r,\"lakeHeadCloseTime\":$lc,\"lakeKey\":\"$(key "$seq")\"}")
done
printf '{"vectors":[%s]}\n' "$(IFS=,; echo "${rows[*]}")" | python3 -I -c 'import json,sys;print(json.dumps(json.load(sys.stdin),indent=2,sort_keys=True))' > "$out"
cat > "${out%.json}.provenance.json" <<P
{
  "script": "scripts/holders-at-ledger/capture-resolver-vectors.sh",
  "capturedAt": "$(date -u +%Y-%m-%dT%H:%M:%SZ)",
  "sources": ["$SE/ledger/sequence-from-timestamp", "$LAKE/v1.1/stellar/ledgers/pubnet/ (HEAD only)"],
  "network": "public",
  "ledgers": "see vectors",
  "notes": "Read-only. No bodies downloaded from the lake."
}
P
echo "wrote $out"
