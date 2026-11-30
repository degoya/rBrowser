import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { startFixtureServer } from './server.ts';
import type { FixtureServer } from './server.ts';

let root: string;
let other: string;
let server: FixtureServer;

beforeEach(async () => {
  root = mkdtempSync(join(tmpdir(), 'e2e-site-'));
  other = mkdtempSync(join(tmpdir(), 'e2e-mount-'));
  writeFileSync(join(root, 'form.html'), '<!doctype html><title>Form</title>');
  mkdirSync(join(root, 'dir'));
  writeFileSync(join(root, 'dir', 'index.html'), 'index');
  writeFileSync(join(root, 'robots.txt'), 'site robots');
  writeFileSync(join(other, 'page.html'), '<a href="https://fixture.test/x/">x</a>');
  writeFileSync(join(other, 'robots.txt'), 'Sitemap: https://fixture.test/x/sitemap.xml');
  writeFileSync(
    join(other, 'headers.json'),
    JSON.stringify({ 'en/': { link: '<https://fixture.test/x/en/>; rel="alternate"' } }),
  );
  mkdirSync(join(other, 'en'));
  writeFileSync(join(other, 'en', 'index.html'), 'en');
  server = await startFixtureServer({
    root,
    ports: [0],
    mounts: [{ prefix: '/x/', dir: other, headersFile: 'headers.json' }],
    rewriteOrigin: 'https://fixture.test',
  });
});

afterEach(async () => {
  await server.close();
});

describe('the fixture server', () => {
  it('serves the site with a content type, a folder by its index.html', async () => {
    const page = await fetch(`${server.origin}/form.html`);
    expect(page.status).toBe(200);
    expect(page.headers.get('content-type')).toBe('text/html; charset=utf-8');
    expect(await (await fetch(`${server.origin}/dir/`)).text()).toBe('index');
  });

  it('answers no-store unless a cache control is named', async () => {
    expect((await fetch(`${server.origin}/form.html`)).headers.get('cache-control')).toBe('no-store');
    const kept = await startFixtureServer({ root, ports: [0], cacheControl: 'no-cache' });
    try {
      expect((await fetch(`${kept.origin}/form.html`)).headers.get('cache-control')).toBe('no-cache');
    } finally {
      await kept.close();
    }
  });

  it('answers 404 for a missing file and never leaves its folder', async () => {
    expect((await fetch(`${server.origin}/missing.html`)).status).toBe(404);
    expect((await fetch(`${server.origin}/..%2f..%2fetc%2fpasswd`)).status).toBe(404);
    expect((await fetch(`${server.origin}/x/..%2f..%2fform.html`)).status).toBe(404);
  });

  it('counts the form posts, redirects to the form and resets', async () => {
    const post = await fetch(`${server.origin}/submit`, { method: 'POST', body: 'name=a', redirect: 'manual' });
    expect(post.status).toBe(303);
    expect(post.headers.get('location')).toBe('/form.html?posts=1');
    expect(await (await fetch(`${server.origin}/count`)).json()).toEqual({ posts: 1 });
    expect(server.posts()).toBe(1);
    server.reset();
    expect(server.posts()).toBe(0);
  });

  it('shows a GET search query escaped', async () => {
    const page = await (await fetch(`${server.origin}/search?q=%3Cb%3E`)).text();
    expect(page).toContain('Results for &lt;b&gt;');
  });

  it('stamps what pages report to /log in its own clock', async () => {
    const before = Date.now();
    const answer = await fetch(`${server.origin}/log`, {
      method: 'POST',
      body: JSON.stringify({ marker: 'css-1', view: 'mobile' }),
    });
    expect(answer.status).toBe(204);
    const [entry] = server.reports();
    expect(entry).toMatchObject({ marker: 'css-1', view: 'mobile' });
    expect(entry?.at).toBeGreaterThanOrEqual(before);
  });

  it('logs every request with its method, path and the headers asked about', async () => {
    await fetch(`${server.origin}/form.html`, { headers: { 'X-Untrusted': 'project' } });
    const seen = server.requests().find((request) => request.path === '/form.html');
    expect(seen?.method).toBe('GET');
    expect(seen?.headers['x-untrusted']).toBe('project');
  });

  it('serves a mount with its headers file and the fixture origin rewritten to its own', async () => {
    const page = await (await fetch(`${server.origin}/x/page.html`)).text();
    expect(page).toBe(`<a href="${server.origin}/x/">x</a>`);
    const english = await fetch(`${server.origin}/x/en/`);
    expect(english.headers.get('link')).toBe(`<${server.origin}/x/en/>; rel="alternate"`);
    expect((await fetch(`${server.origin}/x/headers.json`)).status).toBe(404);
  });

  it('serves a file of a mount at another path while asked to', async () => {
    expect(await (await fetch(`${server.origin}/robots.txt`)).text()).toBe('site robots');
    server.alias('/robots.txt', join(other, 'robots.txt'));
    expect(await (await fetch(`${server.origin}/robots.txt`)).text()).toBe(
      `Sitemap: ${server.origin}/x/sitemap.xml`,
    );
    server.alias('/robots.txt', null);
    expect(await (await fetch(`${server.origin}/robots.txt`)).text()).toBe('site robots');
  });
});

