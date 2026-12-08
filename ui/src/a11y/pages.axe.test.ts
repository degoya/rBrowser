// RB-090-08: every page of the shell passes axe-core's WCAG 2.2 A and AA rules and the keyboard
// checks - the toolbar, the status bar and every route of the pages window - over the mock core,
// in the dark and the light theme. Contrast is measured by `assets/contrast.test.ts` in both
// themes; what needs a layout is in `test/axe.ts`.

import ui from '@nuxt/ui/vue-plugin';
import { mount, type VueWrapper } from '@vue/test-utils';
import { afterEach, describe, expect, it } from 'vitest';
import { h, type Component } from 'vue';
import App from '../App.vue';
import { createShellI18n } from '../i18n';
import { IpcClient } from '../ipc/client';
import { createMockTransport } from '../ipc/mockTransport';
import { PALETTE_CLIENT_KEY } from '../palette/palette';
import PagesApp from '../settings/PagesApp.vue';
import { PAGES } from '../settings/routes';
import { createShell, SHELL_KEY } from '../state/shell';
import StatusBarApp from '../statusbar/StatusBarApp.vue';
import type { ResolvedTheme } from '../theme/theme';
import { a11yFindings, NO_FINDINGS } from '../test/a11y';
import { settle } from '../test/mountShell';
import { clearTheme, THEMES, themedEnv } from '../test/theme';
import { createTrust, TRUST_KEY } from '../trust/trust';

let current: VueWrapper | null = null;
afterEach(() => {
  current?.unmount();
  current = null;
  window.location.hash = '';
  clearTheme();
});

/** Mounts `root` the way its page does: Nuxt UI, i18n, the shell and trust stores, a client. */
async function mountPage(root: Component, theme: ResolvedTheme): Promise<VueWrapper> {
  const mock = createMockTransport();
  const client = new IpcClient(mock);
  const shell = createShell(client, themedEnv(theme));
  await shell.start();
  const wrapper = mount({ render: () => h(root, { client }) }, {
    attachTo: document.body,
    global: {
      plugins: [ui, createShellI18n()],
      provide: { [SHELL_KEY]: shell, [TRUST_KEY]: createTrust(client), [PALETTE_CLIENT_KEY]: client },
    },
  });
  current = wrapper;
  for (let i = 0; i < 3; i += 1) await settle();
  expect(document.documentElement.classList.contains('dark')).toBe(theme === 'dark');
  return wrapper;
}

describe.each(THEMES)('axe-core and the keyboard over the shell pages, %s', (theme) => {
  it('finds nothing in the toolbar page', async () => {
    await mountPage(App, theme);
    expect(await a11yFindings()).toEqual(NO_FINDINGS);
  });

  it('finds nothing in the status bar page', async () => {
    await mountPage(StatusBarApp, theme);
    expect(await a11yFindings()).toEqual(NO_FINDINGS);
  });

  it.each(Object.keys(PAGES))('finds nothing on the route #/%s', async (route) => {
    window.location.hash = `#/${route}`;
    await mountPage(PagesApp, theme);
    expect(await a11yFindings()).toEqual(NO_FINDINGS);
  });
});
