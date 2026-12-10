// The console panel in a window of its own, for its tests (RB-080-84): the panels window is
// played by spying on postMessage and dispatching `message` events from window.parent (the test
// window itself). The clocks are fake, so a poll runs only when a test advances them.
import { vi } from 'vitest';
import { nextTick } from 'vue';
import { fromPanelsWindow, mountPanelForTest, type MountedPanel, type Posted } from '../../../web-common/panel-ui/src/testing';
import App from './panel/App.vue';

export const posted: Posted[] = [];
let mounted: MountedPanel | undefined;

export async function settle(): Promise<void> {
  for (let i = 0; i < 10; i++) await Promise.resolve();
  await nextTick();
  // The virtualizer draws on the next frame.
  vi.advanceTimersToNextFrame();
  for (let i = 0; i < 4; i++) await Promise.resolve();
  await nextTick();
}

export async function host(data: unknown): Promise<void> {
  fromPanelsWindow(data);
  await settle();
}

/** Answers the newest call to `name` with `value` (or fails it with `value` as the code). */
export async function answer(name: string, value: unknown, ok = true): Promise<void> {
  if (!mounted) throw new Error('the panel is not mounted');
  mounted.answer(name, value, ok);
  await settle();
}

export const $ = <T extends HTMLElement = HTMLElement>(selector: string): T => document.querySelector<T>(selector) as T;

/** Types `value` into the field `selector` (an input or a textarea) as a person would. */
export async function type(selector: string, value: string): Promise<void> {
  const field = $<HTMLInputElement>(selector);
  field.value = value;
  field.dispatchEvent(new Event('input', { bubbles: true }));
  await settle();
}

/** Mounts the panel and sends it `strings`. */
export async function start(strings: Record<string, string>, settings: Record<string, unknown> = {}): Promise<void> {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'setInterval', 'clearInterval', 'Date', 'requestAnimationFrame', 'cancelAnimationFrame'] });
  posted.length = 0;
  // happy-dom lays nothing out: every element answers a frame-sized box, so the message list's
  // virtualizer sees the room it would have in the panel.
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockReturnValue(900);
  vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(600);
  vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(function (this: HTMLElement) {
    return this.tagName === 'TR' ? 52 : 0;
  });
  mounted = mountPanelForTest(App, { prefix: 'plugin.console.', name: 'console panel', posted });
  await host({ type: 'settings', strings, settings });
}

export function stop(): void {
  mounted?.unmount();
  mounted = undefined;
  vi.useRealTimers();
  vi.restoreAllMocks();
  document.body.innerHTML = '';
}