describe('the fixture server behind Basic auth (RB-099-33, the case of RB-099-30)', () => {
  const credential = { user: 'agent', password: 'fixture-only' };
  const basic = (user: string, password: string) =>
    `Basic ${Buffer.from(`${user}:${password}`, 'utf8').toString('base64')}`;
  let guarded: FixtureServer;

  beforeEach(async () => {
    guarded = await startFixtureServer({ root, ports: [0], basicAuth: { ...credential, realm: 'staging' } });
  });

  afterEach(async () => {
    await guarded.close();
  });

  it('answers 401 with a Basic challenge and no page without a credential', async () => {
    const answer = await fetch(`${guarded.origin}/form.html`);
    expect(answer.status).toBe(401);
    expect(answer.headers.get('www-authenticate')).toBe('Basic realm="staging", charset="UTF-8"');
    expect(await answer.text()).not.toContain('<title>Form</title>');
  });

  it('serves the page with the right credential', async () => {
    const answer = await fetch(`${guarded.origin}/form.html`, {
      headers: { Authorization: basic(credential.user, credential.password) },
    });
    expect(answer.status).toBe(200);
    expect(await answer.text()).toContain('<title>Form</title>');
  });

  it('refuses a wrong user, a wrong password and another scheme', async () => {
    for (const authorization of [
      basic('someone', credential.password),
      basic(credential.user, 'wrong'),
      basic(credential.user, ''),
      `Bearer ${credential.password}`,
      'Basic not-base64!',
    ]) {
      const answer = await fetch(`${guarded.origin}/form.html`, { headers: { Authorization: authorization } });
      expect(answer.status, authorization).toBe(401);
    }
  });

  it('guards the routes and the posts too, and logs whether a request carried a credential', async () => {
    expect((await fetch(`${guarded.origin}/count`)).status).toBe(401);
    expect((await fetch(`${guarded.origin}/submit`, { method: 'POST', body: 'a' })).status).toBe(401);
    expect(guarded.posts()).toBe(0);
    await fetch(`${guarded.origin}/form.html`, { headers: { Authorization: basic('agent', 'fixture-only') } });
    const seen = guarded.requests().filter((request) => request.path === '/form.html');
    expect(seen.map((request) => request.authorized)).toEqual([true]);
    expect(guarded.requests().find((request) => request.path === '/count')?.authorized).toBe(false);
    // The credential itself is never kept.
    expect(JSON.stringify(guarded.requests())).not.toContain('fixture-only');
  });

  it('is open without the option, and logs whether an Authorization header came', async () => {
    expect((await fetch(`${server.origin}/form.html`)).status).toBe(200);
    await fetch(`${server.origin}/dir/`, { headers: { Authorization: basic('agent', 'fixture-only') } });
    const [form, dir] = server.requests();
    expect(form).toMatchObject({ path: '/form.html', authorization: false });
    expect(form?.authorized).toBeUndefined();
    expect(dir).toMatchObject({ path: '/dir/', authorization: true });
    expect(JSON.stringify(server.requests())).not.toContain('fixture-only');
  });
});
