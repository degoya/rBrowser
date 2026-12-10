import { beforeEach, describe, expect, it } from 'vitest';
import { installRelay } from './bridge';
import { CHUNK_CHARS, FRAMEWORK_EVENT, MAX_CHUNKS, MAX_PROBE_CHARS, MAX_RELAY_CHARS, inEvent, outEvent } from './protocol';

interface FakeBridge extends RbPluginBridge {
  emitted: unknown[];
  listeners: ((message: unknown) => void)[];
  stops: (() => void)[];
}

function fakeBridge(): FakeBridge {
  const bridge: FakeBridge = {
    id: 'framework-devtools',
    view: 4,
    maxMessageBytes: 65536,
    emitted: [],
    listeners: [],
    stops: [],
    send: () => Promise.resolve(null),
    emit(message) {
      bridge.emitted.push(message);
    },
    on(listener) {
      bridge.listeners.push(listener);
      return () => {
        bridge.listeners = bridge.listeners.filter((l) => l !== listener);
      };
    },
    onStop(listener) {
      bridge.stops.push(listener);
      return () => undefined;
    },
  };
  return bridge;
}

function dispatch(name: string, detail: unknown): void {
  document.dispatchEvent(new CustomEvent(name, { detail }));
}

function inbox(name: string): string[] {
  const seen: string[] = [];
  document.addEventListener(name, (event) => seen.push((event as CustomEvent<string>).detail));
  return seen;
}

/** The panel's post of `envelope` for `framework`, as the component hands it to the page script. */
function post(bridge: FakeBridge, framework: string, t: 'connect' | 'disconnect'): void {
  for (const listener of [...bridge.listeners]) listener({ framework, envelope: { t } });
}

beforeEach(() => {
  document.body.innerHTML = '<div id="app"></div>';
});

