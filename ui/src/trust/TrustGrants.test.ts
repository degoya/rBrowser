// A plugin's grants in detail (trust dialog, catalogue review): page scripts shown and
// highlighted like `evaluate` (security review RB-090-06, S2).
import { afterEach, describe, expect, it } from 'vitest';
import ui from '@nuxt/ui/vue-plugin';
import { mount, type VueWrapper } from '@vue/test-utils';
import { createShellI18n } from '../i18n';
import type { PluginGrantDetails } from '../ipc/protocol';
import TrustGrants from './TrustGrants.vue';

let current: VueWrapper | null = null;

function mountGrants(grants: PluginGrantDetails): VueWrapper {
  current = mount(TrustGrants, {
    attachTo: document.body,
    props: { grants },
    global: { plugins: [ui, createShellI18n()] },
  });
  return current;
}

const NONE: PluginGrantDetails = {
  evaluate: false,
  cdpDomains: [],
  projectGlobs: [],
  sidecarMethods: [],
  risky: [],
};

afterEach(() => {
  current?.unmount();
  current = null;
});

describe('the grants in detail', () => {
  it('shows page scripts highlighted, with their run_at and the reason', () => {
    const wrapper = mountGrants({
      ...NONE,
      pageScripts: ['document-idle', 'document-start'],
      risky: ['page-scripts'],
    });
    const scripts = wrapper.get('[data-testid="trust-grant-page-scripts"]');
    expect(scripts.attributes('data-risky')).toBe('true');
    expect(scripts.text()).toContain('document-idle, document-start');
    expect(scripts.find('[data-testid="trust-risky-note"]').exists()).toBe(true);
  });

  it('shows no page scripts line without them', () => {
    const wrapper = mountGrants(NONE);
    expect(wrapper.find('[data-testid="trust-grant-page-scripts"]').exists()).toBe(false);
  });
});
