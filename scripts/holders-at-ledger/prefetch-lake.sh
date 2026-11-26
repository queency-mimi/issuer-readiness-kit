#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# NETWORK, read-only. Prefetch lake objects into a cache dir laid out like the bucket
# (the layout `holders-at-ledger index --cache-dir` reads), with P parallel curls.
#   usage: prefetch-lake.sh <first> <last> <cache-dir> [parallel=4]
# Skips objects already present. Capped at 20000 ledgers per call.
set -euo pipefail
first="$1"; last="$2"; dir="$3"; par="${4:-4}"
if (( last < first || last - first + 1 > 20000 )); then echo "range must be 1..20000 ledgers" >&2; exit 2; fi
bucket="https://aws-public-blockchain.s3.amazonaws.com"
ua="sik-holders-at-ledger/0.0.0 (read-only research tool)"
fetch() {
  s="$1"; start=$(( s / 64000 * 64000 )); end=$(( start + 63999 ))
  key="v1.1/stellar/ledgers/pubnet/$(printf '%08X--%d-%d' $(( 0xFFFFFFFF - start )) "$start" "$end")/$(printf '%08X--%d.xdr.zst' $(( 0xFFFFFFFF - s )) "$s")"
  [[ -s "$dir/$key" ]] && return 0
  mkdir -p "$dir/$(dirname "$key")"
  curl -sSf --retry 3 -A "$ua" -o "$dir/$key.part" "$bucket/$key" && mv "$dir/$key.part" "$dir/$key"
}
export -f fetch; export dir bucket ua
seq "$first" "$last" | xargs -P "$par" -I{} bash -c 'fetch {}'
echo "prefetched $first-$last into $dir"
