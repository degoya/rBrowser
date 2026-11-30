// RB-099-30 (docs/roadmap/jobs/acceptance/099-30-plugin-http-hinter-basic-auth.md): Security Headers on an
// environment behind Basic auth. The agent project's environment `protected` is the guarded
// origin (127.0.0.1:18771, the fixture server's `basicAuth`); `headers_check` asks for its page
// and for the same page on the open origin. Which case runs follows from the guarded server's
// log: a request that carried the credential means one is stored for the environment (the
// owner stores it once in the agent instance, `Ctrl+Shift+Space E A`, the fixture's user and
// password of FIXTURE_CREDENTIAL) - then the findings are the page's, the same rules as on the
// open origin. Without a stored one, the answer reports the sign-in and no finding about the
// page's headers. Either way the open origin never sees an Authorization header. Both origins
// are local: the plugin reaches them only in a trusted workspace, so without the owner's one-time
// trust the scenario says so (skipped, the owner's step) instead of failing.

import { measure, outcome } from '../../lib/case.ts';
import type { Measurement } from '../../lib/report.ts';
import { writeJson } from '../evidence.ts';
import { findingsOf } from '../scenario.ts';
import { ADDRESS_REFUSED, needsTrust, workspaceTrusted } from '../steps.ts';
import type { Finding, Scenario } from '../scenario.ts';

const CHECK_TIMEOUT_MS = 120_000;
/**
 * The sign-in a check reports instead of the page ("sign-in required", a rule `auth-required`).
 * Not `401` or `WWW-Authenticate`: those are in the answer of the very bug, the 401's headers
 * taken for the page's.
 */
export const AUTH_RULE = /(sign-?in|log-?in|authentication|auth)[\s_-]*(is\s+)?required/i;

function rules(findings: readonly Finding[]): string[] {
  return [...new Set(findings.map((finding) => finding.rule ?? finding.id ?? '?'))].sort();
}

export const rb09930: Scenario = {
  id: 'RB-099-30',
  title: 'Security headers behind Basic auth',
  covers: [
    'with a stored credential: the headers of the page (status 200), not those of the 401',
    'without one: "sign-in required" and exactly 0 header findings about the page',
    'another origin than the environment\'s gets no Authorization',
  ],
  ownerBoxes: [
    'the workspace trust granted once for tests/fixtures/agent-project in the agent instance (the plugins reach the project\'s local origins only then; --dev-mcp grants none)',
    'the credential stored once for the environment `protected` (Ctrl+Shift+Space E A in the agent instance) - MCP can neither read nor set one',
    'the headers shown match those in the DevTools of the view (status 200)',
  ],
  async run(ctx) {
    if (!(await workspaceTrusted(ctx))) return needsTrust([]);
    const open = await ctx.mcp.call('headers_check', { url: `${ctx.origin}/index.html` }, CHECK_TIMEOUT_MS);
    const before = ctx.guardedRequests().length;
    const guarded = await ctx.mcp.call('headers_check', { url: `${ctx.guardedOrigin}/index.html` }, CHECK_TIMEOUT_MS);
    const asked = ctx.guardedRequests().slice(before);
    const withCredential = asked.filter((request) => request.authorized === true).length;
    const elsewhere = ctx.openRequests().filter((request) => request.authorization).length;
    const files = [
      writeJson(ctx.out, 'headers-open.json', open.value),
      writeJson(ctx.out, 'headers-guarded.json', guarded.value),
      writeJson(
        ctx.out,
        'guarded-requests.json',
        asked.map(({ method, path, authorization, authorized }) => ({ method, path, authorization, authorized })),
      ),
    ];
    if (ADDRESS_REFUSED.test(open.text) || ADDRESS_REFUSED.test(guarded.text)) {
      return needsTrust(files, 'the plugin\'s request was refused: the address is not public');
    }
    const openFindings = findingsOf(open.value);
    const guardedFindings = findingsOf(guarded.value);
    const aboutThePage = guardedFindings.filter((finding) => !AUTH_RULE.test(`${finding.rule ?? ''} ${finding.message ?? ''}`));
    const stored = withCredential > 0;
    const measurements: Measurement[] = [
      measure('open origin: headers_check', open.isError ? 'error' : 'answered', 'answered', !open.isError),
      measure('guarded origin: headers_check', guarded.isError ? 'error' : 'answered', 'answered', !guarded.isError),
      measure('guarded origin: requests of the check', asked.length, '>= 1', asked.length > 0),
      measure('open origin: requests with Authorization', elsewhere, '= 0', elsewhere === 0),
    ];
    if (stored) {
      const same = JSON.stringify(rules(aboutThePage)) === JSON.stringify(rules(openFindings));
      measurements.push(
        measure('stored credential: every request of the check carried it', `${withCredential} of ${asked.length}`, 'all', withCredential === asked.length),
        measure('stored credential: the rules found are the open page\'s', rules(aboutThePage).join(', '), rules(openFindings).join(', '), same),
      );
    } else {
      measurements.push(
        measure('no credential: the answer reports the sign-in', AUTH_RULE.test(guarded.text), '= true', AUTH_RULE.test(guarded.text)),
        measure('no credential: findings about the page\'s headers', aboutThePage.length, '= 0', aboutThePage.length === 0),
      );
    }
    return {
      ...outcome(measurements, [
        stored
          ? 'a credential is stored for `protected`: the stored-credential case ran'
          : 'no credential is stored for `protected`: the sign-in case ran (store one, then run again for the other case)',
        'read headers-guarded.json against headers-open.json',
      ]),
      files,
    };
  },
};
