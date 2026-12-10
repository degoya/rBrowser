// RB-110-21 criterion 8, RB-100-69: "Check connection" lists each script run once, newest
// first, and a run opens to its inner calls - tool, duration, OK or code, nothing else.

import ui from '@nuxt/ui/vue-plugin';
import { mount, type VueWrapper } from '@vue/test-utils';
import { afterEach, describe, expect, it } from 'vitest';
import { createShellI18n } from '../i18n';
import type { McpScriptRun } from '../ipc/protocol';
import { a11yFindings, NO_FINDINGS } from '../test/a11y';
import { settle } from '../test/fakeCore';
import type { McpSetupApi } from './api';
import McpConnect from './McpConnect.vue';
import ScriptRuns from './ScriptRuns.vue';

let current: VueWrapper | null = null;
afterEach(() => {
  current?.unmount();
  current = null;
  document.body.replaceChildren();
});

const RUNS: McpScriptRun[] = [
  {
    tool: 'script_overflow_check',
    agoSecs: 4,
    durationMs: 1250,
    outcome: 'ok',
    calls: [
      { tool: 'navigate', durationMs: 900, outcome: 'ok' },
      { tool: 'evaluate', durationMs: 3, outcome: 'evaluate.disabled' },
    ],
    more: 2,
  },
  { tool: 'script_run', agoSecs: 60, durationMs: 30000, outcome: 'script.timeout' },
];

function mountRuns(runs: McpScriptRun[]): VueWrapper {
  current = mount(ScriptRuns, { props: { runs }, attachTo: document.body, global: { plugins: [ui, createShellI18n()] } });
  return current;
}

describe('the script runs of the MCP check', () => {
  it('names each run once with its outcome, duration and call count', async () => {
    const wrapper = mountRuns(RUNS);
    await settle();
    const runs = wrapper.findAll('[data-testid="mcp-script-run"]');
    expect(runs.map((run) => run.attributes('data-tool'))).toEqual(['script_overflow_check', 'script_run']);
    expect(runs[0]?.text()).toContain('OK');
    expect(runs[0]?.text()).toContain('1250 ms');
    expect(runs[0]?.text()).toContain('4 inner calls');
    expect(runs[1]?.text()).toContain('Failed');
    expect(runs[1]?.get('[data-testid="mcp-script-run-code"]').text()).toBe('script.timeout');
    expect(wrapper.find('[data-testid="mcp-script-call"]').exists()).toBe(false);
  });

  it('opens a run to its inner calls, each with its tool, duration and OK or code', async () => {
    const wrapper = mountRuns(RUNS);
    await settle();
    await wrapper.findAll('button[aria-expanded]')[0]?.trigger('click');
    await settle();
    const calls = wrapper.findAll('[data-testid="mcp-script-call"]');
    expect(calls.map((call) => call.attributes('data-outcome'))).toEqual(['ok', 'evaluate.disabled']);
    expect(calls[0]?.text()).toContain('navigate');
    expect(calls[0]?.text()).toContain('900 ms');
    expect(calls[1]?.text()).toContain('evaluate.disabled');
    expect(wrapper.get('[data-testid="mcp-script-calls"]').text()).toContain('2 more calls');
  });

  it('passes axe-core with a run open', async () => {
    const wrapper = mountRuns(RUNS);
    await settle();
    await wrapper.findAll('button[aria-expanded]')[0]?.trigger('click');
    await settle();
    expect(await a11yFindings()).toEqual(NO_FINDINGS);
  });

  it('come with "Check connection" and only when there are any', async () => {
    let runs: McpScriptRun[] | undefined = RUNS;
    const api: McpSetupApi = {
      plan: () => Promise.reject(new Error('unused')),
      write: () => Promise.reject(new Error('unused')),
      check: () => Promise.resolve({ op: 'check', requestId: 1, enabled: true, running: true, port: 7420, lastCallSecs: 4, calls: 9, ...(runs ? { runs } : {}) }),
      enable: () => Promise.resolve(true),
      setClient: () => Promise.resolve(),
    };
    current = mount(McpConnect, {
      props: { api, plan: { client: 'claudeCode' }, project: false, user: false },
      attachTo: document.body,
      global: { plugins: [ui, createShellI18n()] },
    });
    expect(current.find('[data-testid="mcp-script-runs"]').exists()).toBe(false);
    await current.get('[data-testid="mcp-check"]').trigger('click');
    await settle();
    expect(current.findAll('[data-testid="mcp-script-run"]')).toHaveLength(2);
    runs = undefined;
    await current.get('[data-testid="mcp-check"]').trigger('click');
    await settle();
    expect(current.find('[data-testid="mcp-script-runs"]').exists()).toBe(false);
  });
});
