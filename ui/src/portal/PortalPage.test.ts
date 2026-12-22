import ui from '@nuxt/ui/vue-plugin';
import { mount } from '@vue/test-utils';
import { afterEach, describe, expect, it } from 'vitest';
import { createShellI18n } from '../i18n';
import { IpcClient } from '../ipc/client';
import type { CoreToShell, PortalState, ShellToCore } from '../ipc/protocol';
import { IpcErrorCode } from '../ipc/protocol';
import { IpcError, type Transport } from '../ipc/transport';
import { settle } from '../settings/test/mountPage';
import PortalPage from './PortalPage.vue';

const RUNNING: PortalState = {
  enabled: true,
  running: true,
  address: 'http://192.168.1.20:4000',
  devices: [
    {
      id: 7,
      name: 'iPhone',
      ip: '192.168.1.31',
      pairedAtMs: 0,
      lastSeenMs: 0,
      contacted: true,
      connected: true,
      replayed: 1,
      failed: 0,
      skipped: 2,
    },
  ],
  pairing: {
    url: 'http://192.168.1.20:4000/__rbrowser/pair?t=00',
    size: 2,
    rows: ['10', '01'],
    expiresAtMs: Date.now() + 300_000,
  },
};

/** `refuse`: throws for a message the core refuses. */
function fakeCore(state: () => PortalState, refuse: (message: ShellToCore) => void = () => undefined) {
  const sent: ShellToCore[] = [];
  const listeners: Array<(message: CoreToShell) => void> = [];
  const transport: Transport = {
    send: async (message) => {
      sent.push(message);
      refuse(message);
      return message.type === 'getPortal' ? { type: 'portal', ...state() } : { type: 'ack' };
    },
    subscribe: (listener) => {
      listeners.push(listener);
      return () => undefined;
    },
  };
  return {
    client: new IpcClient(transport),
    sent,
    emit: (message: CoreToShell) => listeners.forEach((listener) => listener(message)),
  };
}

async function mountPortal(state: () => PortalState, refuse?: (message: ShellToCore) => void) {
  const core = fakeCore(state, refuse);
  const wrapper = mount(PortalPage, {
    props: { client: core.client },
    attachTo: document.body,
    global: { plugins: [ui, createShellI18n()] },
  });
  await settle();
  return { wrapper, core };
}

afterEach(() => {
  document.body.replaceChildren();
});

describe('the Portal panel', () => {
  it('says the portal is off while portal.enabled is off', async () => {
    const { wrapper } = await mountPortal(() => ({ enabled: false, running: false, devices: [] }));
    expect(wrapper.find('[data-testid="portal-disabled"]').exists()).toBe(true);
    expect(wrapper.find('[data-testid="portal-toggle"]').exists()).toBe(false);
  });

  // RB-094-21: the off hint names Settings > Security & Privacy > Portal and pairing - it opens there.
  it('opens Settings at portal.enabled from the off hint', async () => {
    const { wrapper, core } = await mountPortal(() => ({ enabled: false, running: false, devices: [] }));
    await wrapper.get('[data-testid="setting-link-portal.enabled"]').trigger('click');
    await settle();
    expect(core.sent).toContainEqual({ type: 'openSettings', key: 'portal.enabled' });
  });

  it('draws the QR code from its modules and lists the devices', async () => {
    const { wrapper } = await mountPortal(() => RUNNING);
    const path = wrapper.find('[data-testid="portal-qr"] path');
    expect(path.attributes('d')).toBe('M0 0h1v1h-1zM1 1h1v1h-1z');
    expect(wrapper.find('[data-testid="portal-qr"]').html()).not.toContain('pair?t=');
    // RB-080-88: a Nuxt UI `UTable`; the device's row holds its address.
    expect(wrapper.get('[data-testid="portal-devices"] thead').text()).toContain('Disconnect');
    expect(wrapper.get('[data-testid="portal-device-7"]').element.closest('tr')?.textContent).toContain('192.168.1.31');
  });

  it('names a device that never came back with its cookie as pairing not completed', async () => {
    const device = { ...RUNNING.devices[0]!, id: 8, contacted: false, connected: false };
    const { wrapper } = await mountPortal(() => ({ ...RUNNING, devices: [device] }));
    expect(wrapper.find('[data-testid="portal-device-8"]').text()).toContain('pairing not completed');
  });

  it('disconnects a device and asks again', async () => {
    const { wrapper, core } = await mountPortal(() => RUNNING);
    await wrapper.find('[data-testid="portal-disconnect-7"]').trigger('click');
    await settle();
    expect(core.sent).toContainEqual({
      type: 'runCommand',
      id: 'portal.disconnect',
      args: { device: 7 },
    });
    expect(core.sent.filter((message) => message.type === 'getPortal').length).toBeGreaterThan(1);
  });

  // RB-100-74: the read after an action took the action's reason away.
  it('keeps the reason of a refused action until the next action', async () => {
    let refused = true;
    const { wrapper, core } = await mountPortal(
      () => RUNNING,
      (message) => {
        if (refused && message.type === 'runCommand') throw new IpcError(IpcErrorCode.Internal, 'port taken');
      },
    );
    await wrapper.get('[data-testid="portal-toggle"]').trigger('click');
    await settle();
    expect(wrapper.get('[role="alert"]').text()).toContain('port taken');
    core.emit({ type: 'portalChanged' });
    await settle();
    expect(wrapper.get('[role="alert"]').text()).toContain('port taken');
    refused = false;
    await wrapper.get('[data-testid="portal-toggle"]').trigger('click');
    await settle();
    expect(wrapper.find('[role="alert"]').exists()).toBe(false);
  });

  it('takes the reason of a failed read away with the next read that works', async () => {
    let broken = true;
    const { wrapper, core } = await mountPortal(
      () => RUNNING,
      (message) => {
        if (broken && message.type === 'getPortal') throw new IpcError(IpcErrorCode.Internal, 'no answer');
      },
    );
    expect(wrapper.get('[role="alert"]').text()).toContain('no answer');
    broken = false;
    core.emit({ type: 'portalChanged' });
    await settle();
    expect(wrapper.find('[role="alert"]').exists()).toBe(false);
  });

  it('asks again on portalChanged and hides a spent code', async () => {
    let state: PortalState = RUNNING;
    const { wrapper, core } = await mountPortal(() => state);
    state = { ...RUNNING, pairing: undefined };
    core.emit({ type: 'portalChanged' });
    await settle();
    expect(wrapper.find('[data-testid="portal-qr"]').exists()).toBe(false);
    expect(wrapper.find('[data-testid="portal-no-code"]').exists()).toBe(true);
  });

  it('shows the presentation over the internet beside a portal that is off (RB-096-05)', async () => {
    const { wrapper, core } = await mountPortal(() => ({
      enabled: false,
      running: false,
      devices: [],
      presentation: { enabled: true, consented: true, phase: 'off', viewers: 0, maxViewers: 3 },
    }));
    expect(wrapper.find('[data-testid="portal-disabled"]').exists()).toBe(true);
    await wrapper.get('[data-testid="presentation-start"]').trigger('click');
    await settle();
    expect(core.sent).toContainEqual({ type: 'runCommand', id: 'portal.present.start', args: {} });
  });

  it('stops a running portal', async () => {
    const { wrapper, core } = await mountPortal(() => RUNNING);
    await wrapper.find('[data-testid="portal-toggle"]').trigger('click');
    await settle();
    expect(core.sent).toContainEqual({
      type: 'runCommand',
      id: 'portal.toggle',
      args: { enabled: false },
    });
  });
});
