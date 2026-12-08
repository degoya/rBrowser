// RB-090-08: the surfaces that only show in the middle of a flow pass axe-core's WCAG 2.2 A and AA
// rules and the keyboard checks, in the dark and the light theme - every step of the setup
// wizard with a project set up (the AI agent step's two ways included, RB-091-09), the error
// toast at the top as an action's failure shows it (RB-094-20), and the catalogue's install
// dialog, which Esc closes.

import ui from '@nuxt/ui/vue-plugin';
import { mount, type VueWrapper } from '@vue/test-utils';
import { afterEach, describe, expect, it } from 'vitest';
import SetupWizard from '../firstrun/SetupWizard.vue';
import { wizardCore } from '../firstrun/testing';
import { createShellI18n } from '../i18n';
import type { IpcClient } from '../ipc/client';
import type { CoreToShell } from '../ipc/protocol';
import ErrorToast from '../notify/ErrorToast.vue';
import type { PanelRequest } from '../panels/protocol';
import CatalogPanel from '../settings/plugins/CatalogPanel.vue';
import { SAMPLE_CATALOG, SAMPLE_REVIEW } from '../settings/plugins/catalogSample';
import { settle } from '../settings/test/mountPage';
import { inertBehindModals } from '../../../plugins/web-common/panel-ui/src/inertBehindModal';
import { a11yFindings, NO_FINDINGS } from '../test/a11y';
import { escapeLeaves } from '../test/keyboard';
import { mountWithShell } from '../test/mountShell';
import { clearTheme, THEMES, useTheme } from '../test/theme';

let current: VueWrapper | null = null;
let stopInert: () => void = () => undefined;
afterEach(() => {
  stopInert();
  current?.unmount();
  current = null;
  document.body.replaceChildren();
  window.location.hash = '';
  clearTheme();
});

/** The steps after the welcome, as "Next" reaches them. */
const LATER_STEPS = ['setup-project', 'setup-basics', 'setup-agent', 'setup-done'];

describe.each(THEMES)('axe-core and the keyboard over the flows, %s', (theme) => {
  it('finds nothing in any step of the setup wizard', async () => {
    useTheme(theme);
    const fake = wizardCore(true, true, '/home/dev/site');
    current = mount(SetupWizard, {
      props: { client: fake.client, routeKey: null },
      attachTo: document.body,
      global: { plugins: [ui, createShellI18n()] },
    });
    await settle();
    const found: Record<string, unknown> = {};
    const check = async (step: string): Promise<void> => {
      expect(document.querySelector(`[data-testid="${step}"]`), step).not.toBeNull();
      const findings = await a11yFindings();
      if (JSON.stringify(findings) !== JSON.stringify(NO_FINDINGS)) found[step] = findings;
    };
    await check('setup-welcome');
    await current.get('[data-testid="setup-start"]').trigger('click');
    await settle();
    await check('setup-plugins');
    for (const step of LATER_STEPS) {
      await current.get('[data-testid="setup-next"]').trigger('click');
      await settle();
      await settle();
      await check(step);
    }
    expect(found).toEqual({});
  });

  it('finds nothing in the AI agent step opened by its route (RB-091-09)', async () => {
    useTheme(theme);
    const fake = wizardCore(true, true, '/home/dev/site');
    current = mount(SetupWizard, {
      props: { client: fake.client, routeKey: 'agent' },
      attachTo: document.body,
      global: { plugins: [ui, createShellI18n()] },
    });
    await settle();
    await settle();
    expect(document.querySelector('[data-testid="setup-agent"]')).not.toBeNull();
    expect(await a11yFindings()).toEqual(NO_FINDINGS);
  });

  it('finds nothing in the error toast as a failed action shows it (RB-094-20)', async () => {
    let push: (message: CoreToShell) => void = () => undefined;
    const subscribe = (listener: (message: CoreToShell) => void) => {
      push = listener;
      return () => undefined;
    };
    const { wrapper, shell } = await mountWithShell(ErrorToast, { mount: { props: { subscribe } }, theme });
    current = wrapper;
    await shell.send({ type: 'runCommand', id: 'view.add_android' });
    push({
      type: 'notification',
      level: 'error',
      messageKey: 'engines.android.notice.add_failed',
      args: { error: 'No Android device is connected over USB with USB debugging on.' },
      settingsKey: 'engines.android.adbPath',
    });
    await settle();
    expect(document.querySelector('[data-testid="error-toast"]')).not.toBeNull();
    expect(document.querySelector('[data-testid="error-toast-retry"]')).not.toBeNull();
    expect(await a11yFindings()).toEqual(NO_FINDINGS);
  });

  it('finds nothing in the catalogue install dialog, and Esc closes it', async () => {
    useTheme(theme);
    // As every page of the shell mounts (`bootstrap.ts`): what the dialog hides is inert.
    stopInert = inertBehindModals(document);
    const client = {
      async expect(message: { type: string; request: PanelRequest }) {
        const answers: Record<string, unknown> = { catalog: SAMPLE_CATALOG, catalogPrepare: SAMPLE_REVIEW };
        return { type: 'pluginPanel', message: answers[message.request.op] ?? { value: { restart: false } } };
      },
      on: () => () => undefined,
    } as unknown as IpcClient;
    current = mount(CatalogPanel, { props: { client }, attachTo: document.body, global: { plugins: [ui, createShellI18n()] } });
    await settle();
    await current.get('[data-plugin="todo"] [data-testid="catalog-install"]').trigger('click');
    await settle();
    const dialog = document.querySelector<HTMLElement>('[role="dialog"]');
    expect(dialog).not.toBeNull();
    expect(await a11yFindings()).toEqual(NO_FINDINGS);
    expect(await escapeLeaves(dialog as HTMLElement, settle)).toBe(true);
  });
});
