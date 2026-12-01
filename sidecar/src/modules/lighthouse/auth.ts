// Basic auth in the Lighthouse browser (RB-100-09): a page behind Basic auth ended in
// `net::ERR_INVALID_AUTH_CREDENTIALS`, since the browser of a run has no credentials. rBrowser
// hands `lighthouse.start` the credential it stores for the page's exact origin (`$basicAuth`,
// params.ts); this module answers the browser's auth challenges with it over a CDP session of the
// page's own, opened before Lighthouse navigates:
//
// - `Fetch.enable` intercepts the requests of that origin only (`<origin>/*`) and their auth
//   challenges; every paused request goes on at once (`Fetch.continueRequest`).
// - A challenge is answered with the credential only when a server (never a proxy) asks for
//   `Basic` and both the request's origin and the challenger's are exactly the stored one; once
//   per request - a second challenge of the same request means the server refused it, and it is
//   cancelled. Every other challenge gets the browser's default, without the credential.
//
// Lighthouse uses no `Fetch` command of its own (it measures over a session of its own on the same
// page), so nothing resets the interception during a run. The credential never reaches Lighthouse's
// flags or config, so neither the LHR, the HTML report nor `run.json` can carry it; no log line or
// error of this module names the user or the password.

import { LighthouseCode, LighthouseError } from './jobs.ts';
import type { BasicAuth } from './params.ts';

/** The part of a puppeteer `CDPSession` the answers need. */
export interface CdpSession {
  send(method: string, params?: Record<string, unknown>): Promise<unknown>;
  on(event: string, handler: (event: never) => void): unknown;
  off(event: string, handler: (event: never) => void): unknown;
  detach(): Promise<void>;
}

/** `Fetch.requestPaused`, the part read. */
interface RequestPaused {
  requestId: string;
}

/** `Fetch.authRequired`, the part read. */
export interface AuthRequired {
  requestId: string;
  request: { url: string };
  authChallenge: { source?: string; origin: string; scheme: string; realm: string };
}

/** What a challenge gets: the credential, the browser's default, or a cancel. */
export type Decision = 'provide' | 'default' | 'cancel';

/** The origin of `text`, `null` for no URL. */
function originOf(text: string): string | null {
  try {
    return new URL(text).origin;
  } catch {
    return null;
  }
}

/**
 * Whether `event` is answered with `auth`: a server's `Basic` challenge whose request and
 * challenger both have exactly `auth`'s origin, and whose request was not answered before
 * (`answered`, the request ids answered so far).
 */
export function decide(event: AuthRequired, auth: BasicAuth, answered: ReadonlySet<string>): Decision {
  const challenge = event.authChallenge;
  if (challenge.source !== 'Server' || challenge.scheme.toLowerCase() !== 'basic') {
    return 'default';
  }
  if (originOf(event.request.url) !== auth.origin || originOf(challenge.origin) !== auth.origin) {
    return 'default';
  }
  return answered.has(event.requestId) ? 'cancel' : 'provide';
}

/** The `Fetch` URL pattern of `origin`'s requests; `*`, `?` and `\` escaped (no host holds one). */
export function patternOf(origin: string): string {
  return `${origin.replace(/[\\*?]/g, (char) => `\\${char}`)}/*`;
}

/** A session answering challenges; `stop` ends it, whatever state the browser is in. */
export interface AuthHandle {
  counts(): { answered: number; declined: number };
  stop(): Promise<void>;
}

/** Answers the auth challenges of `session`'s page with `auth`, for its origin only. */
export async function answerBasicAuth(session: CdpSession, auth: BasicAuth): Promise<AuthHandle> {
  const answered = new Set<string>();
  const counts = { answered: 0, declined: 0 };
  // A send fails once the page or the browser is gone: nothing is left to answer then.
  const send = (method: string, params: Record<string, unknown>) => {
    session.send(method, params).catch(() => {});
  };
  const onPaused = (event: RequestPaused) => {
    send('Fetch.continueRequest', { requestId: event.requestId });
  };
  const onAuth = (event: AuthRequired) => {
    const decision = decide(event, auth, answered);
    if (decision === 'provide') {
      answered.add(event.requestId);
      counts.answered += 1;
      send('Fetch.continueWithAuth', {
        requestId: event.requestId,
        authChallengeResponse: { response: 'ProvideCredentials', username: auth.username(), password: auth.password() },
      });
      return;
    }
    counts.declined += 1;
    send('Fetch.continueWithAuth', {
      requestId: event.requestId,
      authChallengeResponse: { response: decision === 'cancel' ? 'CancelAuth' : 'Default' },
    });
  };
  const detach = async () => {
    session.off('Fetch.requestPaused', onPaused);
    session.off('Fetch.authRequired', onAuth);
    await session.detach().catch(() => {});
  };
  session.on('Fetch.requestPaused', onPaused);
  session.on('Fetch.authRequired', onAuth);
  try {
    await session.send('Fetch.enable', { handleAuthRequests: true, patterns: [{ urlPattern: patternOf(auth.origin) }] });
  } catch {
    await detach();
    throw new LighthouseError(LighthouseCode.RunFailed, 'the Lighthouse browser could not take the Basic auth credential');
  }
  return {
    counts: () => ({ ...counts }),
    stop: async () => {
      await session.send('Fetch.disable').catch(() => {});
      await detach();
    },
  };
}
