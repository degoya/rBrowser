// Unsaved work in the API client's editor (RB-100-73): reported to the panels window (`dirty`),
// never replaced without a question, and never settled or renamed by an answer that comes late.
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { $, type Posted, calls, chooseTab, fromHost, posted, reply, SAVED, settle, start, STATE, stop, type, valueOf } from './harness';

const STRINGS = {
  'plugin.api-client.panel.replace.open': 'Replace your unsaved changes with {name}?',
  'plugin.api-client.panel.replace.new': 'Replace your unsaved changes with a new request?',
};
const TWO = {
  ...STATE,
  requests: [...STATE.requests, { id: 'users/all.http', name: 'All', method: 'GET', url: '{{baseUrl}}/all' }],
};
const ME = { id: 'users/me.http', request: SAVED('Me', '{{baseUrl}}/me') };
const ALL = { id: 'users/all.http', request: SAVED('All', '{{baseUrl}}/all') };
const DRAFT = { request: SAVED('GET /v1/me', 'https://a.test/v1/me'), folder: 'a-test', variables: [] };

const url = (): string | undefined => valueOf('#url');
const question = (): string => $('#draft-question')?.textContent ?? '';
const dirt = (): unknown[] => posted.filter((m) => m.type === 'dirty').map((m) => (m as Posted & { dirty?: boolean }).dirty);

async function click(selector: string): Promise<void> {
  expect($(selector), selector).not.toBeNull();
  $(selector)?.click();
  await settle();
}

async function openMe(): Promise<void> {
  await click('[data-id="users/me.http"]');
  await reply('load', ME);
}

beforeEach(() => start(STRINGS, TWO));
afterEach(stop);

describe('unsaved work is reported', () => {
  it('while the request is edited, and taken back once it is saved', async () => {
    await openMe();
    expect(dirt()).toEqual([]);
    await type('#url', 'https://mine.test/');
    expect(dirt()).toEqual([true]);
    await click('#save-request');
    expect(dirt()).toEqual([true]);
    await reply('save', { id: ME.id });
    expect(dirt()).toEqual([true, false]);
  });

  it('while a request of the network panel is not saved', async () => {
    await fromHost({ type: 'event', message: { draft: true } });
    await reply('state', { ...TWO, draft: DRAFT });
    expect(dirt()).toEqual([true]);
    await openMe();
    expect(dirt()).toEqual([true, false]);
  });

  it('while the Variables tab holds edits', async () => {
    await chooseTab('side-tabs', 1);
    await type('#variables-new-name', 'qa');
    await click('#variables-new-create');
    expect(dirt()).toEqual([true]);
    await click('#variables-save');
    await reply('saveVariables', {});
    await reply('state', TWO);
    await reply('history', { entries: [] });
    await reply('variables', { file: { qa: {} }, private: {}, baseUrls: {} });
    expect(dirt()).toEqual([true, false]);
  });
});

describe('unsaved edits', () => {
  it('are asked about before another request opens', async () => {
    await openMe();
    await type('#url', 'https://mine.test/');
    await click('[data-id="users/all.http"]');
    expect(question()).toContain('Replace your unsaved changes with All?');
    expect(document.activeElement).toBe($('#draft-keep'));
    expect(calls('load')).toHaveLength(1);
    await click('#draft-keep');
    expect($('#draft-question')).toBeNull();
    expect(url()).toBe('https://mine.test/');
    await click('[data-id="users/all.http"]');
    await click('#draft-replace');
    await reply('load', ALL);
    expect($('#draft-question')).toBeNull();
    expect(url()).toBe('{{baseUrl}}/all');
  });

  it('are asked about before a new request', async () => {
    await type('#url', 'https://mine.test/');
    await click('#new');
    expect(question()).toContain('Replace your unsaved changes with a new request?');
    expect(url()).toBe('https://mine.test/');
    await click('#draft-replace');
    expect(url()).toBe('{{baseUrl}}/');
    expect(dirt()).toEqual([true, false]);
  });

  it('typed while another request loads are asked about before it shows', async () => {
    await openMe();
    await click('[data-id="users/all.http"]');
    await type('#url', 'https://mine.test/');
    await reply('load', ALL);
    expect(url()).toBe('https://mine.test/');
    expect(question()).toContain('All');
    await click('#draft-replace');
    expect(url()).toBe('{{baseUrl}}/all');
  });
});

describe('a late answer', () => {
  it('of a save leaves what was typed meanwhile unsaved', async () => {
    await openMe();
    await type('#url', 'https://mine.test/1');
    await click('#save-request');
    await type('#url', 'https://mine.test/12');
    await reply('save', { id: ME.id });
    expect(url()).toBe('https://mine.test/12');
    expect(dirt()).toEqual([true]);
    await click('#new');
    expect(question()).not.toBe('');
  });

  it('of a save does not give its id to a request opened meanwhile', async () => {
    await type('#url', 'https://mine.test/');
    await click('#save-request');
    await click('[data-id="users/all.http"]');
    await click('#draft-replace');
    await reply('load', ALL);
    await reply('save', { id: 'new.http' });
    await type('#url', 'https://mine.test/all');
    await click('#save-request');
    expect(calls('save')[1]?.args?.op).toMatchObject({ id: ALL.id, request: { url: 'https://mine.test/all' } });
  });

  it('of a load does not replace the request opened after it', async () => {
    await click('[data-id="users/me.http"]');
    await click('[data-id="users/all.http"]');
    const [me, all] = calls('load');
    await fromHost({ type: 'result', id: all?.id, ok: true, value: ALL });
    await fromHost({ type: 'result', id: me?.id, ok: true, value: ME });
    expect(url()).toBe('{{baseUrl}}/all');
  });
});

