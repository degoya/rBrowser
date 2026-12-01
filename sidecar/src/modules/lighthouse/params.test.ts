import { describe, expect, it } from 'vitest';

import { ErrorCode, RpcError } from '../../rpc.ts';
import { inspect } from 'node:util';

import { BASIC_AUTH_KEY, CATEGORIES, MAX_WAIT_MS, readJob, readReport, readStart, readWait } from './params.ts';

const START = {
  url: 'http://localhost:5173/',
  label: 'mobile',
  settings: {
    formFactor: 'mobile',
    screenEmulation: { width: 375, height: 812, deviceScaleFactor: 3, mobile: true },
    emulatedUserAgent: 'Mozilla/5.0 (iPhone)',
    throttlingMethod: 'simulate',
    onlyCategories: ['performance', 'seo'],
  },
};

function code(run: () => unknown): number | null {
  try {
    run();
  } catch (error) {
    return error instanceof RpcError ? error.code : -1;
  }
  return null;
}

describe('readStart', () => {
  it('reads a full request', () => {
    expect(readStart(START)).toEqual({
      url: 'http://localhost:5173/',
      label: 'mobile',
      settings: {
        formFactor: 'mobile',
        screenEmulation: { width: 375, height: 812, deviceScaleFactor: 3, mobile: true, disabled: false },
        emulatedUserAgent: 'Mozilla/5.0 (iPhone)',
        throttlingMethod: 'simulate',
        onlyCategories: ['performance', 'seo'],
      },
    });
  });

  it('defaults the label, the user agent and the categories', () => {
    const request = readStart({
      url: 'https://example.com/a?b=1',
      settings: {
        formFactor: 'desktop',
        screenEmulation: { width: 1440, height: 900, deviceScaleFactor: 1, mobile: false },
        throttlingMethod: 'devtools',
      },
    });
    expect(request.label).toBe('');
    expect(request.settings.emulatedUserAgent).toBeNull();
    expect(request.settings.onlyCategories).toEqual([...CATEGORIES]);
  });

  it('refuses every URL but http and https, and credentials in it', () => {
    for (const url of ['file:///etc/passwd', 'javascript:alert(1)', 'chrome://settings', 'about:blank', 'not a url', 'http://user:pw@host/']) {
      expect(code(() => readStart({ ...START, url }))).toBe(ErrorCode.InvalidParams);
    }
  });

  it('refuses unknown keys, so no config reaches Lighthouse beyond the listed settings', () => {
    expect(code(() => readStart({ ...START, config: { audits: ['/tmp/evil.js'] } }))).toBe(ErrorCode.InvalidParams);
    expect(code(() => readStart({ ...START, settings: { ...START.settings, plugins: ['x'] } }))).toBe(
      ErrorCode.InvalidParams,
    );
    expect(
      code(() =>
        readStart({ ...START, settings: { ...START.settings, screenEmulation: { ...START.settings.screenEmulation, x: 1 } } }),
      ),
    ).toBe(ErrorCode.InvalidParams);
  });

  it('holds the emulation and the lists to their bounds', () => {
    const bad = [
      { formFactor: 'tablet' },
      { throttlingMethod: 'fast' },
      { onlyCategories: ['pwa'] },
      { onlyCategories: [] },
      { emulatedUserAgent: 'a\nb' },
      { emulatedUserAgent: 'x'.repeat(513) },
      { screenEmulation: { width: 0, height: 800, deviceScaleFactor: 1, mobile: true } },
      { screenEmulation: { width: 375.5, height: 800, deviceScaleFactor: 1, mobile: true } },
      { screenEmulation: { width: 375, height: 100_000, deviceScaleFactor: 1, mobile: true } },
      { screenEmulation: { width: 375, height: 800, deviceScaleFactor: 0, mobile: true } },
      { screenEmulation: { width: 375, height: 800, deviceScaleFactor: 2, mobile: 'yes' } },
      { screenEmulation: { width: 375, height: 800, deviceScaleFactor: 2, mobile: false } },
    ];
    for (const change of bad) {
      expect(code(() => readStart({ ...START, settings: { ...START.settings, ...change } }))).toBe(
        ErrorCode.InvalidParams,
      );
    }
    expect(code(() => readStart({ ...START, label: 'x'.repeat(129) }))).toBe(ErrorCode.InvalidParams);
    expect(code(() => readStart(null))).toBe(ErrorCode.InvalidParams);
  });
});

