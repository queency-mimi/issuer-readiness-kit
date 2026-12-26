// SPDX-License-Identifier: Apache-2.0
// Runs one signer (`signers.ts 1`) or all three, on ports 7101 to 7103.
import { serve } from "../src/index.ts";
import { record, signers } from "./env.ts";

const only = process.argv[2] ? Number(process.argv[2]) : undefined;
signers(record()).forEach((s, i) => {
  if (only !== undefined && only !== i + 1) return;
  serve(s, 7101 + i, (line) => console.log(`[signer ${i + 1}] ${line}`));
  console.log(`[signer ${i + 1}] ${s.address} on http://127.0.0.1:${7101 + i}`);
});
