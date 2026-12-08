// Test helpers of the setup wizard's tests: sample plugins as RB-091-04's `available` answers
// them, and a core that answers requests and pushes events.

import { IpcClient } from '../ipc/client';
import type { CoreToShell, McpClientPlan, McpSetupAnswer, ShellToCore } from '../ipc/protocol';
import type { Transport } from '../ipc/transport';
import type { AvailablePlugin } from './plugins';

export const SAMPLE_PLUGINS: AvailablePlugin[] = [
  {
    id: 'seo',
    name: 'SEO',
    description: 'Titles, meta tags and headings of every page.',
    category: 'checks',
    sizeBytes: 1_500_000,
    recommended: true,
    origin: 'bundle',
    grants: ['views', 'http'],
    installed: false,
    version: '0.9.0',
  },
  {
    id: 'axe',
    name: 'Accessibility',
    description: 'axe-core rules for accessibility.',
    category: 'checks',
    sizeBytes: 2_000_000,
    recommended: true,
    origin: 'repository',
    grants: ['views'],
    installed: false,
    version: '0.9.0',
  },
  {
    id: 'vue-devtools',
    name: 'Vue DevTools',
    description: 'The Vue panel.',
    category: 'devtools',
    sizeBytes: 3_000_000,
    recommended: false,
    origin: 'bundle',
    grants: ['cdp'],
    installed: false,
    version: '0.9.0',
  },
  {
    id: 'video',
    name: 'Video',
    description: 'Records the views.',
    category: 'capture',
    sizeBytes: 500_000,
    recommended: true,
    origin: 'bundle',
    grants: ['out-write'],
    installed: true,
    version: '0.9.0',
  },
];

type Answer = CoreToShell | ((message: ShellToCore) => CoreToShell | Promise<CoreToShell>);

/** A core that records requests; `answer` answers each one (`ack` when it gives nothing), and
 * `emit` pushes an event. */
export function fakeCore(answer: (message: ShellToCore) => Answer | undefined = () => undefined) {
  const listeners = new Set<(message: CoreToShell) => void>();
  const sent: ShellToCore[] = [];
  const transport: Transport = {
    async send(message) {
      sent.push(message);
      const reply = answer(message);
      if (reply === undefined) return { type: 'ack' };
      return typeof reply === 'function' ? reply(message) : reply;
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
  const emit = (message: CoreToShell): void => listeners.forEach((listener) => listener(message));
  return { client: new IpcClient(transport), sent, emit };
}

/** The MCP setup's plan: Claude Code with the project file when there is a project. */
function mcpPlan(requestId: number, root: string | undefined): McpSetupAnswer {
  const claudeCode: McpClientPlan =
    root === undefined
      ? { client: 'claudeCode', projectReason: 'mcp.setup.reason.no_project' }
      : { client: 'claudeCode', project: { path: '.mcp.json', status: 'create', entry: '{}', kept: 0 } };
  return { op: 'plan', requestId, enabled: false, ...(root === undefined ? {} : { root }), clients: [claudeCode] };
}

/** The core of a wizard run: setup info, the MCP plan and write, the plugins, no devices; `root`
 * is the project the wizard set up (RB-091-09's project way). */
export function wizardCore(enabled = true, choicePending = true, root?: string) {
  const fake = fakeCore((message: ShellToCore) => {
    if (message.type === 'setup' && message.request.op === 'info') {
      return { type: 'setup', answer: { op: 'info', enabled, ...(root === undefined ? {} : { project: { root, hasConfig: true } }) } };
    }
    if (message.type === 'setup' && message.request.op === 'basics' && root !== undefined) {
      const requestId = message.request.requestId;
      setTimeout(() => fake.emit({ type: 'setup', answer: { op: 'applied', requestId, root } }), 0);
      return { type: 'ack' };
    }
    if (message.type === 'mcpSetup') {
      const request = message.request;
      const answer: McpSetupAnswer =
        request.op === 'write'
          ? { op: 'written', requestId: request.requestId, files: [{ path: '.mcp.json', status: 'create' }] }
          : mcpPlan(request.requestId, request.op === 'plan' ? request.root : undefined);
      setTimeout(() => fake.emit({ type: 'mcpSetup', answer }), 0);
      return { type: 'ack' };
    }
    if (message.type === 'pluginPanel' && (message.request as { op: string }).op === 'installChosen') {
      const ids = (message.request as unknown as { ids: string[] }).ids;
      const results = ids.map((id) => ({ id, ok: true, origin: 'bundle' }));
      return { type: 'pluginPanel', message: { value: { results, restart: false } } };
    }
    if (message.type === 'pluginPanel') {
      // A fresh install's pending choice: nothing optional is installed yet.
      const plugins = choicePending ? SAMPLE_PLUGINS.map((plugin) => ({ ...plugin, installed: false })) : SAMPLE_PLUGINS;
      return { type: 'pluginPanel', message: { value: { offline: false, choicePending, plugins } } };
    }
    if (message.type === 'getDevices') {
      return { type: 'devices', items: [] };
    }
    return undefined;
  });
  return fake;
}