// RB-100-09: the credential the host hands over for the page's exact origin.
describe('readStart with Basic auth', () => {
  const PASSWORD = 'params-test-password-1';
  const STAGING = { ...START, url: 'https://staging.example.test/shop/?a=1' };
  const auth = (change: Record<string, unknown> = {}) => ({
    ...STAGING,
    [BASIC_AUTH_KEY]: { origin: 'https://staging.example.test:443', username: 'ada', password: PASSWORD, ...change },
  });

  it('reads the origin, the user and the password', () => {
    const request = readStart(auth());
    expect(request.basicAuth?.origin).toBe('https://staging.example.test');
    expect(request.basicAuth?.username()).toBe('ada');
    expect(request.basicAuth?.password()).toBe(PASSWORD);
    expect(readStart({ ...START, [BASIC_AUTH_KEY]: { origin: 'http://localhost:5173', username: 'ada', password: PASSWORD } }).basicAuth?.origin).toBe(
      'http://localhost:5173',
    );
  });

  it('is absent without the key', () => {
    expect(readStart(START)).not.toHaveProperty('basicAuth');
  });

  it("refuses an origin that is not the page's, or no origin at all", () => {
    for (const origin of [
      'https://other.example.test',
      'https://staging.example.test:8443',
      'http://staging.example.test',
      'https://staging.example.test/shop/',
      'https://staging.example.test/?x=1',
      'https://ada:pw@staging.example.test',
      'ftp://staging.example.test',
      'not a url',
      7,
    ]) {
      expect(code(() => readStart(auth({ origin })))).toBe(ErrorCode.InvalidParams);
    }
  });

  it('holds the user and the password to their bounds', () => {
    for (const change of [
      { username: '' },
      { username: 'a:b' },
      { username: 'x'.repeat(257) },
      { username: 'a\nb' },
      { password: '' },
      { password: 'x'.repeat(1025) },
      { password: `${PASSWORD}\r\n` },
      { password: 1234 },
      { extra: 'x' },
    ]) {
      expect(code(() => readStart(auth(change)))).toBe(ErrorCode.InvalidParams);
    }
    expect(code(() => readStart({ ...STAGING, [BASIC_AUTH_KEY]: 'ada:pw' }))).toBe(ErrorCode.InvalidParams);
  });

  it('never repeats the password in an error', () => {
    for (const change of [{ password: `${PASSWORD}\u0000` }, { origin: `https://${PASSWORD}.test` }, { username: `${PASSWORD}:` }]) {
      try {
        readStart(auth(change));
        expect.unreachable();
      } catch (error) {
        expect((error as Error).message).not.toContain(PASSWORD);
      }
    }
  });

  it('never shows the user or the password when the request is printed', () => {
    const request = readStart(auth());
    for (const shown of [JSON.stringify(request), inspect(request, { depth: 10, showHidden: true }), String(request.basicAuth)]) {
      expect(shown).not.toContain(PASSWORD);
      expect(shown).not.toContain('ada');
    }
  });
});

describe('job parameters', () => {
  it('reads a job id and refuses anything else', () => {
    expect(readJob({ job: 'lh-1' })).toBe('lh-1');
    expect(code(() => readJob({ job: 1 }))).toBe(ErrorCode.InvalidParams);
    expect(code(() => readJob({ job: 'x'.repeat(65) }))).toBe(ErrorCode.InvalidParams);
    expect(code(() => readJob({}))).toBe(ErrorCode.InvalidParams);
  });

  it('caps the wait of a poll below the request timeout', () => {
    expect(readWait({ job: 'lh-1' })).toBe(15_000);
    expect(readWait({ job: 'lh-1', waitMs: 0 })).toBe(0);
    expect(readWait({ job: 'lh-1', waitMs: 999_999 })).toBe(MAX_WAIT_MS);
    expect(code(() => readWait({ job: 'lh-1', waitMs: -1 }))).toBe(ErrorCode.InvalidParams);
  });

  it('reads the report format', () => {
    expect(readReport({ job: 'lh-1', format: 'html' })).toEqual({ job: 'lh-1', format: 'html', offset: 0 });
    expect(readReport({ job: 'lh-1', format: 'json', offset: 512 })).toEqual({ job: 'lh-1', format: 'json', offset: 512 });
    expect(code(() => readReport({ job: 'lh-1', format: 'csv' }))).toBe(ErrorCode.InvalidParams);
    expect(code(() => readReport({ job: 'lh-1', format: 'json', offset: -1 }))).toBe(ErrorCode.InvalidParams);
  });
});
