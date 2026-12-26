// SPDX-License-Identifier: Apache-2.0
// Watches the deployment and pauses it when a mint has no burn behind it. Unpausing is the owner's decision.
import { guard } from "./guard.ts";
import { record } from "./env.ts";

const log = (l: string) => console.log(`${new Date().toISOString()} ${l}`);
await guard(record(), log, () => log("watching both chains"));
process.exit(1);
