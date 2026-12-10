// What a panel's tests mount it with (RB-100-45), never part of a bundle: the panel on `#app` as
// the panel frame mounts it, the panels window played by spying on `postMessage` and dispatching
// `message` events from `window.parent` (the test window itself), and the plugin's English texts
// as the panels window sends them. A panel's own harness adds what only it needs (fake clocks, a
// layout for a virtualizer, the sandbox's form rule) and settles as its components need.

import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { vi } from 'vitest';
import type { Component } from 'vue';
import { mountPanel } from './mount';

const PLUGINS = join(dirname(fileURLToPath(import.meta.url)), '..', '..', '..');

/** A message the panel posted to the panels window. */
export type Posted = { type?: string; id?: number; tool?: string; command?: string; args?: Record<string, unknown> } & Record<string, unknown>;

/** A locale file's texts by full key (`{ "panel": { "title": "x" } }` as `panel.title`). */
export function flattenTexts(value: unknown, prefix = '', into: Record<string, string> = {}): Record<string, string> {
  if (typeof value === 'string') into[prefix] = value;
  else if (value !== null && typeof value === 'object') {
    for (const [key, child] of Object.entries(value)) flattenTexts(child, prefix === '' ? key : `${prefix}.${key}`, into);
  }
  return into;
}

/** The English texts the panels window sends `plugin`'s panel: its own and the shell's
 * `plugins.*` (the host's failures). */
export function panelStrings(plugin: string): Record<string, string> {
  const own = flattenTexts(JSON.parse(readFileSync(join(PLUGINS, plugin, 'locales', 'en.json'), 'utf8')));
  const shell = flattenTexts(JSON.parse(readFileSync(join(PLUGINS, '..', 'locales', 'en.json'), 'utf8')));
  const shared = Object.fromEntries(Object.entries(shell).filter(([key]) => key.startsWith('plugins.')));
  return { ...shared, ...own };
}

/** A message of the panels window to the panel. */
export function fromPanelsWindow(data: unknown): void {
  window.dispatchEvent(new MessageEvent('message', { data, source: window.parent }));
}

/** A panel mounted for a test. */
export interface MountedPanel {
  /** What the panel posted, in order; `posted.length = 0` forgets it. */
  posted: Posted[];
  /** Answers the newest call to `name` (a tool or a command) with `value`, or fails it with the
   * code `value`. Throws when the panel made no such call. */
  answer(name: string, value: unknown, ok?: boolean): void;
  /** Takes the panel down. */
  unmount(): void;
}

export interface TestMountOptions {
  /** The plugin's text prefix, `plugin.<id>.`. */
  prefix: string;
  /** The panel's name in the log. */
  name: string;
  /** Records a structured clone of each message, as the frame's `postMessage` clones it: a Vue
   * reactive value in a message throws `DataCloneError` as in Chromium. */
  clone?: boolean;
  /** The array the messages go to (a harness's own); a new one without. */
  posted?: Posted[];
}

/** Mounts `app` on a fresh `#app` with its posts recorded. `vi.restoreAllMocks()` ends the spy. */
export function mountPanelForTest(app: Component, options: TestMountOptions): MountedPanel {
  const posted = options.posted ?? [];
  document.body.innerHTML = '<div id="app"></div>';
  vi.spyOn(window.parent, 'postMessage').mockImplementation((message: unknown) => {
    posted.push((options.clone ? structuredClone(message) : message) as Posted);
  });
  const { unmount } = mountPanel(app, { prefix: options.prefix, name: options.name });
  return {
    posted,
    answer(name, value, ok = true) {
      const call = [...posted].reverse().find((m) => m.type === 'call' && (m.tool === name || m.command === name));
      if (!call) throw new Error(`no call to ${name}`);
      fromPanelsWindow(ok ? { type: 'result', id: call.id, ok: true, value } : { type: 'result', id: call.id, ok: false, error: value });
    },
    unmount,
  };
}
