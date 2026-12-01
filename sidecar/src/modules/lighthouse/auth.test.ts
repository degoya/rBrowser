import { describe, expect, it } from 'vitest';

import { type AuthRequired, type CdpSession, answerBasicAuth, decide, patternOf } from './auth.ts';
import { BASIC_AUTH_KEY, readStart } from './params.ts';

const PASSWORD = 'auth-test-password-1';
const ORIGIN = 'https://staging.example.test';

function credential() {
  const request = readStart({
    url: `${ORIGIN}/shop/`,
    settings: {
      formFactor: 'mobile',
      screenEmulation: { width: 375, height: 800, deviceScaleFactor: 2, mobile: true },
      throttlingMethod: 'simulate',
    },
    [BASIC_AUTH_KEY]: { origin: `${ORIGIN}:443`, username: 'ada', password: PASSWORD },
  });
  if (request.basicAuth === undefined) {
    throw new Error('no credential');
  }
  return request.basicAuth;
}

function challenge(change: { url?: string; source?: string; origin?: string; scheme?: string; requestId?: string } = {}): AuthRequired {
  return {
    requestId: change.requestId ?? 'r1',
    request: { url: change.url ?? `${ORIGIN}/shop/` },
    authChallenge: {
      source: change.source ?? 'Server',
      origin: change.origin ?? ORIGIN,
      scheme: change.scheme ?? 'basic',
      realm: 'staging',
    },
  };
}

/** A CDP session that records what is sent and lets a test fire the events. */
class FakeSession implements CdpSession {
  readonly sent: { method: string; params?: Record<string, unknown> }[] = [];
  readonly handlers = new Map<string, (event: never) => void>();
  detached = false;
  failing = new Set<string>();

  async send(method: string, params?: Record<string, unknown>): Promise<unknown> {
    this.sent.push(params === undefined ? { method } : { method, params });
    if (this.failing.has(method)) {
      throw new Error(`Protocol error (${method}): Target closed`);
    }
    return {};
  }

  on(event: string, handler: (event: never) => void): void {
    this.handlers.set(event, handler);
  }

  off(event: string, handler: (event: never) => void): void {
    if (this.handlers.get(event) === handler) {
      this.handlers.delete(event);
    }
  }

  async detach(): Promise<void> {
    this.detached = true;
  }

  fire(event: string, payload: unknown): void {
    (this.handlers.get(event) as ((event: unknown) => void) | undefined)?.(payload);
  }

  answers(): unknown[] {
    return this.sent.filter((call) => call.method === 'Fetch.continueWithAuth').map((call) => call.params?.authChallengeResponse);
  }
}

/** Lets the handlers' sends settle. */
const settle = () => new Promise((resolve) => setImmediate(resolve));

describe('decide', () => {
  it("provides the credential for a server's Basic challenge of its exact origin, once per request", () => {
    const answered = new Set<string>();
    expect(decide(challenge(), credential(), answered)).toBe('provide');
    expect(decide(challenge({ url: `${ORIGIN}:443/x?y=1`, origin: `${ORIGIN}:443`, scheme: 'Basic' }), credential(), answered)).toBe(
      'provide',
    );
    answered.add('r1');
    // The server refused it: the request's next challenge is cancelled, not answered again.
    expect(decide(challenge(), credential(), answered)).toBe('cancel');
  });

  it('answers another origin, a proxy or another scheme with the default, without the credential', () => {
    const cases = [
      challenge({ url: 'https://cdn.example.test/a.png', origin: 'https://cdn.example.test' }),
      challenge({ url: 'https://staging.example.test:8443/', origin: 'https://staging.example.test:8443' }),
      challenge({ url: 'http://staging.example.test/', origin: 'http://staging.example.test' }),
      challenge({ url: 'https://staging.example.test.evil.test/', origin: 'https://staging.example.test.evil.test' }),
      // The request is the origin's, the challenger is not (and the other way round).
      challenge({ origin: 'https://cdn.example.test' }),
      challenge({ url: 'https://cdn.example.test/' }),
      challenge({ source: 'Proxy' }),
      challenge({ source: '' }),
      challenge({ scheme: 'digest' }),
      challenge({ url: 'not a url' }),
      challenge({ origin: 'not a url' }),
    ];
    for (const event of cases) {
      expect(decide(event, credential(), new Set()), JSON.stringify(event)).toBe('default');
    }
    const noSource = challenge();
    delete (noSource.authChallenge as { source?: string }).source;
    expect(decide(noSource, credential(), new Set())).toBe('default');
  });
});

