#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# token-invariants only: format, lint, test, wasm build, census staleness, planted-bug matrix.
# Exits on the first failure. The whole repo: bash scripts/check.sh.
#
# Cold cache: the first run compiles soroban-env-host and stellar-xdr (measured on
# a 4-core machine under load: `cargo check` 12.5 min, first `cargo test` ~25 min,
# wasm release 3.5 min, mutant matrix ~17 builds of the subject crate). Do not abort it.
# Warm cache: a few minutes. Set SKIP_MUTANTS=1 to skip the matrix.
# EXTRAS_ONLY=1 skips fmt/clippy/test (scripts/check.sh has already run them workspace-wide).
set -euo pipefail
cd "$(dirname "$0")/../.."
pkgs=()
for c in crates/token-invariants-*/; do pkgs+=(-p "sik-$(basename "$c")"); done
if [ "${EXTRAS_ONLY:-0}" != 1 ]; then
  cargo fmt "${pkgs[@]}" -- --check
  cargo clippy "${pkgs[@]}" --all-targets -- -D warnings
  cargo test "${pkgs[@]}"
fi
cargo build -q -p sik-token-invariants-subject-min --target wasm32v1-none --profile release-wasm
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
cargo run -q -p sik-token-invariants-census -- analyze --fixtures fixtures/token-invariants/census --out "$out" >/dev/null
for f in census.json census.md; do
  diff -q "$out/$f" "fixtures/token-invariants/report/$f" >/dev/null \
    || { echo "fixtures/token-invariants/report/$f is stale: run bash scripts/token-invariants/census.sh --offline"; exit 1; }
done
if [ "${SKIP_MUTANTS:-0}" != 1 ]; then
  # The planted-bug builds are lint-checked too (each feature on its own), then run.
  for crate in min oz; do
    for f in $(grep -oE '^bug-[a-z0-9-]+' "crates/token-invariants-subject-$crate/Cargo.toml"); do
      cargo clippy -q --all-targets -p "sik-token-invariants-subject-$crate" --features "$f" -- -D warnings
    done
  done
  bash scripts/token-invariants/mutants.sh
fi
echo "check: ok"
