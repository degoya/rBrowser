import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import {
  SEED_SETTINGS,
  STAGE_MARKER,
  copyAppLogs,
  installOf,
  prepareData,
  settleProcesses,
  taskCount,
  trustProject,
  windowsPath,
} from './app.ts';

function staged(): string {
  const dir = mkdtempSync(join(tmpdir(), 'rbrowser-e2e-'));
  writeFileSync(join(dir, 'rbrowser.exe'), '');
  writeFileSync(join(dir, 'rbrowser.com'), '');
  writeFileSync(join(dir, STAGE_MARKER), '');
  return dir;
}

describe('installOf', () => {
  it('names the executables and the portable folders of a staged app', () => {
    const install = installOf('/c/app', 'native');
    expect(install).toMatchObject({
      dir: '/c/app',
      exe: join('/c/app', 'rbrowser.exe'),
      com: join('/c/app', 'rbrowser.com'),
      data: join('/c/app', 'data'),
      instances: join('/c/app', 'data', 'local', 'mcp'),
    });
  });

  it('names the one Linux program for the app and its command line (RB-097-05)', () => {
    const install = installOf('/opt/app', 'linux');
    expect(install).toMatchObject({
      exe: join('/opt/app', 'rbrowser'),
      com: join('/opt/app', 'rbrowser'),
      data: join('/opt/app', 'data'),
      instances: join('/opt/app', 'data', 'local', 'mcp'),
    });
  });
});

describe('windowsPath', () => {
  it('keeps a path as it is where the app runs on the same system', () => {
    expect(windowsPath('/home/x/project', 'linux')).toBe('/home/x/project');
    expect(windowsPath('C:/x/project', 'native')).toBe('C:/x/project');
  });
});

describe('prepareData', () => {
  it('switches the portable mode on and starts from the seeded settings only', () => {
    const dir = staged();
    mkdirSync(join(dir, 'data', 'local'), { recursive: true });
    writeFileSync(join(dir, 'data', 'trust.json'), '{"left":"over"}');
    prepareData(installOf(dir, 'native'));
    expect(existsSync(join(dir, 'portable'))).toBe(true);
    expect(existsSync(join(dir, 'data', 'trust.json'))).toBe(false);
    const settings = JSON.parse(readFileSync(join(dir, 'data', 'settings.json'), 'utf8'));
    expect(settings).toEqual(SEED_SETTINGS);
  });

  it('switches the development mode on only for a package with unsigned plugins', () => {
    const dir = staged();
    prepareData(installOf(dir, 'native'), { devPlugins: true });
    const settings = JSON.parse(readFileSync(join(dir, 'data', 'settings.json'), 'utf8'));
    expect(settings).toEqual({ ...SEED_SETTINGS, plugins: { developmentMode: true } });
    expect(SEED_SETTINGS).not.toHaveProperty('plugins');
  });

  it('turns on what the run drives and nothing that could reach out', () => {
    expect(SEED_SETTINGS).toMatchObject({
      version: 1,
      mcp: { enabled: true, allowEvaluate: true },
      cdp: { enabled: true },
      performance: { counters: true },
      updates: { enabled: false },
      ui: { firstRunWizard: false },
    });
  });

  it('refuses a folder the e2e script did not stage: it would wipe a person data', () => {
    const dir = mkdtempSync(join(tmpdir(), 'portable-'));
    writeFileSync(join(dir, 'rbrowser.exe'), '');
    expect(() => prepareData(installOf(dir, 'native'))).toThrow(/not staged by scripts\/e2e-windows.sh/);
  });
});

describe('taskCount', () => {
  it('counts the rows of tasklist /FO CSV /NH output', () => {
    const csv = '"rbrowser.exe","1204","Console","1","120,000 K"\r\n"rbrowser.exe","1300","Console","1","80,000 K"\r\n';
    expect(taskCount(csv)).toBe(2);
    expect(taskCount('INFO: No tasks are running which match the specified criteria.\r\n')).toBe(0);
  });
});

describe('trustProject', () => {
  it('records the decision a person makes in the dialog: the root, its origins, the empty hash', () => {
    const dir = staged();
    const install = installOf(dir, 'native');
    prepareData(install);
    trustProject(install, 'D:\\work\\e2e-project', ['http://127.0.0.1:18766'], new Date('2026-12-05T10:00:00Z'));
    trustProject(install, 'D:\\work\\e2e-project', ['http://127.0.0.1:18766'], new Date('2026-12-05T11:00:00Z'));
    const store = JSON.parse(readFileSync(join(dir, 'data', 'trust.json'), 'utf8'));
    expect(store).toEqual({
      version: 1,
      records: [
        {
          root: 'D:\\work\\e2e-project',
          hash: '',
          decidedAt: '2026-12-05T11:00:00Z',
          origins: ['http://127.0.0.1:18766'],
          originsRecorded: true,
        },
      ],
    });
  });
});

describe('settleProcesses', () => {
  it('waits until no more processes run than before the session', async () => {
    const counts = [4, 2, 0];
    await expect(settleProcesses(() => counts.shift() ?? 0, 0, { timeoutMs: 5_000, stepMs: 1 })).resolves.toBe(0);
    expect(counts).toEqual([]);
  });

  it('names the processes left after its deadline', async () => {
    await expect(settleProcesses(() => 3, 1, { timeoutMs: 20, stepMs: 5 })).rejects.toThrow(
      /3 rbrowser.exe still run \(1 before the session\)/,
    );
  });
});

describe('copyAppLogs', () => {
  it('copies the app log folder of the staged app, and nothing when there is none', () => {
    const dir = staged();
    const install = installOf(dir, 'native');
    const out = mkdtempSync(join(tmpdir(), 'app-logs-'));
    expect(copyAppLogs(install, join(out, 'none'))).toBe(0);
    mkdirSync(join(dir, 'data', 'local', 'logs'), { recursive: true });
    writeFileSync(join(dir, 'data', 'local', 'logs', 'rbrowser.log'), 'line\n');
    expect(copyAppLogs(install, join(out, 'app'))).toBe(1);
    expect(readFileSync(join(out, 'app', 'rbrowser.log'), 'utf8')).toBe('line\n');
  });
});

describe('settleProcesses and copyAppLogs, their failures', () => {
  it('keeps the cause of a count that failed', async () => {
    const broken = () => {
      throw new Error('tasklist.exe: not found');
    };
    await expect(settleProcesses(broken, 0, { timeoutMs: 20, stepMs: 5 })).rejects.toThrow('tasklist.exe: not found');
  });

  it('drops an earlier run log from the destination', () => {
    const dir = staged();
    const install = installOf(dir, 'native');
    const out = join(mkdtempSync(join(tmpdir(), 'app-logs-')), 'app');
    mkdirSync(out, { recursive: true });
    writeFileSync(join(out, 'old.log'), 'old\n');
    mkdirSync(join(dir, 'data', 'local', 'logs'), { recursive: true });
    writeFileSync(join(dir, 'data', 'local', 'logs', 'rbrowser.log'), 'new\n');
    expect(copyAppLogs(install, out)).toBe(1);
    expect(existsSync(join(out, 'old.log'))).toBe(false);
  });
});
