import ui from '@nuxt/ui/vue-plugin';
import { mount } from '@vue/test-utils';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { h } from 'vue';
import { NO_CORE, createTransport, reachesCore } from '../bootstrap';
import { createShellI18n } from '../i18n';
import type { CefWindow } from '../ipc/transport';
import { reportNoCore, withCoreUnreachable } from './coreUnreachable';

afterEach(() => {
  document.body.replaceChildren();
});

// RB-100-20: on the Mac tester's machine the shell took no click. Without CEF's message router
// the shell falls back to a transport that fails every request - every button then did nothing,
// silently. The page says so instead, and the app's log gets the line.
describe('a shell page without the core', () => {
  it('knows the fallback transport from a real one', async () => {
    const win = Object.assign(new EventTarget(), {
      cefQuery: () => 1,
      cefQueryCancel: () => undefined,
    }) as unknown as CefWindow & Window;
    expect(reachesCore(createTransport(win))).toBe(true);
    expect(reachesCore(NO_CORE)).toBe(false);
    await expect(NO_CORE.send({ type: 'getState' } as never)).rejects.toThrow('window.cefQuery is missing');
  });

  it('shows the state as an alert above the page, which stays', () => {
    const Page = { render: () => h('p', { 'data-testid': 'page' }, 'toolbar') };
    const wrapper = mount(withCoreUnreachable(Page), {
      attachTo: document.body,
      global: { plugins: [ui, createShellI18n()] },
    });
    expect(wrapper.get('[data-testid="page"]').text()).toBe('toolbar');
    const alert = wrapper.get('[data-testid="core-unreachable"]');
    expect(alert.attributes('role')).toBe('alert');
    expect(alert.text()).toContain("rBrowser's core is not reachable");
    expect(alert.text()).toContain('its buttons and shortcuts do nothing');
    expect(alert.text()).not.toContain('shell.core_unreachable');
  });

  it('writes the state to the console, which the app logs', () => {
    const log = { error: vi.fn() };
    reportNoCore(log);
    expect(log.error).toHaveBeenCalledOnce();
    expect(String(log.error.mock.calls[0]?.[0])).toContain('core is not reachable');
  });
});
