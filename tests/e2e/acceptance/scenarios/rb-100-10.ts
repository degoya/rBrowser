// RB-100-10 (docs/roadmap/jobs/archive/100-10-lighthouse-in-den-checks.md): Lighthouse in the
// checks. The views load the open origin's page, `checks_run` runs the plugin `lighthouse` over
// every view, and `lighthouse_reports` lists the runs before and after: each view's measurement
// is a run of its own, `<time>-v<view>`, with scores - the runs the Lighthouse bar under the views
// reads. The bar itself is a look at the window: the owner's.

import { measure, outcome } from '../../lib/case.ts';
import { waitFor } from '../../lib/measure.ts';
import type { Measurement } from '../../lib/report.ts';
import { writeJson } from '../evidence.ts';
import { loadEverywhere } from '../steps.ts';
import type { AcceptanceContext, Scenario } from '../scenario.ts';

/** Lighthouse takes 10 to 60 s per view; the checks run them one view after another or at once. */
export const LIGHTHOUSE_TIMEOUT_MS = 600_000;
/** A checks job's run id (plugins/lighthouse/src/run.rs `check_run_id`). */
export const CHECK_RUN = /^\d{8}-\d{6}-v(\d{1,10})$/;

interface Run {
  runId?: string;
  breakpoints?: { breakpoint?: string; scores?: Record<string, number | null> | null }[];
}

export interface LighthouseCheck {
  /** The `checks_run` answer, the views and the runs the checks added. */
  answer: { isError: boolean; text: string; value: unknown };
  views: number[];
  added: Run[];
  files: string[];
}

/** The plugin's tools register once the plugins loaded, a moment after the instance answers. */
const TOOLS_TIMEOUT_MS = 60_000;

async function runIds(ctx: AcceptanceContext): Promise<Run[]> {
  const list = await waitFor(
    async () => {
      // Until then the call is a JSON-RPC error ("tool not found"), a throw.
      const answer = await ctx.mcp.call('lighthouse_reports', { action: 'list' }).catch(() => undefined);
      return answer === undefined || answer.isError ? undefined : (answer.value as { runs?: Run[] });
    },
    { timeoutMs: TOOLS_TIMEOUT_MS, stepMs: 1_000, what: 'the tool lighthouse_reports' },
  );
  return list.runs ?? [];
}

/**
 * Loads `url` in every view, runs the checks with Lighthouse and lists the runs they added. With
 * `asked` the checks name the url (one job over every breakpoint): a view that waits for a sign-in
 * still shows its last page, which the checks of the views' own pages would measure.
 */
export async function lighthouseCheck(
  ctx: AcceptanceContext,
  url: string,
  prefix: string,
  asked = false,
): Promise<LighthouseCheck> {
  await loadEverywhere(ctx, url);
  const views = (await ctx.mcp.value<{ id?: unknown }[]>('views_list'))
    .map((view) => view.id)
    .filter((id): id is number => typeof id === 'number');
  const before = new Set((await runIds(ctx)).map((run) => run.runId));
  ctx.log(`checks_run lighthouse over ${views.length} view(s) on ${url}`);
  const answer = await ctx.mcp.call('checks_run', { target: 'all', plugins: ['lighthouse'], ...(asked ? { url } : {}) }, LIGHTHOUSE_TIMEOUT_MS);
  const added = (await runIds(ctx)).filter((run) => !before.has(run.runId));
  const files = [
    writeJson(ctx.out, `${prefix}-checks-run.json`, answer.value ?? answer.text),
    writeJson(ctx.out, `${prefix}-runs-added.json`, added),
  ];
  return { answer, views, added, files };
}

/** One run per view, named `-v<view>`, each with a score. */
export function runMeasurements(check: LighthouseCheck): Measurement[] {
  const perView = check.views.map((view) => {
    const run = check.added.find((found) => CHECK_RUN.exec(found.runId ?? '')?.[1] === String(view));
    const scores = run?.breakpoints?.flatMap((entry) => Object.values(entry.scores ?? {})) ?? [];
    const scored = scores.some((score) => typeof score === 'number');
    return measure(`view ${view}: run with scores`, run?.runId ?? 'none', '<time>-v<view>, scored', scored);
  });
  return [
    measure('checks_run', check.answer.isError ? 'error' : 'answered', 'answered', !check.answer.isError),
    measure('check runs added', check.added.length, `= ${check.views.length} (one per view)`, check.added.length === check.views.length),
    ...perView,
  ];
}

export const rb10010: Scenario = {
  id: 'RB-100-10',
  title: 'Lighthouse in the checks',
  covers: [
    'a checks run with Lighthouse saves one run per view, <time>-v<view>, with scores',
    'the runs are the ones the Lighthouse bar under the views reads (lighthouse_reports)',
  ],
  ownerBoxes: ['after "Run checks" the Lighthouse bar shows under every Chromium view'],
  async run(ctx) {
    const check = await lighthouseCheck(ctx, `${ctx.origin}/index.html`, 'open');
    return {
      ...outcome(runMeasurements(check), ['read open-runs-added.json: one run per view with its scores']),
      files: check.files,
    };
  },
};
