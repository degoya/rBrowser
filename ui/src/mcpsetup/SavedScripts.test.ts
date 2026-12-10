// RB-100-69: the saved MCP scripts under `mcp.scripts.dir` - the five states with a badge and a
// word, the empty folder with its button, a change the core sends shown without a reload, the
// links to code mode's switch and the trust dialog (which grants nothing), and axe-core.

import ui from '@nuxt/ui/vue-plugin';
import { mount, type VueWrapper } from '@vue/test-utils';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createShellI18n } from '../i18n';
import type { SavedScriptsList, ShellToCore } from '../ipc/protocol';
import { a11yFindings, NO_FINDINGS } from '../test/a11y';
import { fakeCore, settle, type FakeCore } from '../test/fakeCore';
import { clearTheme, THEMES, useTheme } from '../test/theme';
import SavedScripts from './SavedScripts.vue';

let current: VueWrapper | null = null;
afterEach(() => {
  current?.unmount();
  current = null;
  document.body.replaceChildren();
  clearTheme();
});

type Lists = Omit<SavedScriptsList, 'requestId'>;

const FIVE: Lists = {
  enabled: true,
  trusted: true,
  dir: '.rbrowser/scripts',
  scripts: [
    { name: 'broken', path: '.rbrowser/scripts/broken.js', state: 'invalid', reason: 'script.syntax: unexpected token (line 2)' },
    { name: 'navigate', path: '.rbrowser/scripts/navigate.js', state: 'conflict', tool: 'navigate' },
    { name: 'off_one', path: '.rbrowser/scripts/off_one.js', state: 'disabled' },
    { name: 'overflow_check', path: '.rbrowser/scripts/overflow_check.js', state: 'offered' },
    { name: 'stranger', path: '.rbrowser/scripts/stranger.js', state: 'untrusted' },
  ],
};

/** A core that answers `watch` with `list` and lets the test send the next one. */
function core(list: Lists): FakeCore & { push(next: Lists): void } {
  let watching = -1;
  const fake = fakeCore((message) => {
    if (message.type !== 'savedScripts' || message.request.op !== 'watch') return undefined;
    watching = message.request.requestId;
    setTimeout(() => fake.emit({ type: 'savedScripts', answer: { ...list, requestId: watching } }), 0);
    return undefined;
  });
  return Object.assign(fake, {
    push: (next: Lists) => fake.emit({ type: 'savedScripts', answer: { ...next, requestId: watching } }),
  });
}

async function show(fake: FakeCore): Promise<VueWrapper> {
  current = mount(SavedScripts, {
    props: { client: fake.client },
    attachTo: document.body,
    global: { plugins: [ui, createShellI18n()] },
  });
  await settle();
  await settle();
  return current;
}

const commands = (sent: ShellToCore[]) => sent.flatMap((message) => (message.type === 'runCommand' ? [message.id] : []));

