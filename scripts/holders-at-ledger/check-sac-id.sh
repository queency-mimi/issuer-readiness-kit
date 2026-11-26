#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Cross-check HAL's SAC id derivation (hal_sources::decode::sac_contract_id) against stellar-cli.
# `stellar contract id asset` is computed locally; the --rpc-url is required by the CLI's argument
# parser but no request is needed for the derivation.
set -euo pipefail
p="Public Global Stellar Network ; September 2015"
for a in native USDC:GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN EURC:GDHU6WRG4IEQXM5NZ4BMPKOXHW76MZM4Y2IEMFDVXBSDP6SJY4ITNPP2; do
  printf '%s %s\n' "$a" "$(stellar contract id asset --asset "$a" --network-passphrase "$p" --rpc-url https://mainnet.sorobanrpc.com)"
done
