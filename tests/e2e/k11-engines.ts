// K11 (RB-040-02, RB-040-04): Firefox and WebKit windows follow navigation and scrolling within
// 300 ms (p95); properties that cannot be emulated are marked on the view. The tablet view turns
// Firefox (the installed one, RB-040-02's own end-to-end case), the mobile view WebKit; the
// desktop view leads over CDP (navigations, wheel scrolling, clicks). The replay times are the
// app's own counters (MCP `app_perf`), held to the budget by scripts/perf.sh --counters as
// docs/perf-budget.md does; the marks are each external view's `unsupported` in `views_list`,
// held to the engines' table (crates/rb-engine/src/emulation_report.rs): Firefox has no touch
// (the tablet's is marked), Playwright gives WebKit DPR 3, mobile and touch (the mobile view
// carries no mark). The Firefox replay's own counters per event kind and step go into the
// notes (RB-100-32), so a slow run names its expensive event.

import { join } from 'node:path';

import { measure, outcome } from './lib/case.ts';
import type { Case } from './lib/case.ts';
import { centreOf, clickAt, evaluateIn } from './lib/cdp.ts';
import { missingEngine, needSession, site } from './lib/context.ts';
import { pause, waitFor } from './lib/measure.ts';
import { runPerf, writePrivate } from './lib/perf.ts';
import { firefoxBreakdown } from './lib/replay-breakdown.ts';
import type { CounterSummary } from './lib/replay-breakdown.ts';
import type { Session } from './lib/session.ts';
import { cdpViews } from './lib/views.ts';

const BUDGET_MS = 300;
const ENGINES = { firefox: 'tablet', webkit: 'mobile' } as const;

interface Counters {
  counters?: CounterSummary[];
}

const countOf = (answer: Counters, name: string): number =>
  answer.counters?.find((counter) => counter.name === name)?.count ?? 0;

/** The leader's input: two navigations, wheel scrolling, clicks - with the pauses a person makes. */
async function lead(session: Session, scroll: string, latency: string): Promise<void> {
  const views = await cdpViews(session);
  try {
    const { cdp, leader } = views;
    const open = async (url: string) => {
      await cdp.call('Page.navigate', { url }, leader.session);
      await waitFor(
        async () => ((await evaluateIn(cdp, leader.session, `location.href === ${JSON.stringify(url)} && document.readyState === 'complete'`)) ? true : undefined),
        { timeoutMs: 30_000, stepMs: 100, what: `${url} in the leader` },
      );
    };
    await open(scroll);
    for (let i = 0; i < 60; i += 1) {
      const deltaY = Math.floor(i / 15) % 2 === 0 ? 120 : -120;
      await cdp.call('Input.dispatchMouseEvent', { type: 'mouseWheel', x: 300, y: 300, deltaX: 0, deltaY }, leader.session);
      await pause(100);
    }
    await open(latency);
    for (let i = 1; i <= 20; i += 1) {
      const point = await centreOf(cdp, leader.session, `[data-testid="t${i}"]`);
      if (point !== null) await clickAt(cdp, leader.session, point.x, point.y);
      await pause(250);
    }
  } finally {
    views.close();
  }
}

