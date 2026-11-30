// RB-099-31 (docs/roadmap/jobs/acceptance/099-31-screenshot-bilder-oben-fehlen.md): the images above the
// fold in a sitemap capture at the wide breakpoints. The agent project's page list
// (`pages.txt`: the lazy-images page, the start page and the reveal fixture) is captured with `sitemap_capture` in
// every breakpoint (1920 among them); the run is followed with `sitemap_status` to its end and
// its PNGs and run.json are kept. Measured: the run finished, no shot failed, one shot per page
// and breakpoint. Whether the top of each wide shot shows its images is the agent's look at the
// PNGs - and for the reveal-animation fixture of RB-099-31 (lazy-images/reveal.html), its hero too.

import { existsSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

import { measure, outcome } from '../../lib/case.ts';
import { waitFor } from '../../lib/measure.ts';
import { copyInto, writeJson } from '../evidence.ts';
import type { Scenario } from '../scenario.ts';

/** A small run: two pages, three breakpoints. */
const RUN_TIMEOUT_MS = 300_000;

/** `sitemap_status` (crates/rbrowser/src/sitemap/tool.rs `StatusAnswer`). */
interface Status {
  runId?: string;
  state?: string;
  progress?: { total?: number; done?: number; failed?: number };
  folder?: string;
}

export const rb09931: Scenario = {
  id: 'RB-099-31',
  title: 'Sitemap capture: images above the fold',
  covers: [
    'a sitemap capture at 1920 px (and the other breakpoints) finishes with every shot',
    'the shots show the images above the fold as well as below it (the agent looks at the PNGs)',
  ],
  ownerBoxes: [
    'the six reported cases on the owner\'s own site (1920 px twice, lg, xl): images above the fold in every shot',
    'the hero of the reveal-animation fixture (lazy-images/reveal.html in pages.txt) is not one colour',
  ],
  async run(ctx) {
    const started = await ctx.mcp.value<Status>('sitemap_capture', { url: 'pages.txt' }, 120_000);
    ctx.log(`sitemap capture ${started.runId ?? '?'} started`);
    const status = await waitFor(
      async () => {
        const now = await ctx.mcp.value<Status>('sitemap_status', started.runId === undefined ? {} : { runId: started.runId });
        return now.state === 'running' ? undefined : now;
      },
      { timeoutMs: RUN_TIMEOUT_MS, stepMs: 2_000, what: 'the sitemap capture' },
    );
    const files = [writeJson(ctx.out, 'sitemap-status.json', status)];
    const folder = status.folder === undefined ? undefined : ctx.local(status.folder);
    if (folder !== undefined && existsSync(folder)) {
      for (const name of readdirSync(folder, { recursive: true, encoding: 'utf8' })) {
        if (name.endsWith('.png') || name === 'run.json') {
          files.push(copyInto(ctx.out, join(folder, name), name.replaceAll(/[\\/]/g, '_')));
        }
      }
    } else {
      ctx.log(`the run's folder ${status.folder ?? '(none)'} is not readable here`);
    }
    const pngs = files.filter((file) => file.endsWith('.png'));
    const { total = 0, done, failed } = status.progress ?? {};
    return {
      ...outcome(
        [
          measure('state', status.state ?? 'unknown', 'finished', status.state === 'finished'),
          measure('failed shots', failed ?? null, '= 0', failed === 0),
          measure('shots done', done ?? null, `= ${total}`, total > 0 && done === total),
          measure('PNGs kept', pngs.length, `= ${total}`, total > 0 && pngs.length === total),
        ],
        ['look at the top of every 1920 shot: the images above the fold are there'],
      ),
      files,
    };
  },
};
