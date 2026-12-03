// SPDX-License-Identifier: Apache-2.0
import type { ReactNode } from "react";

export const Row = ({ word, title, detail }: { word: string; title: string; detail: string }) => (
  <li className="grid grid-cols-1 gap-x-4 gap-y-1 border-b border-line px-4 py-3 last:border-b-0 md:grid-cols-[10rem_minmax(0,1fr)]">
    <p className="min-w-0 break-words text-base font-semibold text-ink tabular">{word}</p>
    <div className="min-w-0">
      <p className="text-sm font-medium text-ink">{title}</p>
      <p className="mt-0.5 break-words text-sm text-ink-2">{detail}</p>
    </div>
  </li>
);

export const Panel = ({ title, children }: { title: string; children: ReactNode }) => (
  <section className="mt-6">
    <h2 className="mb-2 text-base font-semibold text-ink">{title}</h2>
    <div className="overflow-hidden rounded-md border border-line bg-surface">{children}</div>
  </section>
);
