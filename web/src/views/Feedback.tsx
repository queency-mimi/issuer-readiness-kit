// SPDX-License-Identifier: Apache-2.0
// The way to answer back. A link only: nothing is sent unless the visitor writes and submits it on GitHub.
const BODY = ["Your role (issuer, transfer agent, auditor, wallet, other):", "", "What did you need that this page did not show?", "", "What was wrong or hard to understand?", "", "This issue is public. Do not paste keys or anything private."].join("\n");

export const FEEDBACK_URL = `https://github.com/queency-mimi/issuer-readiness-kit/issues/new?${new URLSearchParams({ title: "Feedback on the asset check", body: BODY })}`;

export const Feedback = () => (
  <aside className="mt-8 rounded-md border border-line bg-surface p-4">
    <p className="text-sm font-medium text-ink">Missing something you need?</p>
    <p className="mt-1 text-sm text-ink-2">
      <a className="text-accent underline underline-offset-2" href={FEEDBACK_URL} target="_blank" rel="noreferrer">
        Tell us what this page should answer
      </a>
      . It opens a public issue on GitHub, which needs a GitHub account.
    </p>
  </aside>
);
