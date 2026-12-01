// RB-100-11: under the own CEF runtime's folder, the settings show why it cannot start, or its
// path and the SHA-256 of its library to confirm; the confirmation names exactly what was shown.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { mount, type VueWrapper } from '@vue/test-utils';
import ui from '@nuxt/ui/vue-plugin';
import { createPagesI18n } from '../i18n/pages';
import { IpcClient } from '../ipc/client';
import { CEF_RUNTIME_RECHECK_MS } from '../ipc/cefRuntime';
import type { CefRuntimeState, CoreToShell, ShellToCore } from '../ipc/protocol';
import CefRuntime from './CefRuntime.vue';
import { settle } from './test/mountPage';

const PATH = 'C:/cef/cef_binary_158.0.6_windows64';
const SHA = 'ab'.repeat(32);
const EXPECTED = '158.0.6+g23f1736+chromium-158.0.8127.89';

let current: VueWrapper | null = null;
afterEach(() => {
  vi.useRealTimers();
  current?.unmount();
  current = null;
});

function base(more: Partial<CefRuntimeState> = {}): CefRuntimeState {
  return { supported: true, expected: EXPECTED, running: 'bundled', confirmed: false, ...more };
}

/** The component over a core whose state is `state` until a confirmation (`confirmOk`). */
async function setup(state: CefRuntimeState, confirmOk = true) {
  const sent: ShellToCore[] = [];
  let now = state;
  const client = new IpcClient({
    send: async (message): Promise<CoreToShell> => {
      sent.push(message);
      if (message.type === 'getCefRuntime') {
        return { type: 'cefRuntime', ...now };
      }
      if (message.type === 'confirmCefRuntime') {
        if (!confirmOk) throw new Error('refused');
        now = { ...now, confirmed: true };
        return { type: 'cefRuntime', ...now };
      }
      return { type: 'ack' };
    },
    subscribe: () => () => undefined,
  });
  const wrapper = mount(CefRuntime, {
    props: { client, value: state.path ?? '' },
    attachTo: document.body,
    global: { plugins: [ui, createPagesI18n()] },
  });
  current = wrapper;
  await settle();
  return { wrapper, sent };
}

describe('the own CEF runtime under its setting', () => {
  it('asks to confirm the path and the SHA-256 it shows, and sends exactly those', async () => {
    const { wrapper, sent } = await setup(base({ path: PATH, sha256: SHA }));
    expect(wrapper.get('[data-testid="cef-runtime-path"]').text()).toBe(PATH);
    expect(wrapper.get('[data-testid="cef-runtime-sha256"]').text()).toBe(SHA);
    await wrapper.get('[data-testid="cef-runtime-use"]').trigger('click');
    await settle();
    expect(sent.filter((m) => m.type === 'confirmCefRuntime')).toEqual([
      { type: 'confirmCefRuntime', path: PATH, sha256: SHA },
    ]);
    expect(wrapper.find('[data-testid="cef-runtime-confirm"]').exists()).toBe(false);
    expect(wrapper.find('[data-testid="cef-runtime-confirmed"]').exists()).toBe(true);
    await wrapper.get('[data-testid="cef-runtime-restart"]').trigger('click');
    await settle();
    expect(sent.at(-1)).toEqual({ type: 'runCommand', id: 'app.restart', args: {} });
  });

  it('shows why a folder cannot start and offers no confirmation', async () => {
    const { wrapper } = await setup(
      base({ path: PATH, problem: { key: 'cefruntime.problem.version', args: { expected: EXPECTED, found: '157.0.1', path: PATH } } }),
    );
    expect(wrapper.find('[data-testid="cef-runtime-problem"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="cef-runtime-use"]').exists()).toBe(false);
  });

  it('keeps asking when the core refuses the confirmation', async () => {
    const { wrapper } = await setup(base({ path: PATH, sha256: SHA }), false);
    await wrapper.get('[data-testid="cef-runtime-use"]').trigger('click');
    await settle();
    expect(wrapper.find('[data-testid="cef-runtime-failed"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="cef-runtime-use"]').exists()).toBe(true);
  });

  it('asks again a moment after the setting changes, and says where it is unavailable', async () => {
    const { wrapper, sent } = await setup(base({ supported: false }));
    expect(wrapper.find('[data-testid="cef-runtime-unsupported"]').exists()).toBe(true);
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    await wrapper.setProps({ value: 'C:/c' });
    await wrapper.setProps({ value: 'C:/ce' });
    await wrapper.setProps({ value: PATH });
    await vi.advanceTimersByTimeAsync(CEF_RUNTIME_RECHECK_MS);
    vi.useRealTimers();
    await settle();
    expect(sent.filter((m) => m.type === 'getCefRuntime'), 'one check for the three changes').toHaveLength(2);
  });

  it('drops an answer for another folder than the field names', async () => {
    const { wrapper } = await setup(base({ path: 'C:/old', sha256: SHA }));
    expect(wrapper.find('[data-testid="cef-runtime-confirm"]').exists()).toBe(true);
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    await wrapper.setProps({ value: PATH });
    await vi.advanceTimersByTimeAsync(CEF_RUNTIME_RECHECK_MS);
    vi.useRealTimers();
    await settle();
    // The core still answers for C:/old: the shown folder stays the last one that matched.
    expect(wrapper.get('[data-testid="cef-runtime-path"]').text()).toBe('C:/old');
  });
});
