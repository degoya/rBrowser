// `npm run build:runtime` (RB-100-47): the shared panel runtime and every first-party panel built
// against it, in the one order that holds - each panel (`runtime: true` in its vite.config.ts)
// built once to learn the modules it takes, their union written to runtime/modules.json, the
// runtime built (its styles scan every panel's sources), then each panel built into its
// panel/dist (its panel.css keeps only what the runtime's lacks). A panel's own `npm run build`
// is enough while it takes no new module and names no new class; the bundle tests say when not.

import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const PLUGINS = resolve(HERE, '..', '..');
const VITE = join(PLUGINS, 'node_modules', 'vite', 'bin', 'vite.js');

/** The web packages of the first-party panels built against the runtime. */
export function runtimePanels(plugins = PLUGINS) {
  return readdirSync(plugins)
    .map((id) => join(plugins, id, 'web'))
    .filter((web) => existsSync(join(web, 'vite.config.ts')) && /\bruntime: true\b/.test(readFileSync(join(web, 'vite.config.ts'), 'utf8')))
    .sort();
}

function vite(cwd, args, env = {}) {
  const run = spawnSync(process.execPath, [VITE, 'build', ...args, '--logLevel', 'error'], { cwd, env: { ...process.env, ...env }, encoding: 'utf8', stdio: ['ignore', 'inherit', 'inherit'] });
  if (run.status !== 0) throw new Error(`vite build in ${cwd} failed`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const panels = runtimePanels();
  const scratch = mkdtempSync(join(tmpdir(), 'rb-panel-runtime-'));
  try {
    const list = join(scratch, 'modules.txt');
    writeFileSync(list, '');
    for (const web of panels) vite(web, ['--outDir', join(scratch, 'out'), '--emptyOutDir'], { RB_PANEL_RUNTIME_COLLECT: list });
    const keys = [...new Set(readFileSync(list, 'utf8').split('\n').filter(Boolean))].sort();
    writeFileSync(join(HERE, 'runtime', 'modules.json'), `${JSON.stringify(keys, null, 2)}\n`);
    console.log(`runtime/modules.json: ${keys.length} modules of ${panels.length} panels`);
    vite(HERE, ['--config', 'vite.runtime.config.ts']);
    for (const web of panels) vite(web, []);
    console.log('runtime/dist and every panel/dist built');
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}