describe('installRelay', () => {
  it("relays a backend's message to the panel whole, a long one in chunks", () => {
    const bridge = fakeBridge();
    expect(installRelay(window, bridge)).toBe(true);
    post(bridge, 'react', 'connect');
    post(bridge, 'vue', 'connect');
    dispatch(outEvent('react'), '{"t":"m","d":{"event":"operations"}}');
    expect(bridge.emitted).toEqual([{ framework: 'react', text: '{"t":"m","d":{"event":"operations"}}' }]);
    const long = 'x'.repeat(CHUNK_CHARS * 2 + 1);
    dispatch(outEvent('vue'), long);
    const parts = bridge.emitted.slice(1) as { framework: string; text: string; id: number; i: number; n: number }[];
    expect(parts).toHaveLength(3);
    expect(parts.map((p) => [p.framework, p.id, p.i, p.n])).toEqual([
      ['vue', 2, 0, 3],
      ['vue', 2, 1, 3],
      ['vue', 2, 2, 3],
    ]);
    expect(parts.map((p) => p.text).join('')).toBe(long);
    bridge.stops.forEach((stop) => stop());
  });

  it("relays the probe's report and ignores details that are no text", () => {
    const bridge = fakeBridge();
    installRelay(window, bridge);
    dispatch(FRAMEWORK_EVENT, '{"vue":{"hook":true,"devtools":true}}');
    dispatch(FRAMEWORK_EVENT, { vue: { hook: true, devtools: true } });
    dispatch(outEvent('react'), 42);
    expect(bridge.emitted).toEqual([{ framework: 'probe', text: '{"vue":{"hook":true,"devtools":true}}' }]);
    bridge.stops.forEach((stop) => stop());
  });

  it("hands the panel's posts to the backend and nothing else", () => {
    const bridge = fakeBridge();
    installRelay(window, bridge);
    const react = inbox(inEvent('react'));
    const vue = inbox(inEvent('vue'));
    for (const listener of bridge.listeners) {
      listener({ framework: 'react', envelope: { t: 'connect' } });
      listener({ framework: 'react', envelope: { t: 'm', d: { event: 'inspectElement', payload: 1 } } });
      listener({ framework: 'vue', envelope: { t: 'nope' } });
      listener('connect');
    }
    expect(react).toEqual(['{"t":"connect"}', '{"t":"m","d":{"event":"inspectElement","payload":1}}']);
    expect(vue).toEqual([]);
    bridge.stops.forEach((stop) => stop());
  });

  it('tells both backends to disconnect when stopped, then relays nothing', () => {
    const bridge = fakeBridge();
    installRelay(window, bridge);
    const react = inbox(inEvent('react'));
    const vue = inbox(inEvent('vue'));
    bridge.stops.forEach((stop) => stop());
    expect(react).toEqual(['{"t":"disconnect"}']);
    expect(vue).toEqual(['{"t":"disconnect"}']);
    expect(bridge.listeners).toEqual([]);
    dispatch(outEvent('react'), 'late');
    expect(bridge.emitted).toEqual([]);
  });

  it('relays nothing over the message limit and a message at it in full (RB-100-35)', () => {
    const bridge = fakeBridge();
    installRelay(window, bridge);
    post(bridge, 'react', 'connect');
    dispatch(outEvent('react'), 'x'.repeat(MAX_RELAY_CHARS + 1));
    expect(bridge.emitted).toEqual([]);
    const most = 'y'.repeat(MAX_RELAY_CHARS);
    dispatch(outEvent('react'), most);
    const parts = bridge.emitted as { text: string; n: number }[];
    expect(parts).toHaveLength(Math.ceil(MAX_RELAY_CHARS / CHUNK_CHARS));
    expect(parts.every((part) => part.n === parts.length && part.n <= MAX_CHUNKS)).toBe(true);
    expect(parts.map((part) => part.text).join('')).toBe(most);
    bridge.stops.forEach((stop) => stop());
  });

  it("relays no probe report over a valid report's size (RB-100-35)", () => {
    const bridge = fakeBridge();
    installRelay(window, bridge);
    dispatch(FRAMEWORK_EVENT, `{"vue":{"version":"${'9'.repeat(MAX_PROBE_CHARS)}"}}`);
    expect(bridge.emitted).toEqual([]);
    bridge.stops.forEach((stop) => stop());
  });

  it('listens to a backend only while its panel is connected (RB-100-35)', () => {
    const bridge = fakeBridge();
    installRelay(window, bridge);
    // No panel: the page's own events go nowhere.
    dispatch(outEvent('react'), 'before');
    expect(bridge.emitted).toEqual([]);
    // The backend may answer `connect` at once: the relay listens before it hears it.
    const answer = (): void => dispatch(outEvent('react'), 'hello');
    document.addEventListener(inEvent('react'), answer);
    post(bridge, 'react', 'connect');
    document.removeEventListener(inEvent('react'), answer);
    dispatch(outEvent('vue'), 'other framework');
    dispatch(outEvent('react'), 'open');
    post(bridge, 'react', 'connect');
    dispatch(outEvent('react'), 'once');
    post(bridge, 'react', 'disconnect');
    dispatch(outEvent('react'), 'after');
    expect(bridge.emitted).toEqual([
      { framework: 'react', text: 'hello' },
      { framework: 'react', text: 'open' },
      { framework: 'react', text: 'once' },
    ]);
    bridge.stops.forEach((stop) => stop());
  });

  it('survives an emit that throws and does nothing in a child frame', () => {
    const bridge = fakeBridge();
    bridge.emit = () => {
      throw new Error('plugins.error.too_large');
    };
    installRelay(window, bridge);
    post(bridge, 'react', 'connect');
    expect(() => dispatch(outEvent('react'), 'x')).not.toThrow();
    bridge.stops.forEach((stop) => stop());
    const frame = { top: {} } as unknown as Window;
    expect(installRelay(frame, fakeBridge())).toBe(false);
  });
});
