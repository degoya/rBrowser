// The scroll sync fixture (RB-020-04's end-to-end case): tests/fixtures/site/scroll.html with
// sections whose heights differ per breakpoint, an inner sidebar that scrolls on its own and a
// table that scrolls sideways. Wheel input in the leader - over the page, the sidebar and the
// table - must move the same thing in every other view: the page to the same section (the anchor
// mode, not the same pixels), the sidebar and the table by their own scroll positions.
// The anchor is the element at the top edge of the viewport, under the fixed bar
// (agent/src/scroll/anchor.ts), carried as the share of it above that edge: the leader stops
// with the section across its top edge, and every view must show that section there. A check
// against the bar's height would hold the anchor of the section above it to the wrong place.

import { measure, outcome } from './lib/case.ts';
import type { Case } from './lib/case.ts';
import { centreOf, evaluateIn } from './lib/cdp.ts';
import type { Cdp } from './lib/cdp.ts';
import { needSession, site } from './lib/context.ts';
import { pause, waitFor } from './lib/measure.ts';
import type { PageView } from './lib/views.ts';
import { cdpViews } from './lib/views.ts';

/** The section the leader scrolls to: across the top edge of the viewport in every view. */
const SECTION = '#s5';
/** How far past the edge the leader aims, so the hit test 1 px below it lands in the section. */
const PAST_EDGE = 24;
const RECT = `document.querySelector('${SECTION}').getBoundingClientRect()`;
const AT_EDGE = `(() => { const r = ${RECT}; return r.top <= 1 && r.bottom > 1; })()`;

async function wheel(cdp: Cdp, leader: PageView, x: number, y: number, deltaX: number, deltaY: number, times: number) {
  for (let i = 0; i < times; i += 1) {
    await cdp.call('Input.dispatchMouseEvent', { type: 'mouseWheel', x, y, deltaX, deltaY }, leader.session);
    await pause(50);
  }
}

/** Waits until the leader's page stops moving (two equal reads 100 ms apart). */
async function settled(cdp: Cdp, leader: PageView): Promise<void> {
  let last = Number.NaN;
  await waitFor(
    async () => {
      const y = await evaluateIn<number>(cdp, leader.session, 'scrollY');
      const still = y === last;
      last = y;
      return still ? true : undefined;
    },
    { timeoutMs: 3_000, stepMs: 100, what: 'the leader at rest' },
  ).catch(() => undefined);
}

/** Whether every other view satisfies `expression` within the deadline. */
async function followed(cdp: Cdp, others: PageView[], expression: string): Promise<boolean> {
  return waitFor(
    async () => {
      const all = await Promise.all(others.map((page) => evaluateIn<boolean>(cdp, page.session, expression)));
      return all.every(Boolean) ? true : undefined;
    },
    { timeoutMs: 5_000, stepMs: 100, what: expression },
  ).catch(() => false);
}

export const syncScroll: Case = {
  id: 'SYNC',
  title: 'Scroll sync: page, container, sideways',
  threshold: 'the section, the sidebar and the table follow in every view',
  project: 'e2e',
  needs: [],
  jobs: ['RB-020-04'],
  async run(ctx) {
    const session = needSession(ctx);
    await session.navigateAll(site(ctx, '/scroll.html'));
    const views = await cdpViews(session);
    try {
      const { cdp, leader, others } = views;
      // The page: wheel down until the section lies across the leader's top edge; each step
      // waits for the wheel's scroll to come to rest, so the next one does not overshoot.
      await waitFor(
        async () => {
          const top = await evaluateIn<number>(cdp, leader.session, `${RECT}.top`);
          if (top <= 0) return true;
          await wheel(cdp, leader, 400, 400, 0, Math.min(240, top + PAST_EDGE), 1);
          await settled(cdp, leader);
          return undefined;
        },
        { timeoutMs: 20_000, stepMs: 50, what: `${SECTION} at the top edge of the leader` },
      );
      const leaderAtEdge = await evaluateIn<boolean>(cdp, leader.session, AT_EDGE);
      const page = leaderAtEdge && (await followed(cdp, others, AT_EDGE));
      for (const view of [leader, ...others]) {
        const rect = await evaluateIn<{ top: number; bottom: number }>(cdp, view.session, `(() => { const r = ${RECT}; return { top: Math.round(r.top), bottom: Math.round(r.bottom) }; })()`);
        ctx.log(`${SECTION} in the view of width ${view.width}: top ${rect.top}, bottom ${rect.bottom}${view === leader ? ' (leader)' : ''}`);
      }
      // The sidebar: scrolls on its own.
      await evaluateIn(cdp, leader.session, "window.scrollTo({ top: 0, left: 0, behavior: 'instant' })");
      const sidebar = await centreOf(cdp, leader.session, '#sidebar');
      if (sidebar !== null) await wheel(cdp, leader, sidebar.x, sidebar.y, 0, 120, 4);
      const container = await followed(cdp, others, `document.querySelector('#sidebar').scrollTop > 0`);
      // The table: sideways.
      const table = await centreOf(cdp, leader.session, '#table-wrap');
      if (table !== null) await wheel(cdp, leader, table.x, table.y, 120, 0, 4);
      const sideways = await followed(cdp, others, `document.querySelector('#table-wrap').scrollLeft > 0`);
      return outcome([
        measure('page: same section in view', page, 'true', page),
        measure('sidebar scrolled', container, 'true', container),
        measure('table scrolled sideways', sideways, 'true', sideways),
      ]);
    } finally {
      views.close();
    }
  },
};
