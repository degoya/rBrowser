// The accessibility test every first-party panel runs (RB-090-08): the panel mounted as the
// panels window mounts it, with its English texts, in the dark and the light theme, its calls
// answered as `scripts/e2e.mjs` answers them in Chromium (the plugin's `e2e-panels/<id>.mjs`, an
// empty object without one), then axe-core and the keyboard checks over the whole document.
// A panel's `src/a11y.test.ts` is one call: `describePanelA11y('<id>', App)`.

import { readFileSync, existsSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { nextTick, type Component } from 'vue';
import { mountPanel } from '../mount';
import { a11yFindings, NO_FINDINGS } from './index';

const PANEL_UI = join(dirname(fileURLToPath(import.meta.url)), '..', '..');
const PLUGINS = join(PANEL_UI, '..', '..');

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

function flatten(value: unknown, prefix: string, into: Record<string, string>): Record<string, string> {
  if (typeof value === 'string') into[prefix] = value;
  else if (value !== null && typeof value === 'object') {
    for (const [key, child] of Object.entries(value)) flatten(child, prefix === '' ? key : `${prefix}.${key}`, into);
  }
  return into;
}

/** The English texts a panel gets: the plugin's own and the shell's `plugins.*` (its failures). */
export function panelStrings(plugin: string): Record<string, string> {
  const own = flatten(JSON.parse(readFileSync(join(PLUGINS, plugin, 'locales', 'en.json'), 'utf8')), '', {});
  const shell = flatten(JSON.parse(readFileSync(join(PLUGINS, '..', 'locales', 'en.json'), 'utf8')) as Record<string, unknown>, '', {});
  const shared = Object.fromEntries(Object.entries(shell).filter(([key]) => key.startsWith('plugins.')));
  return { ...shared, ...own };
}

/** The canned answers `scripts/e2e.mjs` gives `plugin`'s panel, if it has a spec there. */
export async function e2eSpec(plugin: string): Promise<PanelSpec> {
  const file = join(PANEL_UI, 'scripts', 'e2e-panels', `${plugin}.mjs`);
  if (!existsSync(file)) return {};
  const module = (await import(/* @vite-ignore */ pathToFileURL(file).href)) as { default: PanelSpec };
  return module.default;
}

/** The panel's calls sent and not yet answered. */
let pending = 0;

/** Waits until the panel drew and every call it sent has its answer, then for the re-render. */
async function settle(): Promise<void> {
  await vi.waitFor(() => {
    if (pending > 0 || document.getElementById('app')?.childElementCount === 0) throw new Error('the panel is still busy');
  });
  await nextTick();
}

/** The panel of `plugin` passes axe-core and the keyboard checks in both themes. */
export function describePanelA11y(plugin: string, root: Component, own: PanelSpec = {}): void {
  describe.each(['dark', 'light'] as const)(`the ${plugin} panel's accessibility, %s`, (theme) => {
    let unmount: () => void = () => undefined;

    beforeEach(async () => {
      const spec = { ...(await e2eSpec(plugin)), ...own };
      const strings = panelStrings(plugin);
      const host = (data: unknown): void => {
        window.dispatchEvent(new MessageEvent('message', { data, source: window }));
      };
      const settings = { type: 'settings', strings, settings: { ...spec.settings, 'ui.theme': theme } };
      document.body.innerHTML = '<div id="app"></div>';
      pending = 0;
      vi.spyOn(window, 'postMessage').mockImplementation((message: unknown) => {
        const sent = message as { type?: string };
        if (sent.type === 'settings') setTimeout(() => host(settings), 0);
        if (sent.type === 'call') {
          const call = message as PanelCall;
          const value = spec.answer?.(call) ?? {};
          pending += 1;
          setTimeout(() => {
            host({ type: 'result', id: call.id, ok: true, value });
            pending -= 1;
          }, 0);
        }
      });
      unmount = mountPanel(root, { prefix: `plugin.${plugin}.`, name: `${plugin} panel` }).unmount;
      host(settings);
      await settle();
      if (spec.prepare) {
        await spec.prepare();
        await settle();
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