export const k11: Case = {
  id: 'K11',
  title: 'Firefox and WebKit follow',
  threshold: `replay p95 <= ${BUDGET_MS} ms per engine; unsupported properties marked`,
  project: 'e2e',
  needs: ['firefox', 'webkit'],
  jobs: ['RB-040-02', 'RB-040-04'],
  async run(ctx) {
    const session = needSession(ctx);
    const engines = await session.mcp.value<{ firefox?: { installed?: unknown[] } }>('engines_list');
    if ((engines.firefox?.installed ?? []).length === 0) return missingEngine(ctx, 'firefox', 'engines_list finds no installation');
    // By breakpoint: a view that changes its engine may come back with another id.
    const switched: string[] = [];
    try {
      for (const [engine, breakpoint] of Object.entries(ENGINES)) {
        const set = await session.mcp.call('views_set_engine', { target: breakpoint, engine });
        if (set.isError) return missingEngine(ctx, engine as 'firefox' | 'webkit', set.text.slice(0, 200));
        switched.push(breakpoint);
      }
      // Running, not only listed: a Firefox still starting misses the leader's first navigations
      // and stays on the old page, where no click replays (run 47527285340).
      const states = await waitFor(
        async () => {
          const now = await session.views();
          const found = Object.entries(ENGINES).map(([engine, breakpoint]) =>
            now.find((view) => view.breakpoint === breakpoint && view.engine === engine),
          );
          if (found.some((view) => view?.status === 'failed' || view?.status === 'unavailable')) return found;
          return found.every((view) => view?.status === 'running' && view.loading !== true) ? found : undefined;
        },
        { timeoutMs: 60_000, stepMs: 500, what: 'the Firefox and WebKit views running' },
      );
      const down = states.filter((view) => view?.status !== 'running');
      if (down.length > 0) {
        // The one that failed names the cause; another may only be still starting.
        const view = down.find((v) => v?.status === 'failed' || v?.status === 'unavailable') ?? down[0];
        return missingEngine(ctx, view?.engine as 'firefox' | 'webkit', `the ${view?.breakpoint} view is ${view?.status}`);
      }
      await session.mcp.value('app_perf', { reset: true });
      await lead(session, site(ctx, '/scroll.html'), site(ctx, '/latency.html'));
      const counters = await waitFor(
        async () => {
          const answer = await session.mcp.value<Counters>('app_perf');
          return countOf(answer, 'sync.replay.firefox') > 0 && countOf(answer, 'sync.replay.webkit') > 0 ? answer : undefined;
        },
        { timeoutMs: 30_000, stepMs: 500, what: 'replays into Firefox and WebKit counted' },
      ).catch(async (error: unknown) => {
        // Name the engine that never replayed (a view that did not start: WebKit not installed).
        const answer = await session.mcp.value<Counters>('app_perf');
        const counts = `firefox ${countOf(answer, 'sync.replay.firefox')}, webkit ${countOf(answer, 'sync.replay.webkit')}`;
        throw new Error(`${error instanceof Error ? error.message : String(error)} (replays: ${counts}; app-logs name a view that did not start)`);
      });
      const file = join(ctx.work, 'k11-app-perf.json');
      writePrivate(file, counters);
      const run = await runPerf(ctx, 'perf-k11', ['--runs', '0', '--clicks', '0', '--counters', file], await session.endpointAnswer());
      const k11 = (run.result?.k11 ?? {}) as { firefoxP95Ms?: number | null; webkitP95Ms?: number | null };
      const external = (await session.views()).filter((view) => view.engine === 'firefox' || view.engine === 'webkit');
      const marks = (breakpoint: string) => external.find((view) => view.breakpoint === breakpoint)?.unsupported ?? [];
      const marked = external.filter((view) => (view.unsupported ?? []).length > 0).map((view) => view.breakpoint);
      const asTable = marks('tablet').includes('touch') && marks('mobile').length === 0;
      const p95 = (value: number | null | undefined) => (typeof value === 'number' ? value : Number.NaN);
      const breakdown = firefoxBreakdown(counters.counters ?? []);
      for (const line of breakdown) ctx.log(line);
      return outcome([
        measure('Firefox replay p95', p95(k11.firefoxP95Ms), `<= ${BUDGET_MS} ms`, p95(k11.firefoxP95Ms) <= BUDGET_MS, 'ms'),
        measure('WebKit replay p95', p95(k11.webkitP95Ms), `<= ${BUDGET_MS} ms`, p95(k11.webkitP95Ms) <= BUDGET_MS, 'ms'),
        measure('views with marks', marked.join(', ') || 'none', 'tablet (touch in Firefox), not mobile (WebKit emulates it)', asTable),
      ], breakdown);
    } finally {
      for (const breakpoint of switched) {
        await session.mcp.call('views_set_engine', { target: breakpoint, engine: 'chromium' });
      }
    }
  },
};
