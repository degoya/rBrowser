// A lock between processes as a file that holds its owner's process id (RB-100-60): the panels'
// bundle tests take it around their `vite build` (vite.panel.ts `builtFiles`), so the plugins'
// one Vitest run, whose workers are separate processes, builds one panel at a time - as the
// members' runs one after the other did - and its peak memory stays one build's on WSL. Synchronous
// like the build it guards.

import { closeSync, openSync, readFileSync, rmSync, statSync, writeSync } from 'node:fs';

export interface FileLockOptions {
  /** How long to wait for another holder before giving up (default 10 minutes). */
  giveUpMs?: number;
  /** The step between two looks at the lock (default 100 ms). */
  stepMs?: number;
}

/** A lock file without a process id yet is its holder's between creating and writing it; one this
 *  old was left by a holder that died in between. */
const UNWRITTEN_STALE_MS = 60_000;

/** Blocks this thread for `ms`, as the synchronous build it waits for would. */
function sleep(ms: number): void {
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);
}

function alive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch (error) {
    // EPERM: the process is there, another user's.
    return (error as NodeJS.ErrnoException).code === 'EPERM';
  }
}

/** The lock's holder, `null` when the lock is gone, `undefined` while its id is not written. */
function holderOf(path: string): number | null | undefined {
  try {
    const text = readFileSync(path, 'utf8').trim();
    return /^\d+$/.test(text) ? Number(text) : undefined;
  } catch {
    return null;
  }
}

/** Whether the lock at `path` was left by a holder that is gone. */
function stale(path: string, holder: number | undefined): boolean {
  if (holder !== undefined) return !alive(holder);
  try {
    return Date.now() - statSync(path).mtimeMs > UNWRITTEN_STALE_MS;
  } catch {
    return false;
  }
}

/** Tries to create the lock with this process as its holder. */
function take(path: string): boolean {
  let fd: number;
  try {
    fd = openSync(path, 'wx');
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'EEXIST') return false;
    throw error;
  }
  try {
    writeSync(fd, String(process.pid));
  } finally {
    closeSync(fd);
  }
  return true;
}

/**
 * Runs `run` while this process holds the lock file `path`, waiting for another holder first;
 * a holder that is gone loses the lock. Two waiters that find the same stale lock at once may
 * both take it - one extra build at once after a crash, never a wrong result.
 */
export function withFileLock<T>(path: string, run: () => T, options: FileLockOptions = {}): T {
  const { giveUpMs = 600_000, stepMs = 100 } = options;
  const deadline = Date.now() + giveUpMs;
  while (!take(path)) {
    const holder = holderOf(path);
    if (holder === null) continue;
    if (stale(path, holder)) {
      rmSync(path, { force: true });
      continue;
    }
    if (Date.now() >= deadline) throw new Error(`the lock ${path} is held by process ${holder ?? '?'}; gave up after ${giveUpMs} ms`);
    sleep(stepMs);
  }
  try {
    return run();
  } finally {
    if (holderOf(path) === process.pid) rmSync(path, { force: true });
  }
}
