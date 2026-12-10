// The plugins' tests in one Vitest run (RB-100-60): `npm test` here, and the preflight's npm-plugins
// stage through it. Every member of the npm workspace (package.json `workspaces`) is a project
// through its own vitest.config.ts - its environment, setup, includes and timeouts unchanged - so
// `npm test` in a member still runs that member alone, and a failure names its project, the
// member's package name (`|rbrowser-plugin-color-picker-web| src/tile.test.ts`).
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vitest/config';

const PLUGINS = fileURLToPath(new URL('.', import.meta.url));

/** The workspace's members: its patterns (`*\/web`, `web-common`) against the folders with a
 *  package.json. Each is named by its config file, not by a glob, so a member without a
 *  vitest.config.ts stops the run (Vitest names the missing file) instead of dropping its tests. */
function members(): string[] {
  const { workspaces } = JSON.parse(readFileSync(join(PLUGINS, 'package.json'), 'utf8')) as { workspaces: string[] };
  return workspaces.flatMap((pattern) => {
    const [first = '', ...rest] = pattern.split('/');
    const names = first === '*' ? readdirSync(PLUGINS).filter((name) => name !== 'node_modules') : [first];
    return names.map((name) => [name, ...rest].join('/')).filter((member) => existsSync(join(PLUGINS, member, 'package.json')));
  });
}

/** The workers of the run: RB_JOBS (scripts/lib/jobs.sh), default 4. A panel's bundle test runs a
 *  whole `vite build` in a process of its own; those take a lock of the checkout
 *  (web-common/panel-ui/build-lock.ts, vite.panel.ts `builtFiles`), so one runs at a time, as in
 *  the members' runs one after the other, while the workers run the other tests beside it. */
function workers(): number {
  const jobs = Number(process.env.RB_JOBS ?? '4');
  return Number.isInteger(jobs) && jobs > 0 ? jobs : 4;
}

export default defineConfig({
  test: {
    projects: members().map((member) => `${member}/vitest.config.ts`),
    maxWorkers: workers(),
  },
});