describe('an action of the tree', () => {
  const command = (tree: string): Promise<void> => fromHost({ type: 'event', message: { tree } });

  it('renames the open request and keeps its other unsaved edits', async () => {
    await openMe();
    await type('#url', 'https://mine.test/');
    await command('rename');
    await type('#tree-dialog-text', 'Myself');
    await click('#tree-dialog-ok');
    await reply('load', ME);
    await reply('save', { id: ME.id });
    expect(valueOf('#name')).toBe('Myself');
    expect(url()).toBe('https://mine.test/');
    expect(dirt()).toEqual([true]);
    await type('#url', '{{baseUrl}}/me');
    expect(dirt()).toEqual([true, false]);
  });

  it('deleting the open request leaves one opened meanwhile alone', async () => {
    await openMe();
    await command('delete');
    await click('#tree-dialog-ok');
    await click('[data-id="users/all.http"]');
    await reply('load', ALL);
    await reply('delete', {});
    expect(url()).toBe('{{baseUrl}}/all');
  });
});

describe('the Variables tab over variables read again', () => {
  const OLD = { $shared: { user: 'ada' }, staging: { path: '/v1' } };
  const CHANGED = { file: { $shared: { user: 'bob' }, staging: { path: '/v2' } }, private: { staging: ['token', 'later'] }, baseUrls: {} };
  const shared = (): HTMLInputElement[] => [...document.querySelectorAll<HTMLInputElement>('[data-block="$shared"] [data-variable] input:not([type="checkbox"])')];

  async function edit(text: string): Promise<void> {
    const value = shared()[1] as HTMLInputElement;
    value.value = text;
    value.dispatchEvent(new Event('input'));
    await settle();
  }

  async function readAgain(): Promise<void> {
    await click('#refresh');
    await reply('state', TWO);
    await reply('history', { entries: [] });
    await reply('variables', CHANGED);
  }

  beforeEach(() => chooseTab('side-tabs', 1));

  it('shows what was read when nothing was edited', async () => {
    await readAgain();
    expect(shared()[1]?.value).toBe('bob');
  });

  it('keeps unsaved edits and saves them against the file they were made from', async () => {
    await edit('grace');
    await readAgain();
    expect(shared()[1]?.value).toBe('grace');
    expect(dirt()).toEqual([true]);
    await click('#variables-save');
    // The old file as the base: the core finds the change and refuses. A private value kept
    // meanwhile is not taken for a removed one.
    expect(calls('saveVariables')[0]?.args?.op).toMatchObject({ base: OLD, file: { $shared: { user: 'grace' }, staging: { path: '/v1' } }, private: {}, deleted: [] });
    await reply('saveVariables', null, { error: 'plugin.api-client.errors.env_changed', params: {} });
    expect($('#variables-problem')).not.toBeNull();
    expect(shared()[1]?.value).toBe('grace');
    expect(dirt()).toEqual([true]);
  });

  it('drops unsaved edits for the file only once the person said so', async () => {
    await edit('grace');
    await click('#variables-reload');
    expect(calls('variables')).toHaveLength(1);
    await click('#variables-reload-keep');
    expect(shared()[1]?.value).toBe('grace');
    await click('#variables-reload');
    await click('#variables-reload-replace');
    await reply('variables', CHANGED);
    expect(shared()[1]?.value).toBe('bob');
    expect(dirt()).toEqual([true, false]);
    await edit('grace');
    await click('#variables-save');
    expect(calls('saveVariables')[0]?.args?.op).toMatchObject({ base: CHANGED.file });
  });

  it('keeps what was typed while the save ran', async () => {
    await edit('grace');
    await click('#variables-save');
    await edit('grace h');
    await reply('saveVariables', {});
    await reply('state', TWO);
    await reply('history', { entries: [] });
    await reply('variables', CHANGED);
    expect(shared()[1]?.value).toBe('grace h');
    expect(dirt()).toEqual([true]);
    // The second save goes on from what the first one wrote: the core refuses the older file.
    await click('#variables-save');
    const [first, second] = calls('saveVariables').map((call) => call.args?.op as { file: unknown; base: unknown });
    expect(second?.base).toEqual(first?.file);
    expect(second).toMatchObject({ file: { $shared: { user: 'grace h' } }, private: {}, deleted: [], renamed: {} });
  });

  it('keeps what was typed before Read again answered', async () => {
    await click('#variables-reload');
    await edit('grace');
    await reply('variables', CHANGED);
    expect(shared()[1]?.value).toBe('grace');
    expect(dirt()).toEqual([true]);
  });
});
