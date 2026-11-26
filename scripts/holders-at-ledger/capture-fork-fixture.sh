#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# NETWORK, read-only (mainnet RPC getLedgerEntries for keys the index never saw change).
# Export a real pubnet fork at ledger N from a built index into fixtures/holders-at-ledger/fork/<name>.json
# (+ .provenance.json, + .expect.json with SAC balances for fork-test/).
#   usage: capture-fork-fixture.sh <index.redb> <ledger> <name> <fork args...>
#   e.g.   capture-fork-fixture.sh .cache/index.redb 65290600 usdc-sac \
#            --contract CCW67TSZV3SSS2HXMBQ5JFGCKJNXKZM7UQUWUZPUTHXSTZLEO7SJMI75 \
#            --trustline G...:USDC:GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN
set -euo pipefail
db="$1"; at="$2"; name="$3"; shift 3
cd "$(dirname "$0")/../.."
rpc="${HAL_UPSTREAM_RPC:-https://mainnet.sorobanrpc.com}"
target/release/holders-at-ledger fork --db "$db" --ledger "$at" --upstream "$rpc" --out "fixtures/holders-at-ledger/fork/$name.json" "$@"
echo "fixtures/holders-at-ledger/fork/$name.json captured at ledger $at (upstream $rpc)"
