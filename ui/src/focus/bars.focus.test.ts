// The bars over the toolbar strip hand the focus back to the control that had it when they
// opened, once Escape, Cancel or done closes them (RB-090-23); closing because the focus left
// them leaves it where it went. All ten bars stand on `toolbar/CommandBar.vue` (RB-100-48).
import { afterEach, describe, expect, it } from 'vitest';
import type { Component } from 'vue';
import type { VueWrapper } from '@vue/test-utils';
import type { CoreToShell } from '../ipc/protocol';
import { mountWithShell, settle } from '../test/mountShell';
import AdbTermsBar from '../android/AdbTermsBar.vue';
import AuthPromptBar from '../basic-auth/AuthPromptBar.vue';
import EnvironmentAuthBar from '../basic-auth/EnvironmentAuthBar.vue';
import BookmarkBar from '../bookmarks/BookmarkBar.vue';
import SizeInputBar from '../breakpoint_keys/SizeInputBar.vue';
import ExtensionPromptBar from '../extensions/ExtensionPromptBar.vue';
import SavePresetBar from '../layout/SavePresetBar.vue';
import SessionBar from '../sessions/SessionBar.vue';
import SitemapBar from '../sitemap/SitemapBar.vue';
import NewSizeBar from '../toolbar/NewSizeBar.vue';

let current: VueWrapper | null = null;
let opener: HTMLButtonElement | null = null;
afterEach(() => {
  current?.unmount();
  current = null;
  opener?.remove();
  opener = null;
});

async function openBar(component: Component, command: string | CoreToShell, testid: string) {
  let push: (message: CoreToShell) => void = () => undefined;
  const subscribe = (listener: (message: CoreToShell) => void) => {
    push = listener;
    return () => undefined;
  };
  const { wrapper } = await mountWithShell(component, { mount: { props: { subscribe } } });
  current = wrapper;
  opener = document.createElement('button');
  opener.textContent = 'opener';
  document.body.append(opener);
  opener.focus();
  push(typeof command === 'string' ? { type: 'uiCommand', id: command } : command);
  await settle();
  const bar = wrapper.get(`[data-testid="${testid}"]`);
  expect(bar.element.contains(document.activeElement)).toBe(true);
  return { wrapper, bar };
}

const ADB_TERMS: CoreToShell = {
  type: 'uiCommand',
  id: 'tools.adb.install',
  args: {
    version: '37.0.1',
    size: '8.0',
    license: 'LicenseRef-Android-SDK-License',
    from: 'dl.google.com',
    terms: 'https://developer.android.com/tools/releases/platform-tools',
  },
};
const AUTH_PROMPT: CoreToShell = {
  type: 'authPrompt',
  id: 4,
  origin: 'https://dev.example.test:443',
  realm: 'Members',
  proxy: false,
  views: [1],
  refused: false,
  insecure: false,
};
const EXTENSION_PROMPT: CoreToShell = {
  type: 'extensionPrompt',
  promptId: 9,
  kind: 'install',
  id: 'nhdogjmejiglipccpnnnanhbledajbpd',
  name: 'Vue.js devtools',
  version: '7.6.4',
};

const BARS: [string, Component, string | CoreToShell, string][] = [
  ['save preset', SavePresetBar, 'layout.save_preset', 'save-preset'],
  ['bookmarks', BookmarkBar, 'bookmarks.open', 'bookmark-bar'],
  ['session', SessionBar, 'session.assign', 'session-bar'],
  ['sitemap', SitemapBar, 'panels.sitemap', 'sitemap-bar'],
  ['new size', NewSizeBar, 'view.add_size.custom', 'new-size'],
  ['size input', SizeInputBar, 'view.set_size', 'size-input'],
  ['basic auth', EnvironmentAuthBar, 'environment.auth', 'basic-auth-bar'],
  ['sign-in', AuthPromptBar, AUTH_PROMPT, 'auth-prompt'],
  ['adb terms', AdbTermsBar, ADB_TERMS, 'adb-terms'],
  ['extension prompt', ExtensionPromptBar, EXTENSION_PROMPT, 'extension-prompt'],
];

it('the ten bars are every bar over the strip', () => {
  expect(BARS).toHaveLength(10);
});

describe('the focus after a bar closes', () => {
  it.each(BARS)('the %s bar hands it back to its opener on Escape', async (_name, component, command, testid) => {
    const { wrapper } = await openBar(component, command, testid);
    document.activeElement?.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true }));
    await settle();
    expect(wrapper.find(`[data-testid="${testid}"]`).exists()).toBe(false);
    expect(document.activeElement).toBe(opener);
  });

  it.each([
    ['save preset', SavePresetBar, 'layout.save_preset', 'save-preset', 'save-preset-cancel'],
    ['session', SessionBar, 'session.assign', 'session-bar', 'session-cancel'],
    ['sitemap', SitemapBar, 'panels.sitemap', 'sitemap-bar', 'sitemap-close'],
    ['bookmarks', BookmarkBar, 'bookmarks.open', 'bookmark-bar', 'bookmark-cancel'],
    ['basic auth', EnvironmentAuthBar, 'environment.auth', 'basic-auth-bar', 'basic-auth-cancel'],
    ['sign-in', AuthPromptBar, AUTH_PROMPT, 'auth-prompt', 'auth-prompt-cancel'],
    ['adb terms', AdbTermsBar, ADB_TERMS, 'adb-terms', 'adb-terms-cancel'],
    ['extension prompt', ExtensionPromptBar, EXTENSION_PROMPT, 'extension-prompt', 'extension-prompt-decline'],
  ] as const)('the %s bar hands it back on its close button', async (_name, component, command, testid, close) => {
    const { wrapper } = await openBar(component, command, testid);
    await wrapper.get(`[data-testid="${close}"]`).trigger('click');
    await settle();
    expect(document.activeElement).toBe(opener);
  });

  it('leaves the focus where it went when leaving the size field closes the bar', async () => {
    const { wrapper } = await openBar(SizeInputBar, 'view.set_size', 'size-input');
    const elsewhere = document.createElement('button');
    document.body.append(elsewhere);
    elsewhere.focus();
    await settle();
    expect(wrapper.find('[data-testid="size-input"]').exists()).toBe(false);
    expect(document.activeElement).toBe(elsewhere);
    elsewhere.remove();
  });
});
