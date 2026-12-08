// RB-090-08, WCAG 1.4.1: the environment and the desync state are never told by colour alone.
// The environment's frame colour has its swatch, but the environment is named in words - the
// pulldown's value, and its accessible name also when a narrow window shrinks it to its icon;
// views out of sync are a button with their count in words, and an activity with its name.
import { afterEach, describe, expect, it } from 'vitest';
import type { VueWrapper } from '@vue/test-utils';
import ActivityBar from '../activity/ActivityBar.vue';
import { sampleState } from '../ipc/mockState';
import { mountWithShell, settle } from '../test/mountShell';
import DesyncIndicator from '../toolbar/DesyncIndicator.vue';
import EnvSwitch from '../toolbar/EnvSwitch.vue';

let current: VueWrapper | null = null;
afterEach(() => {
  current?.unmount();
  current = null;
});

/** The mock's state in the environment `staging`, framed amber. */
function staging() {
  const state = sampleState();
  state.environment = 'staging';
  return state;
}

/** The mock's state with views 1 and 3 out of sync. */
function desynced() {
  const state = sampleState();
  state.sync = { ...state.sync, desynced: [1, 3].map((view) => ({ view, reason: 'notFound' as const, event: 'click' })) };
  return state;
}

describe('without colour', () => {
  it('names the environment in words beside its colour', async () => {
    const { wrapper } = await mountWithShell(EnvSwitch, { mock: { state: staging() } });
    current = wrapper;
    await settle();
    const swatch = wrapper.get('[data-testid="environment-color"]');
    expect(swatch.attributes('style')).toContain('background-color');
    expect(swatch.attributes('role')).toBe('img');
    expect(swatch.attributes('aria-label')).toBe('Environment colour #f59e0b');
    const button = wrapper.get('button');
    expect(button.text()).toContain('staging');
    // The accessible name keeps the environment when the window shrinks the button to its icon.
    expect(button.attributes('aria-label')).toContain('staging');
  });

  it('says views out of sync in words, with their count', async () => {
    const { wrapper } = await mountWithShell(DesyncIndicator, { mock: { state: desynced() } });
    current = wrapper;
    await settle();
    const button = wrapper.get('[data-testid="desync-indicator"]');
    expect(button.text()).toBe('Desynced (2)');
    expect(button.attributes('title')).toContain('Mobile, Desktop');
  });

  it('names the desync activity in the activity bar in words', async () => {
    const { wrapper } = await mountWithShell(ActivityBar, { mock: { state: desynced() } });
    current = wrapper;
    await settle();
    expect(wrapper.text()).toContain('2 views out of sync: Mobile, Desktop');
  });
});
