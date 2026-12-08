// The app under test (RB-099-02): the package scripts/e2e-windows.sh staged in a folder of its own
// on Windows (%LOCALAPPDATA%\rbrowser-e2e), run in the portable mode (the file `portable` beside
// rbrowser.exe puts every setting, the trust store and the instance files under `data\`,
// crates/rb-config/src/dirs.rs) so a run never touches the person's own rBrowser and starts from
// known settings. From WSL the Windows programs run through the interop, natively (Git Bash on
// the runner) directly; every spawn hides its console window (`windowsHide`). The Linux build
// (scripts/e2e-linux.sh, RB-097-05) is staged and run the same way on the Linux machine itself:
// one program, `rbrowser`, is the app and its command line, its processes come from /proc
// (lib/linux-procs.ts).

import { execFileSync, spawn } from 'node:child_process';
import type { ChildProcess } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import type { Mode } from './args.ts';
import { waitFor } from './measure.ts';
import type { WaitOptions } from './measure.ts';
import { killTree, linuxAppProcesses } from './linux-procs.ts';
import { McpClient } from './mcp.ts';

/** The file scripts/e2e-windows.sh writes into the folder it staged: only there is data wiped. */
export const STAGE_MARKER = '.rbrowser-e2e';

/**
 * The user settings of a run (`data\settings.json`): MCP and the CDP proxy on (the run drives
 * the app as a client would; mcp.allowEvaluate is cdp_endpoint's condition), the timing counters
 * on (K11), and off whatever would reach out or wait for a person (updates, the first-run wizard).
 * Trust is not in them: only the e2e project is trusted, by `trustProject` (K8 needs its local
 * origin); the untrusted project (K9) never is.
 */
export const SEED_SETTINGS = {
  version: 1,
  mcp: { enabled: true, allowEvaluate: true },
  cdp: { enabled: true },
  performance: { counters: true },
  updates: { enabled: false },
  ui: { firstRunWizard: false },
} as const;

export interface AppInstall {
  mode: Mode;
  dir: string;
  exe: string;
  com: string;
  data: string;
  instances: string;
}

export function installOf(dir: string, mode: Mode): AppInstall {
  // Linux has no console twin: `rbrowser` is a console program already (scripts/package-linux.sh).
  const linux = mode === 'linux';
  return {
    mode,
    dir,
    exe: join(dir, linux ? 'rbrowser' : 'rbrowser.exe'),
    com: join(dir, linux ? 'rbrowser' : 'rbrowser.com'),
    data: join(dir, 'data'),
    instances: join(dir, 'data', 'local', 'mcp'),
  };
}

/**
 * The portable mode on, `data\` emptied and the seeded settings written; with `devPlugins` (a
 * package whose plugins are unsigned, as e2e.yml builds it) `plugins.developmentMode` on, the one
 * way such a package's plugins load.
 */
export function prepareData(install: AppInstall, { devPlugins = false }: { devPlugins?: boolean } = {}): void {
  if (!existsSync(join(install.dir, STAGE_MARKER))) {
    throw new Error(`${install.dir} was not staged by scripts/e2e-windows.sh (no ${STAGE_MARKER}): its data stays`);
  }
  writeFileSync(join(install.dir, 'portable'), '');
  rmSync(install.data, { recursive: true, force: true });
  mkdirSync(install.data, { recursive: true });
  const settings = devPlugins ? { ...SEED_SETTINGS, plugins: { developmentMode: true } } : SEED_SETTINGS;
  writeFileSync(join(install.data, 'settings.json'), `${JSON.stringify(settings, null, 2)}\n`);
}

/**
 * A program of System32: by name on Windows and when WSL appends the Windows PATH, else at its
 * place under /mnt/c (WSL without `appendWindowsPath`, as scripts/run-windows.sh allows).
 */
export function system32(name: string): string {
  const mounted = `/mnt/c/Windows/System32/${name}`;
  return process.platform !== 'win32' && existsSync(mounted) ? mounted : name;
}

/** `path` as the app sees it: `wslpath -w` from WSL, unchanged natively and on Linux. */
export function windowsPath(path: string, mode: Mode): string {
  if (mode !== 'wsl') return path;
  return execFileSync('wslpath', ['-w', path], { encoding: 'utf8' }).trim();
}

export interface Ran {
  code: number | null;
  stdout: string;
  stderr: string;
}

