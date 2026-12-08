// The consent-check panel in the sandboxed frame, loaded by e2e.mjs and by the panel's accessibility test
// (src/a11y/panelA11y.ts, RB-090-08): its check of a shop page: a script and a cookie before consent, more after "Reject all" - the panel's own test fixture, which Node
// loads as TypeScript.
import { ANSWER } from '../../../../consent-check/web/src/panel/answers.ts';

export default {
  title: 'Consent check',
  tooltip: '#run',
  answer: (call) => (call.tool === 'check' ? ANSWER : {}),
  /** A check run - the command's answer comes as its post - shows its phases as tabs; the
   * accessibility checks run on this state. */
  check: async (frame, expect, page) => {
    await frame.locator('#run').click();
    await page.evaluate((m) => window.send(m), { type: 'event', message: { type: 'checked', panel: 'consent-check', answer: ANSWER } });
    await frame.locator('#tabs [role="tab"]').first().waitFor({ timeout: 5000 });
    expect('consent-check: a check shows its phases', true);
  },
};
