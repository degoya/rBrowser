// WebKit for K11 on a machine without it (`--install-webkit`, the windows-2025 runner of
// e2e.yml; RB-100-23): the staged package's own sidecar runs `playwright.install` - the pinned
// archive, its SHA-256 checked (sidecar/src/webkit/install.ts) - into the folder the app reads
// (`%LOCALAPPDATA%\rBrowser\ms-playwright`, crates/rb-sidecar/src/playwright.rs), as Update
// engines does. That folder is the person's own, which is why only the flag installs there. On
// Linux (scripts/e2e-linux.sh, RB-097-05) the folder is `$XDG_STATE_HOME/rBrowser/ms-playwright`
// (`~/.local/state` without it) and the Node is the package's `node/bin/node`; WebKit's system
// libraries are the machine's (`npx playwright install-deps webkit` on the CI runner).

import { spawn } from 'node:child_process';
import { join } from 'node:path';

import type { AppInstall } from './app.ts';
import type { Mode } from './args.ts';

const REQUEST_ID = 1;

/** The JSON-RPC line that asks the sidecar for WebKit. */
export function installRequest(): string {
  return `${JSON.stringify({ jsonrpc: '2.0', id: REQUEST_ID, method: 'playwright.install', params: { browser: 'webkit' } })}\n`;
}

/** The sidecar's answer to the request in `line`: undefined for any other line (progress, logs). */
export function installAnswer(line: string): { alreadyInstalled: boolean } | { error: string } | undefined {
  let message: { id?: unknown; result?: { alreadyInstalled?: unknown }; error?: { message?: unknown } };
  try {
    message = JSON.parse(line) as typeof message;
  } catch {
    return undefined;
  }
  if (message.id !== REQUEST_ID) return undefined;
  if (message.error !== undefined) return { error: String(message.error.message ?? 'no message') };
  return { alreadyInstalled: message.result?.alreadyInstalled === true };
}

/**
 * The app's default browsers folder: `%LOCALAPPDATA%\rBrowser\ms-playwright` on Windows; on Linux
 * `<base>/rBrowser/ms-playwright` with the base of rb-sidecar's `local_base` (`$XDG_STATE_HOME`,
 * else `$HOME/.local/state`).
 */
export function browsersPath(env: NodeJS.ProcessEnv, mode: Mode = 'native'): string {
  if (mode === 'linux') {
    const set = (value: string | undefined) => (value === undefined || value === '' ? undefined : value);
    const home = set(env.HOME);
    const base = set(env.XDG_STATE_HOME) ?? (home === undefined ? undefined : join(home, '.local', 'state'));
    if (base === undefined) throw new Error('neither XDG_STATE_HOME nor HOME is set');
    return join(base, 'rBrowser', 'ms-playwright');
  }
  const local = env.LOCALAPPDATA;
  if (local === undefined || local === '') throw new Error('LOCALAPPDATA is not set');
  return join(local, 'rBrowser', 'ms-playwright');
}

/** The package's own Node: `node\node.exe` on Windows, `node/bin/node` on Linux. */
export function packageNode(dir: string, mode: Mode): string {
  return mode === 'linux' ? join(dir, 'node', 'bin', 'node') : join(dir, 'node', 'node.exe');
}

/**
 * Installs WebKit with the package's Node and sidecar (natively or on Linux only: from WSL the
 * interop would need the environment handed over); answers whether it was there already.
 */
export function installWebkit(install: AppInstall, timeoutMs = 600_000): Promise<boolean> {
  if (install.mode === 'wsl') return Promise.reject(new Error('--install-webkit runs with --native or on Linux only'));
  const node = packageNode(install.dir, install.mode);
  const main = join(install.dir, 'sidecar', 'dist', 'main.js');
  const env = { ...process.env, PLAYWRIGHT_BROWSERS_PATH: browsersPath(process.env, install.mode) };
  return new Promise((resolve, reject) => {
    const child = spawn(node, [main], { cwd: install.dir, env, windowsHide: true, stdio: ['pipe', 'pipe', 'ignore'] });
    let rest = '';
    let settled = false;
    const finish = (error: Error | null, already = false) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      child.stdin.end();
      if (error === null) resolve(already);
      else reject(error);
    };
    const timer = setTimeout(() => {
      child.kill();
      finish(new Error(`the WebKit install took longer than ${timeoutMs} ms`));
    }, timeoutMs);
    child.on('error', (error) => finish(error));
    child.on('close', (code) => finish(new Error(`the sidecar ended (${code}) before it answered`)));
    child.stdout.on('data', (chunk: Buffer) => {
      const lines = (rest + chunk.toString('utf8')).split('\n');
      rest = lines.pop() ?? '';
      for (const line of lines) {
        const answer = installAnswer(line);
        if (answer === undefined) continue;
        if ('error' in answer) finish(new Error(`playwright.install: ${answer.error}`));
        else finish(null, answer.alreadyInstalled);
      }
    });
    child.stdin.write(installRequest());
  });
}
