// The page script of the Framework DevTools plugin (RB-080-24), built into ../page/bridge.js. It
// runs in the plugin's isolated world of every view at `document-start` and relays, in the top
// frame only: what the Vue and React backends in the main world dispatch on `document`
// (`outEvent`) to the panels over `rbPlugin.emit` - chunked under the bridge's message limit -
// and the probe's report the same way; what the panels post back (`rbPlugin.on`) to the
// backends (`inEvent`). When the host stops it, both backends get `disconnect`.
//
// The page is untrusted and can dispatch these events itself (RB-100-35): a backend's events
// are listened to only while its panel is connected (from the panel's `connect` post to its
// `disconnect`; the backends speak only then), a message longer than `MAX_RELAY_CHARS` and a
// probe report longer than `MAX_PROBE_CHARS` are dropped. The probe's report is listened to
// all along - an open panel learns from it which views have a framework - and is small. The
// host forwards every `emit` to the panels window without a rate limit, so these bounds are
// the relay's own.

import type { Framework } from './protocol';
import {
  FRAMEWORKS,
  FRAMEWORK_EVENT,
  MAX_PROBE_CHARS,
  MAX_RELAY_CHARS,
  inEvent,
  isPost,
  outEvent,
  relays,
} from './protocol';

/** Starts the relay in `win` with `bridge` (the host's `rbPlugin`); false in a child frame. */
export function installRelay(win: Window, bridge: RbPluginBridge): boolean {
  if (win !== win.top) return false;
  const doc = win.document;
  const CustomEventCtor = (win as Window & typeof globalThis).CustomEvent;
  const stringify = JSON.stringify;
  let nextId = 1;
  /** The backends whose panel is connected, with the listener on their `outEvent`. */
  const listening = new Map<Framework, (event: Event) => void>();

  const detailOf = (event: Event, max: number): string | null => {
    const detail: unknown = (event as CustomEvent<unknown>).detail;
    return typeof detail === 'string' && detail.length <= max ? detail : null;
  };
  const toPage = (framework: Framework, text: string): void => {
    doc.dispatchEvent(new CustomEventCtor(inEvent(framework), { detail: text }));
  };
  const emit = (message: unknown): void => {
    try {
      bridge.emit(message);
    } catch {
      // Over the limit even as a chunk, or the bridge is gone: the message is lost, the
      // next one goes.
    }
  };

  const listen = (framework: Framework): void => {
    if (listening.has(framework)) return;
    const listener = (event: Event): void => {
      const text = detailOf(event, MAX_RELAY_CHARS);
      if (text === null) return;
      for (const relay of relays(framework, text, nextId++)) emit(relay);
    };
    doc.addEventListener(outEvent(framework), listener);
    listening.set(framework, listener);
  };
  const unlisten = (framework: Framework): void => {
    const listener = listening.get(framework);
    if (listener === undefined) return;
    doc.removeEventListener(outEvent(framework), listener);
    listening.delete(framework);
  };

  const probe = (event: Event): void => {
    const text = detailOf(event, MAX_PROBE_CHARS);
    if (text !== null) emit({ framework: 'probe', text });
  };
  doc.addEventListener(FRAMEWORK_EVENT, probe);

  const unsubscribe = bridge.on((message) => {
    if (!isPost(message)) return;
    const { framework, envelope } = message;
    // Before the backend hears `connect`: it may answer at once.
    if (envelope.t === 'connect') listen(framework);
    if (envelope.t === 'disconnect') unlisten(framework);
    toPage(framework, stringify(envelope));
  });
  bridge.onStop(() => {
    unsubscribe();
    doc.removeEventListener(FRAMEWORK_EVENT, probe);
    for (const framework of FRAMEWORKS) unlisten(framework);
    for (const framework of FRAMEWORKS) toPage(framework, stringify({ t: 'disconnect' }));
  });
  return true;
}
