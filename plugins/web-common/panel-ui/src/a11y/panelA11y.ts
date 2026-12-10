// The accessibility test every first-party panel runs (RB-090-08): the panel mounted as the
// panels window mounts it, with its English texts, in the dark and the light theme, its calls
// answered as `scripts/e2e.mjs` answers them in Chromium (the plugin's `e2e-panels/<id>.mjs`, an
// empty object without one), then axe-core and the keyboard checks over the whole document.
// A panel's `src/a11y.test.ts` is one call: `describePanelA11y('<id>', App)`.

import { existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { nextTick, type Component } from 'vue';
import { mountPanel } from '../mount';
import { panelStrings } from '../testing';
import { a11yFindings, NO_FINDINGS } from './index';

const PANEL_UI = join(dirname(fileURLToPath(import.meta.url)), '..', '..');

/** A call of the panel, as `postMessage` carries it to the panels window. */
export interface PanelCall {
  type: 'call';
  id: number;
  tool?: string;
  command?: string;
  args?: Record<string, unknown>;
}

/** How the test answers the panel: the value of each call, the plugin's settings. */
export interface PanelSpec {
  answer?: (call: PanelCall) => unknown;
  settings?: Record<string, unknown>;
  /** What a person does before the check, to bring the panel to its filled state. */
  prepare?: () => void | Promise<void>;
}

/** The canned answers `scripts/e2e.mjs` gives `plugin`'s panel, if it has a spec there. */
export async function e2eSpec(plugin: string): Promise<PanelSpec> {
  const file = join(PANEL_UI, 'scripts', 'e2e-panels', `${plugin}.mjs`);
  if (!existsSync(file)) return {};
  const module = (await import(/* @vite-ignore */ pathToFileURL(file).href)) as { default: PanelSpec };
  return module.default;
}

/** The panels window as a test plays it: `host` delivers a message to the panel; `settle` waits
 *  until the panel drew and has the answer of every call it sent, then for the re-render. */
export interface PlayedPanelsWindow {
  host(data: unknown): void;
  settle(): Promise<void>;
}

/**
 * Plays the panels window for the panel mounted next (`window.postMessage` mocked until
 * `vi.restoreAllMocks`): the settings it asks for and each call's value as `spec` answers it, a
 * timer turn later, as a message would come. `settle` waits on the answers themselves - each one
 * awaited, then a timer turn for what it set off (the next call, a render) - and has no deadline
 * of its own: a chain of calls under load takes as long as it takes, the hook's timeout is the
 * give-up (RB-100-60; a `vi.waitFor` with its 1 s gave up first under parallel load). The answers
 * are this play's own: one a previous test left on its way is not waited for.
 */
export function playPanelsWindow(spec: PanelSpec, settings: unknown): PlayedPanelsWindow {
  let answers: Promise<void>[] = [];
  const host = (data: unknown): void => {
    window.dispatchEvent(new MessageEvent('message', { data, source: window }));
  };
  const later = (data: () => unknown): void => {
    answers.push(new Promise<void>((resolve) => setTimeout(() => {
      host(data());
      resolve();
    }, 0)));
  };
  vi.spyOn(window, 'postMessage').mockImplementation((message: unknown) => {
    const sent = message as { type?: string };
    if (sent.type === 'settings') later(() => settings);
    if (sent.type === 'call') {
      const call = message as PanelCall;
      const value = spec.answer?.(call) ?? {};
      later(() => ({ type: 'result', id: call.id, ok: true, value }));
    }
  });
  const drawn = (): boolean => (document.getElementById('app')?.childElementCount ?? 0) > 0;
  return {
    host,
    async settle() {
      for (;;) {
        const waiting = answers;
        answers = [];
        await Promise.all(waiting);
        // A timer turn: the microtasks an answer set off have run, a call they made is counted.
        await new Promise<void>((resolve) => setTimeout(resolve, 0));
        if (answers.length === 0 && drawn()) break;
      }
      await nextTick();
    },
  };
}

/** The panel of `plugin` passes axe-core and the keyboard checks in both themes. */
export function describePanelA11y(plugin: string, root: Component, own: PanelSpec = {}): void {
  describe.each(['dark', 'light'] as const)(`the ${plugin} panel's accessibility, %s`, (theme) => {
    let unmount: () => void = () => undefined;

    beforeEach(async () => {
      const spec = { ...(await e2eSpec(plugin)), ...own };
      const strings = panelStrings(plugin);
      const settings = { type: 'settings', strings, settings: { ...spec.settings, 'ui.theme': theme } };
      document.body.innerHTML = '<div id="app"></div>';
      const played = playPanelsWindow(spec, settings);
      unmount = mountPanel(root, { prefix: `plugin.${plugin}.`, name: `${plugin} panel` }).unmount;
      played.host(settings);
      await played.settle();
      if (spec.prepare) {
        await spec.prepare();
        await played.settle();
      }
    });

    afterEach(() => {
      unmount();
      vi.restoreAllMocks();
      document.body.replaceChildren();
      document.documentElement.classList.remove('dark');
    });

    it('draws in its theme and finds nothing', async () => {
      expect(document.documentElement.classList.contains('dark')).toBe(theme === 'dark');
      expect(document.querySelector('#app')?.textContent?.trim() ?? '', 'the panel drew its texts').not.toBe('');
      expect(await a11yFindings()).toEqual(NO_FINDINGS);
    });
  });
}