describe('the saved scripts under mcp.scripts.dir', () => {
  it('shows each of the five states as a badge with its word, the reason and the tool', async () => {
    const wrapper = await show(core(FIVE));
    const rows = wrapper.findAll('[data-script]');
    expect(rows.map((row) => row.attributes('data-state'))).toEqual(['invalid', 'conflict', 'disabled', 'offered', 'untrusted']);
    const text = (name: string) => wrapper.get(`[data-script="${name}"]`).text();
    expect(text('broken')).toContain('Invalid');
    expect(text('broken')).toContain('script.syntax: unexpected token (line 2)');
    expect(text('navigate')).toContain('Name taken');
    expect(text('navigate')).toContain('navigate');
    expect(text('off_one')).toContain('Off');
    expect(text('overflow_check')).toContain('Offered');
    expect(text('stranger')).toContain('Not trusted');
    expect(wrapper.find('[data-testid="saved-scripts-off"]').exists()).toBe(false);
    expect(wrapper.find('[data-testid="saved-scripts-untrusted"]').exists()).toBe(false);
  });

  it('says why an invalid file is invalid only in a trusted workspace and links the trust dialog', async () => {
    const fake = core({
      ...FIVE,
      trusted: false,
      scripts: [
        { name: 'broken', path: '.rbrowser/scripts/broken.js', state: 'invalid' },
        { name: 'overflow_check', path: '.rbrowser/scripts/overflow_check.js', state: 'untrusted' },
      ],
    });
    const wrapper = await show(fake);
    expect(wrapper.get('[data-script="broken"]').text()).toContain('Trust this workspace to see why.');
    await wrapper.get('[data-testid="saved-scripts-trust"]').trigger('click');
    await settle();
    // It opens the dialog; only a person trusts there.
    expect(commands(fake.sent)).toEqual(['trust.show']);
    expect(fake.sent.some((message) => message.type === 'trustDecision' || message.type === 'setSetting')).toBe(false);
  });

  it('links code mode switch while it is off', async () => {
    const fake = core({ ...FIVE, enabled: false });
    const wrapper = await show(fake);
    await wrapper.get('[data-testid="setting-link-mcp.scripts.enabled"]').trigger('click');
    await settle();
    expect(fake.sent).toContainEqual({ type: 'openSettings', key: 'mcp.scripts.enabled' });
  });

  it('shows an empty folder with its name and the button that opens it', async () => {
    const fake = core({ enabled: true, trusted: true, dir: '.rbrowser/scripts', scripts: [] });
    const wrapper = await show(fake);
    expect(wrapper.get('[data-testid="saved-scripts-empty"]').text()).toContain('.rbrowser/scripts');
    await wrapper.get('[data-testid="saved-scripts-open-folder"]').trigger('click');
    await settle();
    expect(commands(fake.sent)).toEqual(['mcp.open_scripts_folder']);
  });

  it('names a folder outside .rbrowser/scripts instead of an empty list', async () => {
    const wrapper = await show(core({ enabled: true, trusted: true, dir: 'elsewhere', badDir: true, scripts: [] }));
    expect(wrapper.find('[data-testid="saved-scripts-bad-dir"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="saved-scripts-empty"]').exists()).toBe(false);
  });

  it('shows a file added or removed when the core sends the next list, without a reload', async () => {
    const fake = core({ ...FIVE, scripts: FIVE.scripts.slice(0, 1) });
    const wrapper = await show(fake);
    expect(wrapper.findAll('[data-script]')).toHaveLength(1);
    const watches = fake.sent.filter((message) => message.type === 'savedScripts').length;
    setTimeout(() => fake.push(FIVE), 0);
    await vi.waitFor(() => expect(wrapper.findAll('[data-script]')).toHaveLength(5));
    setTimeout(() => fake.push({ ...FIVE, scripts: FIVE.scripts.slice(1) }), 0);
    await vi.waitFor(() => expect(wrapper.find('[data-script="broken"]').exists()).toBe(false));
    // The page asked once; the lists came by themselves.
    expect(fake.sent.filter((message) => message.type === 'savedScripts')).toHaveLength(watches);
  });

  it('says loading, then a failure in words, never an empty list', async () => {
    const silent = fakeCore();
    const waiting = await show(silent);
    expect(waiting.find('[data-testid="saved-scripts-loading"]').exists()).toBe(true);
    waiting.unmount();
    current = null;
    const refusing = fakeCore((message) => {
      if (message.type === 'savedScripts') throw new Error('refused');
      return undefined;
    });
    const wrapper = await show(refusing);
    expect(wrapper.find('[data-testid="saved-scripts-failed"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="saved-scripts-empty"]').exists()).toBe(false);
  });

  it('ends its watch when it is gone', async () => {
    const fake = core(FIVE);
    const wrapper = await show(fake);
    wrapper.unmount();
    current = null;
    await settle();
    const last = fake.sent.filter((message) => message.type === 'savedScripts').at(-1);
    expect(last).toMatchObject({ type: 'savedScripts', request: { op: 'unwatch' } });
  });
});

describe.each(THEMES)('axe-core and the keyboard over the saved scripts, %s', (theme) => {
  it('finds nothing with the five states and the two notes', async () => {
    useTheme(theme);
    await show(core({ ...FIVE, enabled: false, trusted: false }));
    expect(await a11yFindings()).toEqual(NO_FINDINGS);
  });
});
