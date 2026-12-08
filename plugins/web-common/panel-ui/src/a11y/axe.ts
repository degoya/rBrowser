// Runs axe-core over a mounted plugin panel (RB-090-08) with the WCAG 2.2 A and AA rules - the
// panel half of the shell's `ui/src/test/axe.ts`, one rule set for both.
//
// The tests run in happy-dom, which lays nothing out: `color-contrast` and `target-size` need real
// boxes. The panels' contrast is each panel's `contrast.test.ts` and the theme tokens'; both rules
// run with a layout in `scripts/e2e.mjs` (Chromium), which also checks the panels at 200 % text.

import axe from 'axe-core';

/** The rule sets RB-090-08 names: WCAG 2.0, 2.1 and 2.2, A and AA. */
export const WCAG_TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];

/** Rules that need a layout engine; see the head of this file. */
export const NEEDS_LAYOUT = ['color-contrast', 'target-size'];

/** One violation, short enough to read in a failed assertion. */
export interface Violation {
  rule: string;
  help: string;
  targets: string[];
}

/** The WCAG violations axe finds in `root` (the document's body when left out). */
export async function axeViolations(root: Element = document.body): Promise<Violation[]> {
  const result = await axe.run(root, {
    runOnly: { type: 'tag', values: WCAG_TAGS },
    rules: Object.fromEntries(NEEDS_LAYOUT.map((rule) => [rule, { enabled: false }])),
    resultTypes: ['violations'],
  });
  return result.violations.map((violation) => ({
    rule: violation.id,
    help: violation.help,
    targets: violation.nodes.map((node) => node.target.join(' ')),
  }));
}
