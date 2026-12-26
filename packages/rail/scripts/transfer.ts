// SPDX-License-Identifier: Apache-2.0
// Moves the demo asset across and prints how long each step took, measured from submission.
//   transfer.ts to-evm 25        transfer.ts to-stellar 10
//   transfer.ts deliver to-evm 7   delivers burn 7 when an earlier run stopped halfway
// Needs the three signers running (scripts/signers.ts).
import { DIRECTIONS, type Direction, type StepInfo } from "../src/index.ts";
import { deliver, move } from "./move.ts";

const args = process.argv.slice(2);
const again = args[0] === "deliver";
const [direction, value] = again ? args.slice(1) : args;
if (!(DIRECTIONS as readonly string[]).includes(direction ?? "") || !value) throw new Error("usage: transfer.ts [deliver] to-evm|to-stellar AMOUNT|NONCE");
let start = Date.now();
const show = (s: StepInfo) =>
  console.log(`${((Date.now() - start) / 1000).toFixed(1).padStart(6)}s  ${s.name}${s.nonce ? ` as number ${s.nonce}` : ""}  ${s.hash ?? s.signers?.map((x) => x.slice(0, 8)).join(" + ") ?? ""}`);
if (again) await deliver(direction as Direction, BigInt(value), show);
else await move(direction as Direction, value, () => (start = Date.now()), show);