describe('patternOf', () => {
  it('intercepts the origin only', () => {
    expect(patternOf('https://staging.example.test')).toBe('https://staging.example.test/*');
    expect(patternOf('http://127.0.0.1:8080')).toBe('http://127.0.0.1:8080/*');
    expect(patternOf('http://[::1]:8080')).toBe('http://[::1]:8080/*');
  });
});

describe('answerBasicAuth', () => {
  it("enables Fetch for the origin's requests and auth challenges only", async () => {
    const session = new FakeSession();
    await answerBasicAuth(session, credential());
    expect(session.sent).toEqual([
      { method: 'Fetch.enable', params: { handleAuthRequests: true, patterns: [{ urlPattern: `${ORIGIN}/*` }] } },
    ]);
  });

  it('lets every paused request go on at once', async () => {
    const session = new FakeSession();
    await answerBasicAuth(session, credential());
    session.fire('Fetch.requestPaused', { requestId: 'p1', request: { url: `${ORIGIN}/` } });
    session.fire('Fetch.requestPaused', { requestId: 'p2', request: { url: `${ORIGIN}/app.js` } });
    await settle();
    expect(session.sent.slice(1)).toEqual([
      { method: 'Fetch.continueRequest', params: { requestId: 'p1' } },
      { method: 'Fetch.continueRequest', params: { requestId: 'p2' } },
    ]);
  });

  it('answers the origin with the credential and every other origin and a proxy without it', async () => {
    const session = new FakeSession();
    const handle = await answerBasicAuth(session, credential());
    session.fire('Fetch.authRequired', challenge({ requestId: 'a' }));
    session.fire('Fetch.authRequired', challenge({ requestId: 'b', url: 'https://cdn.example.test/x', origin: 'https://cdn.example.test' }));
    session.fire('Fetch.authRequired', challenge({ requestId: 'c', source: 'Proxy' }));
    session.fire('Fetch.authRequired', challenge({ requestId: 'a' }));
    await settle();
    expect(session.answers()).toEqual([
      { response: 'ProvideCredentials', username: 'ada', password: PASSWORD },
      { response: 'Default' },
      { response: 'Default' },
      { response: 'CancelAuth' },
    ]);
    // Only the origin's answer carries the password.
    const carrying = session.sent.filter((call) => JSON.stringify(call).includes(PASSWORD));
    expect(carrying).toHaveLength(1);
    expect(carrying[0]?.params?.requestId).toBe('a');
    expect(handle.counts()).toEqual({ answered: 1, declined: 3 });
  });

  it('survives a send that fails (the page closed) and ends the session', async () => {
    const session = new FakeSession();
    const handle = await answerBasicAuth(session, credential());
    session.failing = new Set(['Fetch.continueRequest', 'Fetch.continueWithAuth', 'Fetch.disable']);
    session.fire('Fetch.requestPaused', { requestId: 'p1' });
    session.fire('Fetch.authRequired', challenge());
    await settle();
    await handle.stop();
    expect(session.sent.at(-1)).toEqual({ method: 'Fetch.disable' });
    expect(session.detached).toBe(true);
    expect(session.handlers.size).toBe(0);
  });

  it('fails without the credential in the error when Fetch cannot be enabled', async () => {
    const session = new FakeSession();
    session.failing = new Set(['Fetch.enable']);
    const error = await answerBasicAuth(session, credential()).catch((e: unknown) => e);
    expect(error).toBeInstanceOf(Error);
    expect((error as Error).message).not.toContain(PASSWORD);
    expect((error as Error).message).not.toContain('ada');
    expect(session.handlers.size).toBe(0);
    expect(session.detached).toBe(true);
  });
});
