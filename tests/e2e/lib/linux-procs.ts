// The app's processes on Linux (RB-097-05), read from /proc: what tasklist and taskkill do for
// the Windows app. One program, `rbrowser`, is the browser and every CEF subprocess
// (`--type=zygote`, `renderer`, ...), so the app's processes are those named `rbrowser` - all but
// `rbrowser mcp`, the run's own MCP forwarder, which is no part of the app (on Windows it is
// rbrowser.com, another name). The decisions are pure and tested; the reads are thin.

import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

/** The program's process name (`comm`, at most 15 bytes: `rbrowser` fits). */
const APP_COMM = 'rbrowser';
const PROC = '/proc';

export interface StatLine {
  pid: number;
  comm: string;
  ppid: number;
}

/** A process as /proc names it: its parent, its name and its arguments. */
export interface ProcEntry extends StatLine {
  args: string[];
}

/**
 * The pid, the name and the parent of a `/proc/<pid>/stat` line. The name stands in parentheses
 * and may hold spaces and parentheses itself: it ends at the last `)`.
 */
export function parseStat(line: string): StatLine | undefined {
  const open = line.indexOf(' (');
  const close = line.lastIndexOf(')');
  if (open <= 0 || close < open) return undefined;
  const pid = Number(line.slice(0, open));
  const fields = line.slice(close + 1).trim().split(/\s+/);
  const ppid = Number(fields[1]);
  if (!Number.isInteger(pid) || pid <= 0 || fields.length < 2 || !Number.isInteger(ppid)) return undefined;
  return { pid, comm: line.slice(open + 2, close), ppid };
}

/** The arguments of a `/proc/<pid>/cmdline`, NUL-separated. */
export function parseCmdline(text: string): string[] {
  return text.split('\0').filter((arg, index, all) => arg !== '' || index < all.length - 1);
}

/** Every process below `root` in `table` (children, their children, ...), not `root` itself. */
export function descendants(table: readonly { pid: number; ppid: number }[], root: number): number[] {
  const found = new Set<number>();
  const queue = [root];
  for (let parent = queue.shift(); parent !== undefined; parent = queue.shift()) {
    for (const entry of table) {
      if (entry.ppid === parent && entry.pid !== root && !found.has(entry.pid)) {
        found.add(entry.pid);
        queue.push(entry.pid);
      }
    }
  }
  return [...found];
}

/** How many of `processes` are the app: named `rbrowser`, not `rbrowser mcp`. */
export function appProcesses(processes: readonly { comm: string; args: readonly string[] }[]): number {
  return processes.filter((entry) => entry.comm === APP_COMM && entry.args[1] !== 'mcp').length;
}

function readText(file: string): string | undefined {
  try {
    return readFileSync(file, 'utf8');
  } catch {
    return undefined;
  }
}

/** Every process /proc shows now; one that ends while it is read is left out. */
export function procTable(): ProcEntry[] {
  const entries: ProcEntry[] = [];
  for (const name of readdirSync(PROC)) {
    if (!/^\d+$/.test(name)) continue;
    const stat = parseStat(readText(join(PROC, name, 'stat')) ?? '');
    if (stat === undefined) continue;
    entries.push({ ...stat, args: parseCmdline(readText(join(PROC, name, 'cmdline')) ?? '') });
  }
  return entries;
}

/** How many app processes run on this machine (scripts/perf.sh sums their memory). */
export function linuxAppProcesses(): number {
  return appProcesses(procTable());
}

/**
 * Ends `pid` and every process below it, as `taskkill /T /F` does: the tree is read first, since
 * a child whose parent is gone moves to another parent.
 */
export function killTree(pid: number): void {
  const tree = [pid, ...descendants(procTable(), pid)];
  for (const each of tree) {
    try {
      process.kill(each, 'SIGKILL');
    } catch {
      // Gone already.
    }
  }
}
