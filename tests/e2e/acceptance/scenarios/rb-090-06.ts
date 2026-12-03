// RB-090-06 (docs/roadmap/jobs/090-06-security-review.md), finding S13: does a key an MCP client
// presses in a view (`press_key`, CDP `Input.dispatchKeyEvent`) reach rBrowser's own shortcuts?
// If it did, an agent could run the leader chords of commands MCP may not run. The probe is a
// harmless command with an effect MCP can read: `view.set_breakpoint.<n>` (`Ctrl+Shift+3`, the
// leader chord `Ctrl+Shift+Space V 2`) sets the active view to that breakpoint, which
// `views_list` shows - two different ones, so the second probe sees a change even after the
// first made one. Neither press may change any view's breakpoint.

import { measure, outcome } from '../../lib/case.ts';
import { waitFor } from '../../lib/measure.ts';
import { writeJson } from '../evidence.ts';
import { loadEverywhere } from '../steps.ts';
import type { AcceptanceContext, Scenario } from '../scenario.ts';

/** How long a shortcut that reached the app may take to show in `views_list`. */
const EFFECT_TIMEOUT_MS = 3_000;

interface View {
  id?: unknown;
  breakpoint?: unknown;
}

/** `view id -> breakpoint` of a `views_list` answer. */
export function breakpointsOf(views: readonly View[]): Map<string, string> {
  return new Map(views.map((view) => [String(view.id), String(view.breakpoint)]));
}

/** The views whose breakpoint differs between `before` and `after`. */
export function changed(before: ReadonlyMap<string, string>, after: ReadonlyMap<string, string>): string[] {
  return [...after].filter(([id, breakpoint]) => before.get(id) !== breakpoint).map(([id]) => id);
}

async function breakpoints(ctx: AcceptanceContext): Promise<Map<string, string>> {
  return breakpointsOf(await ctx.mcp.value<View[]>('views_list'));
}

/** Presses `keys` one after another, then waits up to the deadline for a breakpoint to change. */
async function probe(ctx: AcceptanceContext, label: string, keys: { key: string; modifiers?: string[] }[]): Promise<string[]> {
  const before = await breakpoints(ctx);
  for (const press of keys) {
    const answer = await ctx.mcp.call('press_key', press);
    ctx.log(`${label}: press_key ${JSON.stringify(press)} -> ${answer.isError ? 'error' : 'answered'}`);
  }
  return waitFor(
    async () => {
      const moved = changed(before, await breakpoints(ctx));
      return moved.length > 0 ? moved : undefined;
    },
    { timeoutMs: EFFECT_TIMEOUT_MS, stepMs: 250, what: `${label}: a breakpoint change` },
  ).catch(() => []);
}

export const rb09006: Scenario = {
  id: 'RB-090-06',
  title: 'Synthetic keys and the app shortcuts (S13)',
  covers: [
    'a direct shortcut pressed over MCP (Ctrl+Shift+3) does not run its command',
    'the leader chord pressed over MCP (Ctrl+Shift+Space V 2) does not run its command',
  ],
  ownerBoxes: ["the job's own Windows acceptance: the instance file's ACL and the portal on a real installation"],
  async run(ctx) {
    await loadEverywhere(ctx, `${ctx.origin}/index.html`);
    const direct = await probe(ctx, 'direct', [{ key: '3', modifiers: ['Control', 'Shift'] }]);
    const leader = await probe(ctx, 'leader', [
      { key: ' ', modifiers: ['Control', 'Shift'] },
      { key: 'V' },
      { key: '2' },
    ]);
    const files = [writeJson(ctx.out, 'shortcut-probe.json', { direct, leader })];
    return {
      ...outcome(
        [
          measure('views changed by Ctrl+Shift+3 over MCP', direct.length, '= 0', direct.length === 0),
          measure('views changed by the leader chord over MCP', leader.length, '= 0', leader.length === 0),
        ],
        ['a change would mean MCP reaches the app shortcuts (S13 High)'],
      ),
      files,
    };
  },
};
