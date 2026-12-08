import { describe, expect, it } from 'vitest';

import { appProcesses, descendants, parseCmdline, parseStat } from './linux-procs.ts';

describe('parseStat', () => {
  it('reads the pid, the name and the parent of a /proc/<pid>/stat line', () => {
    expect(parseStat('4242 (rbrowser) S 1 4242 4242 0 -1 4194560 1234')).toEqual({ pid: 4242, comm: 'rbrowser', ppid: 1 });
  });

  it('takes the name up to the last parenthesis, spaces and parentheses included', () => {
    expect(parseStat('7 (a (b) c) R 3 7 7')).toEqual({ pid: 7, comm: 'a (b) c', ppid: 3 });
  });

  it('answers undefined for anything else', () => {
    expect(parseStat('')).toBeUndefined();
    expect(parseStat('x (y) S 1')).toBeUndefined();
    expect(parseStat('12 rbrowser S 1')).toBeUndefined();
  });
});

describe('parseCmdline', () => {
  it('splits /proc/<pid>/cmdline at its NUL bytes', () => {
    expect(parseCmdline('/opt/app/rbrowser\0mcp\0--project\0/p\0')).toEqual(['/opt/app/rbrowser', 'mcp', '--project', '/p']);
    expect(parseCmdline('')).toEqual([]);
  });
});

describe('descendants', () => {
  const table = [
    { pid: 1, ppid: 0 },
    { pid: 10, ppid: 1 },
    { pid: 11, ppid: 10 },
    { pid: 12, ppid: 10 },
    { pid: 13, ppid: 12 },
    { pid: 20, ppid: 1 },
  ];

  it('finds every process below the root, not the root itself', () => {
    expect(descendants(table, 10).sort((a, b) => a - b)).toEqual([11, 12, 13]);
  });

  it('is empty for a process without children or one not in the table', () => {
    expect(descendants(table, 20)).toEqual([]);
    expect(descendants(table, 99)).toEqual([]);
  });

  it('ends on a table with a loop', () => {
    expect(descendants([{ pid: 2, ppid: 3 }, { pid: 3, ppid: 2 }], 2)).toEqual([3]);
  });
});

describe('appProcesses', () => {
  it('counts the app and its CEF subprocesses, not the MCP forwarder or other programs', () => {
    const processes = [
      { comm: 'rbrowser', args: ['/opt/app/rbrowser', '--project', '/p'] },
      { comm: 'rbrowser', args: ['/opt/app/rbrowser', '--type=zygote'] },
      { comm: 'rbrowser', args: ['/opt/app/rbrowser', '--type=renderer'] },
      { comm: 'rbrowser', args: ['/opt/app/rbrowser', 'mcp', '--project', '/p'] },
      { comm: 'rbrowser-mcp', args: ['/opt/app/rbrowser-mcp'] },
      { comm: 'node', args: ['node', 'sidecar/dist/main.js'] },
    ];
    expect(appProcesses(processes)).toBe(3);
  });
});