/** Runs `rbrowser.com <args>` to its end (`init`, `--version`); fails after `timeoutMs`. */
export function runCom(install: AppInstall, args: readonly string[], timeoutMs = 120_000): Promise<Ran> {
  return new Promise((resolve, reject) => {
    const child = spawn(install.com, args, { cwd: install.dir, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
    let stdout = '';
    let stderr = '';
    child.stdout.on('data', (chunk: Buffer) => (stdout += chunk.toString('utf8')));
    child.stderr.on('data', (chunk: Buffer) => (stderr += chunk.toString('utf8')));
    const timer = setTimeout(() => {
      child.kill();
      reject(new Error(`rbrowser.com ${args[0] ?? ''}: no end in ${timeoutMs} ms`));
    }, timeoutMs);
    child.on('error', (error) => {
      clearTimeout(timer);
      reject(error);
    });
    child.on('close', (code) => {
      clearTimeout(timer);
      resolve({ code, stdout, stderr });
    });
  });
}

/**
 * Starts rBrowser on the project `projectWin` (a Windows path), detached: from WSL through
 * `cmd.exe /c start` from C: (as scripts/run-windows.sh does), natively as a detached child.
 * Every bundled plugin is installed at this start (the SEO check of K8, the panels of M7).
 */
export function startApp(install: AppInstall, projectWin: string): void {
  const args = ['--project', projectWin, '--install-all-bundled-plugins'];
  if (install.mode === 'wsl') {
    const exe = windowsPath(install.exe, 'wsl');
    // `start ""`: the empty title, as an empty argument (the interop quotes it).
    spawn(system32('cmd.exe'), ['/d', '/c', 'start', '', exe, ...args], {
      cwd: install.dir,
      detached: true,
      stdio: 'ignore',
      windowsHide: true,
    }).unref();
    return;
  }
  spawn(install.exe, args, { cwd: install.dir, detached: true, stdio: 'ignore', windowsHide: true }).unref();
}

/** `rbrowser.com mcp --project <projectWin>` and a client on its stdio (not yet initialized). */
export function spawnMcp(install: AppInstall, projectWin: string): { client: McpClient; child: ChildProcess } {
  const child = spawn(install.com, ['mcp', '--project', projectWin], {
    cwd: install.dir,
    windowsHide: true,
    stdio: ['pipe', 'pipe', 'ignore'],
  });
  return { client: new McpClient(child.stdin, child.stdout), child };
}

/** Ends the process tree of `pid` (the app the run started, by the pid of its instance file). */
export function stopPid(pid: number, mode: Mode): void {
  if (mode === 'linux') {
    killTree(pid);
    return;
  }
  try {
    execFileSync(system32('taskkill.exe'), ['/PID', String(pid), '/T', '/F'], { stdio: 'ignore', windowsHide: true });
  } catch {
    // Gone already.
  }
}

/** The rows of `tasklist /FO CSV /NH`: one per process. */
export function taskCount(csv: string): number {
  return csv.split(/\r?\n/).filter((line) => line.startsWith('"')).length;
}

/**
 * How many rbrowser.exe processes run on Windows, or the Linux app's `rbrowser` processes
 * (scripts/perf.sh sums their memory).
 */
export function rbrowserProcesses(mode: Mode): number {
  if (mode === 'linux') return linuxAppProcesses();
  const csv = execFileSync(system32('tasklist.exe'), ['/FI', 'IMAGENAME eq rbrowser.exe', '/FO', 'CSV', '/NH'], {
    encoding: 'utf8',
    windowsHide: true,
  });
  return taskCount(csv);
}

/** `data\trust.json` as crates/rb-config/src/trust/mod.rs writes it. */
interface TrustStore {
  version: number;
  records: { root: string; hash: string; decidedAt: string; origins: string[]; originsRecorded: boolean }[];
}

/**
 * Trusts the project at `root` (as rbrowser.exe opens it) as a person does in the trust dialog:
 * a record of `data\trust.json` with the project's own `origins` (`scheme://host:port`, RB-100-16)
 * - which the plugins' `http` may then fetch on a local address (K8's SEO check on the fixture
 * server). The hash is that of a project without a protected part (`.rbrowser/flows/` ...,
 * request headers; crates/rb-config/src/trust/hash.rs): empty. A project with one stays untrusted,
 * which the case that needs the trust checks (`project_info`).
 */
export function trustProject(install: AppInstall, root: string, origins: readonly string[], now = new Date()): void {
  const file = join(install.data, 'trust.json');
  const store: TrustStore = existsSync(file)
    ? (JSON.parse(readFileSync(file, 'utf8')) as TrustStore)
    : { version: 1, records: [] };
  store.records = store.records.filter((record) => record.root !== root);
  store.records.push({
    root,
    hash: '',
    decidedAt: now.toISOString().replace(/\.\d{3}Z$/, 'Z'),
    origins: [...new Set(origins)].sort(),
    originsRecorded: true,
  });
  writeFileSync(file, `${JSON.stringify(store, null, 2)}\n`);
}

/**
 * Waits until no more rbrowser.exe run than `atMost` (those before the session): `taskkill /T /F`
 * returns before the app and its CEF processes are gone, and K3 sums the memory of every one
 * (RB-100-25). Throws with the count left after the deadline.
 */
export async function settleProcesses(
  count: () => number,
  atMost: number,
  options: Pick<WaitOptions, 'timeoutMs' | 'stepMs'> = { timeoutMs: 30_000, stepMs: 250 },
): Promise<number> {
  let left = 0;
  let counted = false;
  try {
    return await waitFor(
      async () => {
        counted = false;
        left = count();
        counted = true;
        return left <= atMost ? left : undefined;
      },
      { ...options, what: 'the session ending' },
    );
  } catch (error) {
    // Only the deadline is reworded; a count that failed (tasklist) keeps its own cause.
    if (!counted) throw error;
    throw new Error(`${left} rbrowser.exe still run (${atMost} before the session) ${options.timeoutMs} ms after it ended`);
  }
}

/**
 * Copies the staged app's own log folder (`data\local\logs`) to `dest`, emptied first so no
 * earlier run's log passes for this one's; answers the files copied.
 */
export function copyAppLogs(install: AppInstall, dest: string): number {
  rmSync(dest, { recursive: true, force: true });
  const logs = join(install.data, 'local', 'logs');
  if (!existsSync(logs)) return 0;
  mkdirSync(dest, { recursive: true });
  cpSync(logs, dest, { recursive: true });
  return readdirSync(logs, { recursive: true, withFileTypes: true }).filter((entry) => entry.isFile()).length;
}
