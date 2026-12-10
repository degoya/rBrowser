// @vitest-environment node
// The lock the panels' bundle tests take around their `vite build` (RB-100-60): one build at a
// time in a checkout, whichever worker of the plugins' one Vitest run asks.

import { existsSync, mkdtempSync, readFileSync, rmSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { withFileLock } from '../build-lock.ts';

/** A process id above every system's pid_max: no process has it. */
const GONE = 99_999_999;

let dir: string;
let lock: string;

beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), 'rb-build-lock-'));
  lock = join(dir, 'build.lock');
});

afterEach(() => {
  rmSync(dir, { recursive: true, force: true });
});

describe('withFileLock', () => {
  it('runs with the lock held by this process and gives it back', () => {
    const held = withFileLock(lock, () => readFileSync(lock, 'utf8'));
    expect(held).toBe(String(process.pid));
    expect(existsSync(lock)).toBe(false);
  });

  it('gives the lock back when the run throws', () => {
    expect(() =>
      withFileLock(lock, () => {
        throw new Error('build failed');
      }),
    ).toThrow('build failed');
    expect(existsSync(lock)).toBe(false);
  });

  it('waits for a living holder and gives up naming it', () => {
    writeFileSync(lock, String(process.pid));
    expect(() => withFileLock(lock, () => 'ran', { giveUpMs: 0 })).toThrow(`held by process ${process.pid}`);
    expect(readFileSync(lock, 'utf8')).toBe(String(process.pid));
  });

  it('takes over the lock of a process that is gone', () => {
    writeFileSync(lock, String(GONE));
    expect(withFileLock(lock, () => 'ran', { giveUpMs: 0 })).toBe('ran');
    expect(existsSync(lock)).toBe(false);
  });

  it('waits for a fresh lock without a holder yet, takes over an old one', () => {
    writeFileSync(lock, '');
    expect(() => withFileLock(lock, () => 'ran', { giveUpMs: 0 })).toThrow('held by process ?');
    const old = new Date(Date.now() - 120_000);
    utimesSync(lock, old, old);
    expect(withFileLock(lock, () => 'ran', { giveUpMs: 0 })).toBe('ran');
  });
});
