import { describe, expect, it } from 'vitest';

import { browsersPath, installAnswer, installRequest } from './webkit.ts';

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
});
