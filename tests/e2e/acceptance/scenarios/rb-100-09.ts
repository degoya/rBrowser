// RB-100-09 (docs/roadmap/jobs/archive/100-09-lighthouse-hinter-basic-auth.md): Lighthouse
// behind Basic auth. The views load the guarded origin's page (environment `protected`), the
// checks run Lighthouse over them, and the guarded server's log says whether Lighthouse's own
// browser sent the stored credential. With one stored (the owner's one-time step, as for
// RB-099-30) every view gets a scored run; without one the checks name the sign-in. The open
// origin never sees an Authorization header meanwhile.

import { measure, outcome } from '../../lib/case.ts';
import { lighthouseCheck } from './rb-100-10.ts';
import { needsTrust, workspaceTrusted } from '../steps.ts';
import type { Scenario } from '../scenario.ts';

/** The checks' failure for a page that asks for a sign-in (plugins/lighthouse/locales/en.json). */
const SIGN_IN = /sign[- ]?in/i;

export const rb10009: Scenario = {
  id: 'RB-100-09',
  title: 'Lighthouse behind Basic auth',
  covers: [
    'with a stored credential: Lighthouse measures the guarded page, a scored run per view',
    'without one: the checks name the sign-in instead of 0 findings',
    'the open origin gets no Authorization',
  ],
  ownerBoxes: [
    'the workspace trust granted once for tests/fixtures/agent-project in the agent instance (the sidecar opens the project\'s local origins only then)',
    'the credential stored once for the environment `protected` (Ctrl+Shift+Space E A in the agent instance)',
    'the owner\'s staging environment: scores under the views after "Run checks"',
  ],
  async run(ctx) {
    if (!(await workspaceTrusted(ctx))) return needsTrust([]);
    const guardedBefore = ctx.guardedRequests().length;
    const openBefore = ctx.openRequests().length;
    const check = await lighthouseCheck(ctx, `${ctx.guardedOrigin}/index.html`, 'guarded', true);
    const asked = ctx.guardedRequests().slice(guardedBefore);
    const authorized = asked.filter((request) => request.authorized === true).length;
    const elsewhere = ctx.openRequests().slice(openBefore).filter((request) => request.authorization).length;
    const stored = authorized > 0;
    // One job over every breakpoint: its run carries no view (`<time>`), one breakpoint per view.
    const scored = check.added.flatMap((run) => run.breakpoints ?? []).filter((entry) =>
      Object.values(entry.scores ?? {}).some((score) => typeof score === 'number'),
    ).length;
    const measurements = stored
      ? [measure('breakpoints measured with scores', scored, `= ${check.views.length}`, scored === check.views.length)]
      : [measure('the checks name the sign-in', SIGN_IN.test(check.answer.text), 'true', SIGN_IN.test(check.answer.text))];
    return {
      ...outcome(
        [
          measure('guarded requests with the credential', authorized, stored ? '>= 1' : '0 (none stored)', true),
          ...measurements,
          measure('open origin: requests with Authorization', elsewhere, '= 0', elsewhere === 0),
        ],
        [stored ? 'a credential is stored: the measured case ran' : 'no credential stored for `protected`: the sign-in case ran'],
      ),
      files: check.files,
    };
  },
};
