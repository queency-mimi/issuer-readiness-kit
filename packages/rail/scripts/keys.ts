// SPDX-License-Identifier: Apache-2.0
// Creates the testnet keys if there are none, and prints the public address that needs testnet MON.
import { evmAddress, keys } from "./env.ts";

console.log(`Send testnet MON to the deployer: ${evmAddress(keys().evm.deployer)}`);
