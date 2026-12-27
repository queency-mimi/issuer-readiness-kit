// SPDX-License-Identifier: Apache-2.0
// The frame around every page: the name, the three things the project does, and the sample report.
import type { ReactNode } from "react";
import { Logo } from "./Logo.tsx";
import { ThemeToggle } from "./ui/kit";

export interface Tab {
  label: string;
  href: string;
  active: boolean;
}

const REPO = "https://github.com/queency-mimi/issuer-readiness-kit";

const Links = ({ tabs }: { tabs: Tab[] }) => (
  <>
    {tabs.map((t) => (
      <a
        key={t.href}
        href={t.href}
        aria-current={t.active ? "page" : undefined}
        className={`whitespace-nowrap rounded-sm px-3 py-1.5 text-sm transition-colors duration-[120ms] ease-settle active:translate-y-px ${t.active ? "bg-accent-wash font-medium text-accent" : "text-ink-2 hover:bg-sunken hover:text-ink"}`}
      >
        {t.label}
      </a>
    ))}
  </>
);

export function Shell({ tabs, children }: { tabs: Tab[]; children: ReactNode }) {
  return (
    <div className="flex min-h-[100dvh] flex-col bg-canvas text-ink">
      <a href="#main" onClick={(e) => (e.preventDefault(), document.getElementById("main")?.focus())} className="sr-only focus:not-sr-only focus:absolute focus:left-4 focus:top-3 focus:z-[var(--sik-z-toast)] focus:rounded-sm focus:bg-surface focus:px-3 focus:py-2 focus:shadow-2">
        Skip to content
      </a>
      <header className="sticky top-0 z-[var(--sik-z-header)] border-b border-line bg-canvas/90 backdrop-blur-md">
        <div className="mx-auto flex h-14 max-w-content items-center gap-6 px-4 sm:px-6 lg:px-8">
          <a href="#/" className="flex items-center gap-2.5 rounded-xs text-md font-semibold tracking-tight text-ink">
            <Logo />
            Counterfoil
          </a>
          <nav aria-label="Main" className="hidden items-center gap-1 md:flex">
            <Links tabs={tabs} />
          </nav>
          <div className="ml-auto flex items-center gap-4">
            <a href={REPO} className="hidden text-sm text-ink-2 hover:text-ink sm:block">
              Source code
            </a>
            <ThemeToggle />
          </div>
        </div>
        <nav aria-label="Main" className="flex gap-1 overflow-x-auto border-t border-line px-3 py-1.5 sm:px-5 md:hidden">
          <Links tabs={tabs} />
        </nav>
      </header>
      <main id="main" tabIndex={-1} className="mx-auto w-full max-w-content flex-1 px-4 pb-20 pt-8 outline-none sm:px-6 lg:px-8 lg:pt-12">
        {children}
      </main>
      <footer className="border-t border-line">
        <div className="mx-auto flex max-w-content flex-col gap-3 px-4 py-6 text-xs text-ink-3 sm:px-6 md:flex-row md:items-baseline md:justify-between lg:px-8">
          <p className="max-w-prose">
            Unaudited. This page holds no key and signs nothing. It only reads mainnet. DTC-shaped, not DTC-certified, and not affiliated with DTCC or the Stellar Development Foundation.
          </p>
          <p className="flex gap-4">
            <a href={REPO} className="text-ink-2 hover:text-ink">Source code</a>
            <span>Apache-2.0</span>
          </p>
        </div>
      </footer>
    </div>
  );
}
