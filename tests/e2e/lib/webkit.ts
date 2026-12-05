// WebKit for K11 on a machine without it (`--install-webkit`, the windows-2025 runner of
// e2e.yml; RB-100-23): the staged package's own sidecar runs `playwright.install` - the pinned
// archive, its SHA-256 checked (sidecar/src/webkit/install.ts) - into the folder the app reads
// (`%LOCALAPPDATA%\rBrowser\ms-playwright`, crates/rb-sidecar/src/playwright.rs), as Update
// engines does. That folder is the person's own, which is why only the flag installs there.

import { spawn } from 'node:child_process';
import { join } from 'node:path';

import type { AppInstall } from './app.ts';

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

/** `%LOCALAPPDATA%\rBrowser\ms-playwright`, the app's default browsers folder on Windows. */
export function browsersPath(env: NodeJS.ProcessEnv): string {
  const local = env.LOCALAPPDATA;
  if (local === undefined || local === '') throw new Error('LOCALAPPDATA is not set');
  return join(local, 'rBrowser', 'ms-playwright');
}

/**
 * Installs WebKit with the package's Node and sidecar (natively only: from WSL the interop would
 * need the environment handed over); answers whether it was there already.
 */
export function installWebkit(install: AppInstall, timeoutMs = 600_000): Promise<boolean> {
  if (install.mode !== 'native') return Promise.reject(new Error('--install-webkit runs with --native only'));
  const node = join(install.dir, 'node', 'node.exe');
  const main = join(install.dir, 'sidecar', 'dist', 'main.js');
  const env = { ...process.env, PLAYWRIGHT_BROWSERS_PATH: browsersPath(process.env) };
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
