// SPDX-License-Identifier: Apache-2.0
// Runs one signer (`signers.ts 1`) or all three, on ports 7101 to 7103.
import { serve } from "../src/index.ts";
import { localSigners, record } from "./env.ts";

const only = process.argv[2] ? Number(process.argv[2]) : undefined;
for (const { signer, port } of localSigners(record())) {
  const n = port - 7100;
  if (only !== undefined && only !== n) continue;
  serve(signer, port, (line) => console.log(`[signer ${n}] ${line}`));
  console.log(`[signer ${n}] ${signer.address} on http://127.0.0.1:${port}`);
}
