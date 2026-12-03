#!/usr/bin/env bash
# Runs sep41-core and sep57-trex against the shared testnet demo token and records the report in
# fixtures/testnet/token-invariants-run.json. Needs the operator key that `pnpm demo-token:deploy`
# wrote to the git-ignored .cache/. Testnet only; nothing prints the key. Do not run with `set -x`.
set -euo pipefail
cd "$(dirname "$0")/../.."

record=fixtures/testnet/demo-token.json
keys=.cache/testnet/demo-token.keys.json
[ -f "$keys" ] || { echo "missing $keys: run pnpm demo-token:deploy --force" >&2; exit 1; }

field() { node -p "JSON.parse(require('fs').readFileSync('$1','utf8'))$2"; }

TOKEN_INVARIANTS_OPERATOR_SECRET="$(field "$keys" .operator)" \
  cargo run -q -p sik-token-invariants-cli -- run \
    --pack sep41-core --pack sep57-trex \
    --network testnet \
    --contract "$(field "$record" .token.contractId)" \
    --registry "$(field "$record" .registry.contractId)" \
    --out fixtures/testnet/token-invariants-run.json
