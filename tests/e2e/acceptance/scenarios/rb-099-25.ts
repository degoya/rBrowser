// RB-099-25 (docs/roadmap/jobs/archive/099-25-pruefergebnis-sichtbar.md): a plugin check gives
// findings. The HTML check (`checks_run` with plugins ['html-validate']) runs over the agent
// project's invalid.html in every view; measured: the plugin is loaded, every job of the run
// finished, and the run found errors - kept as findings.json. That a person's run from the
// palette opens the folded dock at the findings is a look at the window: the owner's.

import { measure, outcome } from '../../lib/case.ts';
import { writeJson } from '../evidence.ts';
import { findingsOf } from '../scenario.ts';
import { ADDRESS_REFUSED, loadEverywhere, needsTrust } from '../steps.ts';
import type { Scenario } from '../scenario.ts';

const CHECK_TIMEOUT_MS = 180_000;
const PLUGIN = 'html-validate';

interface Job {
  plugin?: string;
  state?: string;
  status?: string;
}

export const rb09925: Scenario = {
  id: 'RB-099-25',
  title: 'Plugin check: findings',
  covers: ['the HTML check over a page with errors answers its findings, every job done'],
  ownerBoxes: ['"Validate the HTML of every view" from the palette opens the folded dock at the findings'],
  async run(ctx) {
    const plugins = await ctx.mcp.value<{ plugins?: { id?: string; state?: string }[] }>('plugins_list');
    const state = plugins.plugins?.find((plugin) => plugin.id === PLUGIN)?.state ?? 'not installed';
    const url = `${ctx.origin}/invalid.html`;
    // The views load the page first, as a person's run from the palette checks the views' own
    // pages: the HTML check validates the view's served document, not a `url` given to checks_run.
    await loadEverywhere(ctx, url);
    ctx.log(`checks_run ${PLUGIN} over the views on ${url}`);
    const answer = await ctx.mcp.call('checks_run', { target: 'all', plugins: [PLUGIN] }, CHECK_TIMEOUT_MS);
    const files = [writeJson(ctx.out, 'checks-run.json', answer.value)];
    if (ADDRESS_REFUSED.test(answer.text)) {
      return needsTrust(files, 'the check\'s request for the page was refused: the address is not public');
    }
    const findings = findingsOf(answer.value);
    files.push(writeJson(ctx.out, 'findings.json', findings));
    const jobs = ((answer.value as { jobs?: Job[] } | null)?.jobs ?? []).filter((job) => typeof job === 'object' && job !== null);
    const unfinished = jobs.filter((job) => (job.state ?? job.status) !== 'done').length;
    const errors = findings.filter((finding) => finding.severity === 'error').length;
    return {
      ...outcome(
        [
          measure(`${PLUGIN} state`, state, 'active', state === 'active'),
          measure('checks_run', answer.isError ? 'error' : 'answered', 'answered', !answer.isError),
          measure('jobs', jobs.length, '>= 1', jobs.length > 0),
          measure('jobs not done', unfinished, '= 0', unfinished === 0),
          measure('findings', findings.length, '>= 1', findings.length > 0),
          measure('errors among them', errors, '>= 1 (duplicate id, stray end tag)', errors > 0),
        ],
        ['read findings.json: the duplicate id and the stray end tag of invalid.html are among them'],
      ),
      files,
    };
  },
};
