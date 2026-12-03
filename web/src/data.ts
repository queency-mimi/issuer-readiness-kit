// SPDX-License-Identifier: Apache-2.0
// The committed evidence packs, bundled at build time: the console works offline and shows exactly what
// `pnpm irk readiness` wrote. No figure is typed into the UI.
import benji from "../../fixtures/packs/benji/pack.json";
import cetes from "../../fixtures/packs/cetes/pack.json";
import demo from "../../fixtures/packs/demo/pack.json";
import usdy from "../../fixtures/packs/usdy/pack.json";
import type { EvidencePack, Line, Result, SectionId } from "../../packages/irk/src/pack/types.ts";

export type { EvidencePack, Line, Result, SectionId };

export const PACKS = { demo, usdy, benji, cetes } as unknown as Record<string, EvidencePack>;

export const TOKEN_NAMES: Record<string, string> = { demo: "Demo token (testnet)", usdy: "USDY (mainnet, read-only)", benji: "BENJI (mainnet, read-only)", cetes: "CETES (mainnet, read-only)" };

export const SECTION_NAMES: Record<SectionId, string> = { receive: "Wallets", invariants: "Token behaviour", controls: "Controls", "record-date": "Record date", dtc: "DTC requirements" };

export const count = (lines: Line[], result: Result): number => lines.filter((l) => l.result === result).length;
