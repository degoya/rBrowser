// The acceptance runner (RB-099-33), started by scripts/agent-instance.sh with the Node of .nvmrc
// against the agent instance it started (the dev copy with --dev-mcp on the agent project):
//
//   node tests/e2e/acceptance/run.ts --list
//   node tests/e2e/acceptance/run.ts --scenario RB-099-28[,RB-099-30] --app <dev copy> \
//       --project <tests/fixtures/agent-project> [--out /var/tmp/rbrowser-session/acceptance]
//
// It serves the agent project on its two origins (18770 open, 18771 behind Basic auth), finds
// the instance by its MCP instance file in the dev copy's own data folder, speaks MCP through
// that copy's `rbrowser.com mcp` (never the person's install), runs each scenario and leaves its
// evidence in <out>/<job>/: the files of the scenario, steps.log, the instance's log excerpt
// rbrowser-log.txt, report.json and report.md. It never starts or stops the instance - the
// script does. Exit: 0 every scenario passed, 1 one failed, 2 the run could not start.

import { execFile, execFileSync, spawn } from 'node:child_process';
import type { ChildProcess } from 'node:child_process';
import { appendFileSync, existsSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

import { installOf, windowsPath } from '../lib/app.ts';
import { failed } from '../lib/case.ts';
import { findInstance } from '../lib/instance.ts';
import { McpClient } from '../lib/mcp.ts';
import { waitFor } from '../lib/measure.ts';
import { redact } from '../lib/report.ts';
import type { Outcome } from '../lib/report.ts';
import { startFixtureServer } from '../lib/server.ts';
import type { FixtureServer } from '../lib/server.ts';
import { parseAcceptanceArgs } from './args.ts';
import type { AcceptanceOptions } from './args.ts';
import { logExcerpt, prepareJobDir, renderReport, writeJson } from './evidence.ts';
import type { AcceptanceResult } from './evidence.ts';
import { FIXTURE_CREDENTIAL, GUARDED_PORT, OPEN_PORT } from './scenario.ts';
import type { AcceptanceContext, Scenario, ScenarioResult } from './scenario.ts';
import { listText, selectScenarios } from './scenarios.ts';

const ROOT = resolve(import.meta.dirname, '../../..');
/** A cold start of the instance: CEF, the bundled plugins, the views. */
const START_TIMEOUT_MS = 120_000;

async function servers(project: string): Promise<{ open: FixtureServer; guarded: FixtureServer }> {
  const options = {
    root: join(project, 'www'),
    // Kept like a real site's page, so a check reads the served source (RB-099-25).
    cacheControl: 'no-cache',
    mounts: [{ prefix: '/lazy-images/', dir: join(ROOT, 'tests/fixtures/lazy-images') }],
  };
  const open = await startFixtureServer({ ...options, ports: [OPEN_PORT] });
  try {
    const guarded = await startFixtureServer({ ...options, ports: [GUARDED_PORT], basicAuth: { ...FIXTURE_CREDENTIAL } });
    return { open, guarded };
  } catch (error) {
    await open.close();
    throw error;
  }
}

/** A Windows path the app answered, as WSL reads it. */
function local(path: string): string {
  return execFileSync('wslpath', ['-u', path], { encoding: 'utf8' }).trim();
}

async function runScenario(
  scenario: Scenario,
  base: Omit<AcceptanceContext, 'out' | 'log'>,
  options: AcceptanceOptions,
  logFile: string,
): Promise<AcceptanceResult> {
  const out = prepareJobDir(resolve(options.out), scenario.id);
  const steps = join(out, 'steps.log');
  writeFileSync(steps, '');
  const log = (line: string) => appendFileSync(steps, `${redact(line)}\n`);
  process.stdout.write(`==> ${scenario.id} ${scenario.title}\n`);
  const started = new Date();
  let result: ScenarioResult;
  try {
    result = await scenario.run({ ...base, out, log });
  } catch (error) {
    const message = redact(error instanceof Error ? error.message : String(error));
    log(`error: ${message}`);
    result = { ...failed(message), files: [] };
  }
  const files = [...result.files, 'steps.log'];
  if (existsSync(logFile)) {
    writeFileSync(join(out, 'rbrowser-log.txt'), logExcerpt(readFileSync(logFile, 'utf8')));
    files.push('rbrowser-log.txt');
  }
  const outcome: Outcome = {
    status: result.status,
    measurements: result.measurements,
    notes: result.notes,
    ...(result.error === undefined ? {} : { error: result.error }),
  };
  const report: AcceptanceResult = {
    job: scenario.id,
    title: scenario.title,
    started: started.toISOString(),
    durationMs: Date.now() - started.getTime(),
    covers: scenario.covers,
    ownerBoxes: scenario.ownerBoxes,
    files: [...files, 'report.json', 'report.md'],
    outcome,
  };
  writeJson(out, 'report.json', report);
  writeFileSync(join(out, 'report.md'), renderReport(report));
  process.stdout.write(`    ${outcome.status}${outcome.error === undefined ? '' : `: ${outcome.error}`} (${out})\n`);
  return report;
}

/** Windows' own curl, through WSL's interop: what the views reach, not what WSL reaches. */
const WINDOWS_CURL = '/mnt/c/Windows/System32/curl.exe';

/**
 * Whether Windows reaches `url` yet: WSL forwards a port it listens on to Windows' 127.0.0.1 only
 * once it has seen the listener, and a view that asks before gets ERR_CONNECTION_REFUSED (seen in
 * the agent runs of 0.9.9-pre.6). `undefined` until any HTTP status comes back.
 */
async function windowsReaches(url: string): Promise<true | undefined> {
  if (!existsSync(WINDOWS_CURL)) return true;
  // Asynchronous: the fixture servers answer on this process's event loop.
  const code = await new Promise<string>((done) => {
    execFile(
      WINDOWS_CURL,
      ['-s', '-o', 'NUL', '-w', '%{http_code}', '--max-time', '3', url],
      { cwd: '/mnt/c', encoding: 'utf8', timeout: 10_000 },
      (error, stdout) => done(error === null ? stdout.trim() : ''),
    );
  });
  return code !== '' && code !== '000' ? true : undefined;
}

async function run(options: AcceptanceOptions): Promise<number> {
  const scenarios = selectScenarios(options.scenarios);
  const install = installOf(resolve(options.app ?? ''), 'wsl');
  const bridge = existsSync(install.com) ? install.com : install.exe;
  const project = resolve(options.project ?? '');
  const projectWin = windowsPath(project, 'wsl');
  const { open, guarded } = await servers(project);
  let child: ChildProcess | undefined;
  try {
    for (const origin of [open.origin, guarded.origin]) {
      await waitFor(() => windowsReaches(`${origin}/`), {
        timeoutMs: START_TIMEOUT_MS,
        stepMs: 500,
        what: `Windows reaching ${origin}`,
      });
    }
    const instance = await waitFor(async () => findInstance(install.instances, projectWin), {
      timeoutMs: START_TIMEOUT_MS,
      stepMs: 500,
      what: `the agent instance's MCP instance file for ${projectWin}`,
    });
    process.stdout.write(`==> the agent instance runs (pid ${instance.pid})\n`);
    const forward = spawn(bridge, ['mcp', '--project', projectWin], {
      cwd: install.dir,
      windowsHide: true,
      stdio: ['pipe', 'pipe', 'ignore'],
    });
    child = forward;
    const mcp = new McpClient(forward.stdin, forward.stdout);
    await mcp.initialize();
    await waitFor(async () => ((await mcp.value<unknown[]>('views_list')).length > 0 ? true : undefined), {
      timeoutMs: START_TIMEOUT_MS,
      stepMs: 500,
      what: 'the first view',
    });
    const base = {
      mcp,
      origin: open.origin,
      guardedOrigin: guarded.origin,
      guardedRequests: () => guarded.requests(),
      openRequests: () => open.requests(),
      root: ROOT,
      project,
      local,
    };
    const logFile = join(install.dir, 'data', 'local', 'logs', 'rbrowser.log');
    const reports: AcceptanceResult[] = [];
    for (const scenario of scenarios) reports.push(await runScenario(scenario, base, options, logFile));
    const failedCount = reports.filter((report) => report.outcome.status === 'failed').length;
    process.stdout.write(`==> ${reports.length - failedCount} passed, ${failedCount} failed; evidence in ${resolve(options.out)}\n`);
    return failedCount === 0 ? 0 : 1;
  } finally {
    child?.stdin?.end();
    child?.kill();
    await Promise.all([open.close(), guarded.close()]);
  }
}

async function main(argv: readonly string[]): Promise<number> {
  let options: AcceptanceOptions;
  try {
    options = parseAcceptanceArgs(argv);
    if (!options.list) selectScenarios(options.scenarios);
  } catch (error) {
    process.stderr.write(`acceptance: ${error instanceof Error ? error.message : String(error)}\n`);
    return 2;
  }
  if (options.list) {
    process.stdout.write(`${listText()}\n`);
    return 0;
  }
  try {
    return await run(options);
  } catch (error) {
    process.stderr.write(`acceptance: ${redact(error instanceof Error ? error.message : String(error))}\n`);
    return 2;
  }
}

process.exitCode = await main(process.argv.slice(2));
