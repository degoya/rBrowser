// RB-096-11, RB-090-08: the API client panel passes axe-core's WCAG 2.2 A and AA rules in its
// frame (`harness.ts`) with its English texts - every side tab, a request open with its answer,
// the tree's context menu open by Shift+F10 and the question before a delete.
//
// happy-dom lays nothing out, so `color-contrast` and `target-size` stay off, as in the shell's
// axe runs (ui/src/test/axe.ts); everything else - names, roles, states, labels, ARIA, ids,
// nested interactive controls - axe checks on the DOM as it is.
import axe from 'axe-core';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { $, chooseTab, reply, SAVED, settle, start, stop } from './harness';

const WCAG_TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];
const NEEDS_LAYOUT = ['color-contrast', 'target-size'];

/** The plugin's English catalogue as the host hands it over: flat, every key prefixed. */
function strings(): Record<string, string> {
  const file = join(dirname(fileURLToPath(import.meta.url)), '..', '..', '..', 'locales', 'en.json');
  const flat: Record<string, string> = {};
  const walk = (node: unknown, path: string): void => {
    if (typeof node === 'string') flat[path] = node;
    else if (node && typeof node === 'object') for (const [key, value] of Object.entries(node)) walk(value, path ? `${path}.${key}` : key);
  };
  walk(JSON.parse(readFileSync(file, 'utf8')), '');
  return flat;
}

/** The WCAG violations axe finds in the document, short enough to read in a failed assertion. */
async function violations(): Promise<{ rule: string; targets: string[] }[]> {
  const result = await axe.run(document.body, {
    runOnly: { type: 'tag', values: WCAG_TAGS },
    rules: Object.fromEntries(NEEDS_LAYOUT.map((rule) => [rule, { enabled: false }])),
    resultTypes: ['violations'],
  });
  return result.violations.map((violation) => ({ rule: violation.id, targets: violation.nodes.map((node) => node.target.join(' ')) }));
}

const ANSWER = {
  method: 'GET',
  url: 'https://staging.example.com/me',
  status: 200,
  statusText: 'OK',
  headers: [['content-type', 'application/json']],
  contentType: 'application/json',
  body: '{"name":"Ada"}',
  bodyEncoding: 'text',
  size: 14,
  truncated: false,
  timings: { dns: 1, connect: 3, tls: 10, firstByte: 20, total: 40 },
  redirects: [],
  environment: 'staging',
};

beforeEach(async () => {
  await start(strings());
});
afterEach(stop);

describe('the API client panel under axe', () => {
  it('has no violation with a request open and its answer shown', async () => {
    $('[data-id="users/me.http"]')?.click();
    await reply('load', { id: 'users/me.http', request: SAVED('Me', '{{baseUrl}}/me') });
    $('#send')?.click();
    await settle();
    await reply('send', ANSWER);
    expect($('#status-code')).not.toBeNull();
    expect(await violations()).toEqual([]);
  });

  it('has no violation on any side tab', async () => {
    for (const index of [1, 2, 3, 0]) {
      await chooseTab('side-tabs', index);
      expect(await violations(), `side tab ${index}`).toEqual([]);
    }
  });

  it("has no violation with a row's context menu open by Shift+F10", async () => {
    $('[data-id="users/me.http"]')?.dispatchEvent(new KeyboardEvent('keydown', { key: 'F10', shiftKey: true, bubbles: true }));
    await settle();
    expect(document.querySelectorAll('[role="menuitem"]').length).toBeGreaterThan(0);
    expect(await violations()).toEqual([]);
  });

  it('moves the focus into the menu Shift+F10 opens, and Escape closes it', async () => {
    const row = $('[data-id="users/me.http"]');
    row?.focus();
    row?.dispatchEvent(new KeyboardEvent('keydown', { key: 'F10', shiftKey: true, bubbles: true }));
    await settle();
    expect(document.activeElement?.closest('[role="menu"]')).not.toBeNull();
    document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    await settle();
    expect(document.querySelectorAll('[role="menuitem"]')).toHaveLength(0);
  });

  it('has no violation while it asks before a delete', async () => {
    $('[data-folder-row="users"]')?.click();
    await settle();
    const remove = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((item) => item.textContent?.includes('Delete'));
    remove?.click();
    await settle();
    expect($('#tree-dialog')).not.toBeNull();
    expect(await violations()).toEqual([]);
  });
});
