import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { browsersPath, installAnswer, installRequest, packageNode } from './webkit.ts';

describe('the WebKit install through the sidecar', () => {
  it('asks playwright.install for webkit in one line', () => {
    const line = installRequest();
    expect(line.endsWith('\n')).toBe(true);
    expect(JSON.parse(line)).toEqual({ jsonrpc: '2.0', id: 1, method: 'playwright.install', params: { browser: 'webkit' } });
  });

  it('reads only the answer to its request', () => {
    expect(installAnswer('{"jsonrpc":"2.0","method":"$/progress","params":{"id":1,"percent":40}}')).toBeUndefined();
    expect(installAnswer('not json')).toBeUndefined();
    expect(installAnswer('{"jsonrpc":"2.0","id":2,"result":{}}')).toBeUndefined();
    expect(installAnswer('{"jsonrpc":"2.0","id":1,"result":{"alreadyInstalled":true}}')).toEqual({ alreadyInstalled: true });
    expect(installAnswer('{"jsonrpc":"2.0","id":1,"result":{"alreadyInstalled":false}}')).toEqual({ alreadyInstalled: false });
    expect(installAnswer('{"jsonrpc":"2.0","id":1,"error":{"code":-32010,"message":"download failed"}}')).toEqual({ error: 'download failed' });
  });

  it('installs into the folder the app reads', () => {
    expect(browsersPath({ LOCALAPPDATA: '/local' })).toBe('/local/rBrowser/ms-playwright');
    expect(() => browsersPath({})).toThrow('LOCALAPPDATA is not set');
  });

  it("installs into the app's local folder on Linux, as rb-sidecar's local_base names it (RB-097-05)", () => {
    expect(browsersPath({ XDG_STATE_HOME: '/state', HOME: '/home/x' }, 'linux')).toBe('/state/rBrowser/ms-playwright');
    expect(browsersPath({ XDG_STATE_HOME: '', HOME: '/home/x' }, 'linux')).toBe('/home/x/.local/state/rBrowser/ms-playwright');
    expect(() => browsersPath({ LOCALAPPDATA: '/local' }, 'linux')).toThrow('neither XDG_STATE_HOME nor HOME is set');
  });

  it("runs the package's own Node", () => {
    expect(packageNode('/c/app', 'native')).toBe(join('/c/app', 'node', 'node.exe'));
    expect(packageNode('/opt/app', 'linux')).toBe(join('/opt/app', 'node', 'bin', 'node'));
  });
});
