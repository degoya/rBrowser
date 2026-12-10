// A Nuxt UI panel's link to the plugin panels window (RB-080-83), the same protocol as every
// panel (docs/plugins.md, "Panels"): it asks for its texts with `{ type: 'settings' }` through
// texts.js (`PanelTexts`, again every second until they arrive), takes `settings` (the texts,
// the plugin's settings and `ui.theme`), `result` (the answer to a `call`) and the host's
// `event`s, and posts `call`s - their arguments as plain data, a call it could not post failed
// with `plugins.panel.not_sent` and its reason (RB-096-13). Only the panels window -
// `window.parent` - is listened to. The state is reactive, so a component re-renders when the
// texts arrive or change.

import { ref, type Ref } from 'vue';
import { errorText, onMissingText, type Params, type Strings, textOf } from './format';

export type CallTarget = { tool: string; command?: never } | { command: string; tool?: never };

/** A failed call: `message` is the code, `params` its parameters (the reason among them). */
export interface CallError extends Error {
  params?: Params;
}

export interface Panel {
  /** The texts by full key. */
  readonly strings: Ref<Strings>;
  /** The settings of the last `settings` message (the plugin's keys and `ui.theme`). */
  readonly settings: Ref<Record<string, unknown>>;
  /** Whether the texts arrived. */
  readonly ready: Ref<boolean>;
  /** The host said a call waits for a running call of the plugin (`plugins.panel.waiting`). */
  readonly waiting: Ref<boolean>;
  /** The text of `key` below the plugin's prefix, formatted; the key when the locale lacks it. */
  t(key: string, params?: Params): string;
  /** The sentence for a failed call (a `CallError` or anything else thrown). */
  error(failure: unknown): string;
  /** Runs the plugin's tool or command; rejects with a `CallError`. */
  call(target: CallTarget, args?: unknown): Promise<unknown>;
  /** Posts a message to the panels window as it is (a host action such as `open_link`). */
  post(message: Record<string, unknown>): void;
  /** Opens the settings window at `key` - a key, a section or a category, the core's too - on a
   * user's click (the host's `open_settings`, RB-096-11). */
  openSettings(key: string): void;
  /** Calls `listener` on every `settings` message, `first` the first time. */
  onSettings(listener: (first: boolean) => void): void;
}

interface TextsOf {
  ask(): void;
  take(next: unknown): boolean;
  missing(key: string): void;
}

type Waiting = { resolve: (value: unknown) => void; reject: (error: Error) => void };

/** The code of a call the frame could not post (RB-096-13): its `reason` says why. */
export const NOT_SENT = 'plugins.panel.not_sent';
/** The host's sentence for a failure without a text of its own. */
const CALL_FAILED_KEY = 'plugins.panel.call_failed';
/** A failure's code as the host writes it (`plugins.error.busy`, `plugin.<id>.errors.<name>`). */
const CODE = /^[a-z][a-z0-9_-]*(\.[a-z0-9_-]+)+$/;

/** A call's arguments as plain JSON data (RB-096-13). The frame's `postMessage` clones its
 * message, and a Vue reactive value - the editor's request, an answer kept in a `ref` - is a
 * Proxy, which the structured clone refuses with a `DataCloneError`; the core reads JSON anyway. */
export function plain(args: unknown): unknown {
  return args === undefined ? {} : (JSON.parse(JSON.stringify(args)) as unknown);
}

/** What went wrong, in words: the exception's name and message. */
function reasonOf(failure: unknown): string {
  const text = failure instanceof Error ? `${failure.name}: ${failure.message}` : String(failure);
  return text.slice(0, 200);
}

export interface PanelOptions {
  /** The plugin's text prefix, `plugin.<id>.`. */
  prefix: string;
  /** The panel's name in the log. */
  name: string;
  /** Called with the settings of every `settings` message (the theme and the text size). */
  onTheme?: (settings: Record<string, unknown>) => void;
  win?: Window;
}

/** The panel's link; `start()` listens and asks for the texts, and returns what stops listening. */
export function createPanel(options: PanelOptions): Panel & { start(): () => void } {
  const win = options.win ?? window;
  const texts: TextsOf = (globalThis as unknown as { PanelTexts: { create(prefix: string, name: string): TextsOf } }).PanelTexts.create(
    options.prefix,
    options.name,
  );
  const strings = ref<Strings>({});
  const settings = ref<Record<string, unknown>>({});
  const ready = ref(false);
  const waiting = ref(false);
  const pending = new Map<number, Waiting>();
  const listeners: ((first: boolean) => void)[] = [];
  let next = 1;

  // The frame's one panel: a model's textOf reports a missing key to its log too.
  onMissingText((key) => texts.missing(key));

  function t(key: string, params: Params = {}): string {
    return textOf(strings.value, options.prefix + key, params, key);
  }

  function error(failure: unknown): string {
    const params = failure instanceof Error ? (failure as CallError).params : undefined;
    const text = failure instanceof Error ? failure.message : String(failure);
    if (params || CODE.test(text.split(' ', 1)[0] ?? '')) return errorText(strings.value, text, params);
    // An exception of the panel itself (RB-096-13): the generic sentence and what went wrong.
    const reason = reasonOf(failure);
    console.warn(`${options.name}: ${CALL_FAILED_KEY} reason=${reason}`);
    return errorText(strings.value, CALL_FAILED_KEY, { reason });
  }

  function call(target: CallTarget, args: unknown = {}): Promise<unknown> {
    const id = next++;
    return new Promise((resolve, reject) => {
      pending.set(id, { resolve, reject });
      try {
        win.parent.postMessage({ type: 'call', id, ...target, args: plain(args) }, '*');
      } catch (failure) {
        // RB-096-13: what never left the frame never reaches the core's log: said here.
        pending.delete(id);
        const reason = reasonOf(failure);
        console.warn(`${options.name}: ${target.tool ?? target.command} was not sent: ${NOT_SENT} reason=${reason}`);
        const unsent: CallError = new Error(NOT_SENT);
        unsent.params = { reason };
        reject(unsent);
      }
    });
  }

  function receive(event: MessageEvent): void {
    if (event.source !== win.parent) return;
    const data = event.data as Record<string, unknown> | null;
    if (!data || typeof data !== 'object') return;
    if (data.type === 'settings') {
      strings.value = (data.strings as Strings | undefined) ?? {};
      settings.value = (data.settings as Record<string, unknown> | undefined) ?? {};
      const first = texts.take(strings.value);
      ready.value = true;
      options.onTheme?.(settings.value);
      for (const listener of listeners) listener(first);
    } else if (data.type === 'result' && typeof data.id === 'number') {
      const one = pending.get(data.id);
      if (!one) return;
      pending.delete(data.id);
      if (pending.size === 0) waiting.value = false;
      if (data.ok) one.resolve(data.value);
      else {
        const failure: CallError = new Error(String(data.error));
        if (data.params && typeof data.params === 'object') failure.params = data.params as Params;
        one.reject(failure);
      }
    } else if (data.type === 'event') {
      const message = data.message as { host?: unknown } | null;
      if (message?.host === 'waiting' && pending.size > 0) waiting.value = true;
    }
  }

  return {
    strings,
    settings,
    ready,
    waiting,
    t,
    error,
    call,
    post: (message) => win.parent.postMessage(message, '*'),
    openSettings: (key) => win.parent.postMessage({ target: 'host', action: 'open_settings', key }, '*'),
    onSettings: (listener) => {
      listeners.push(listener);
    },
    start() {
      win.addEventListener('message', receive);
      texts.ask();
      return () => win.removeEventListener('message', receive);
    },
  };
}
