// SPDX-License-Identifier: Apache-2.0
// The demo desk: lets a visitor start a small fixed transfer between the project's own testnet accounts and follow it.
// One at a time, limited per hour, refused while the rail is paused. No Node or chain imports: the web page
// takes its types from here.

export const DIRECTIONS = ["to-evm", "to-stellar"] as const;
export type Direction = (typeof DIRECTIONS)[number];
export type StepName = "burned" | "approved" | "arrived" | "final" | "proven";

export interface StepInfo {
  name: StepName;
  hash?: string;
  nonce?: string;
  signers?: string[];
}
export interface Step extends StepInfo {
  /** Since the burn was submitted. */
  ms: number;
}

export interface Transfer {
  id: number;
  direction: Direction;
  amount: string;
  state: "running" | "done" | "failed";
  /** Since the burn was submitted; null until then. Stops at arrival. */
  ms: number | null;
  steps: Step[];
  error?: string;
}

export interface DeskStatus {
  amount: string;
  /** Why no transfer can start now, or null. */
  closed: string | null;
  current: Transfer | null;
  /** Finished since the server started, newest first. */
  recent: Transfer[];
}

/** Runs one transfer. `started` marks the moment the burn leaves the machine. */
export type Move = (direction: Direction, amount: string, started: () => void, step: (s: StepInfo) => void) => Promise<void>;

export interface DeskOptions {
  move: Move;
  amount: string;
  perHour: number;
  now?: () => number;
  log?: (line: string) => void;
  onDone?: (t: Transfer) => void;
}

const HOUR = 3_600_000;

export function makeDesk({ move, amount, perHour, now = Date.now, log = () => {}, onDone }: DeskOptions) {
  const all: { transfer: Transfer; begun: number; submitted: number | null }[] = [];
  let paused: string | null = null;

  const view = ({ transfer: t, submitted }: (typeof all)[number]): Transfer => {
    const arrived = t.steps.find((s) => s.name === "arrived");
    return { ...t, steps: [...t.steps], ms: arrived ? arrived.ms : t.state === "running" && submitted !== null ? now() - submitted : t.ms };
  };
  const running = () => all.find((e) => e.transfer.state === "running");
  const closed = (): string | null => {
    if (paused) return paused;
    if (all.filter((e) => now() - e.begun < HOUR).length >= perHour) return `The demo is limited to ${perHour} transfers an hour. Try again later.`;
    return null;
  };

  return {
    pause(reason: string) {
      paused = reason;
    },
    status: (): DeskStatus => {
      const current = running();
      return { amount, closed: closed(), current: current ? view(current) : null, recent: all.filter((e) => e.transfer.state !== "running").slice(-20).reverse().map(view) };
    },
    get: (id: number): Transfer | null => {
      const e = all[id - 1];
      return e ? view(e) : null;
    },
    /** Stellar's validators confirmed a burn, minutes after its tokens arrived. */
    proven(burn: string, hash: string) {
      const e = all.find((x) => x.transfer.steps.some((s) => s.name === "burned" && s.hash === burn));
      if (!e || e.submitted === null || e.transfer.steps.some((s) => s.name === "proven")) return;
      e.transfer.steps.push({ name: "proven", hash, ms: now() - e.submitted });
    },
    /** The new transfer, or why it did not start. */
    start(direction: Direction): Transfer | string {
      const no = closed();
      if (no) return no;
      if (running()) return "Another transfer is on its way. Wait for it to arrive.";
      const entry = { transfer: { id: all.length + 1, direction, amount, state: "running", ms: null, steps: [] } as Transfer, begun: now(), submitted: null as number | null };
      all.push(entry);
      const t = entry.transfer;
      const elapsed = () => (entry.submitted === null ? null : now() - entry.submitted);
      void (async () => {
        try {
          await move(direction, amount, () => (entry.submitted = now()), (s) => t.steps.push({ ...s, ms: elapsed() ?? 0 }));
          t.ms = elapsed();
          t.state = "done";
        } catch (e) {
          log(`transfer ${t.id} failed: ${(e as Error).message}`);
          t.ms = elapsed();
          const burn = t.steps.find((s) => s.name === "burned");
          // Provider messages can carry endpoint URLs, so they stay in the log.
          t.error = !burn
            ? "The transfer did not start. Nothing left the sending chain as far as we could see."
            : t.steps.some((s) => s.name === "arrived")
              ? "The tokens arrived, but the last check did not finish."
              : `The burn is recorded as number ${burn.nonce}, but the tokens have not arrived yet. They are not lost: the same burn can still be delivered.`;
          t.state = "failed";
        }
        onDone?.(view(entry));
      })();
      return view(entry);
    },
  };
}

export type Desk = ReturnType<typeof makeDesk>;
