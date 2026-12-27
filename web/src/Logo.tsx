// SPDX-License-Identifier: Apache-2.0

/** The mark: a piece missing from one side, and the same piece on the other. The name beside it is the label. */
export function Logo() {
  return (
    <svg viewBox="0 0 512 512" className="h-7 w-7 shrink-0" aria-hidden focusable="false">
      <path className="fill-ink" d="M64 32H236V134A122 122 0 0 0 236 378V480H64A48 48 0 0 1 16 432V80A48 48 0 0 1 64 32Z" />
      <circle className="fill-accent" cx="374" cy="256" r="122" />
    </svg>
  );
}
