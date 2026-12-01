// The shell -> core half of the contract test's typed literals (`contract.test.ts`), in a file
// of its own so the test stays under the file-length limit.

import type { ShellToCore } from './protocol';
import { recordingShellMessages } from './contractRecordingMessages';
import { bugReportShellMessages } from './contractBugReportMessages';
import { mcpSetupShellMessages } from './contractMcpSetupMessages';
import { basicAuthShellMessages } from './contractBasicAuthMessages';
import { cefRuntimeShellMessages } from './contractCefRuntimeMessages';
import { sitemapStartShellMessages } from './contractSitemapStartMessages';
import { authPromptShellMessages } from './contractAuthPromptMessages';

export const shellToCore = [
  { type: 'getState' },
  { type: 'navigate', url: 'http://localhost:5173/' },
  { type: 'back' },
  { type: 'forward' },
  { type: 'reload', ignoreCache: false },
  { type: 'setSync', feature: 'all', enabled: false },
  { type: 'selectLayoutPreset', id: 'grid-main' },
  { type: 'selectEnvironment', id: 'staging' },
  { type: 'setActiveView', view: 2 },
  { type: 'setBreakpoint', view: 2, width: 500, height: 800, dpr: 2.5 },
  { type: 'runCommand', id: 'breakpoints.analyze', args: { all: true } },
  { type: 'toolbarRows', rows: 2 },
  { type: 'listCommands' },
  { type: 'openSettings', key: 'ui.theme' },
  { type: 'getSettings', includeSchema: true },
  { type: 'setSetting', key: 'sync.scroll', value: false, scope: 'local' },
  { type: 'trustDecision', promptId: 7, decision: 'restricted' },
  { type: 'getAbout' },
  {
    type: 'setBindings',
    id: 'sync.toggle',
    bindings: ['Ctrl+Shift+Space S T', 'Ctrl+Shift+F4'],
  },
  { type: 'resetBinding', id: 'sync.toggle' },
  { type: 'checkBinding', id: 'sync.toggle', binding: 'Ctrl+Shift+Space S T' },
  { type: 'exportBindings' },
  { type: 'importBindings', json: '{"version": 1, "bindings": {"sync.toggle": []}}' },
  { type: 'getEmulation', view: 2 },
  { type: 'getTrust' },
  { type: 'revokeTrust', root: 'C:/work/blog' },
  { type: 'pickPath', kind: 'file', titleKey: 'settings.key.engines.nodePath.label' },
  { type: 'revealDiagnostics' },
  { type: 'getSettingSources' },
  { type: 'getDevices' },
  { type: 'analyzeBreakpoints', urls: ['http://localhost:5173/shop'], mode: 'edges' },
  { type: 'applyBreakpoints', proposalId: 3, selected: ['md', 'w1440'], replace: false },
  { type: 'runChecks', target: 'all', plugins: ['seo'], url: 'http://localhost:5173/' },
  { type: 'highlightFinding', findingId: '9f2c4e1a', selector: 'img.hero', views: [1, 2] },
  { type: 'highlightVital', view: 1, metric: 'cls' },
  { type: 'dismissPalette' },
  { type: 'getFindings' },
  { type: 'listFlows' },
  { type: 'listProjectShortcuts' },
  {
    type: 'pluginPanel',
    request: { op: 'call', plugin: 'hello-panel', tool: 'greet', args: { name: 'rBrowser' } },
  },
  { type: 'getStatusMessages' },
  { type: 'reportStatus', level: 'warning', messageKey: 'shell.error.request_failed', args: { code: '404' } },
  { type: 'dismissHistory' },
  { type: 'getPortal' },
  { type: 'extensionDecision', promptId: 9, accepted: true },
  { type: 'listWebStoreExtensions' },
  { type: 'canvasDrag', view: 3, dx: -12, dy: 40, phase: 'move' },
  { type: 'canvasPan', dx: 5, dy: 0, phase: 'end' },
  { type: 'canvasStep', view: 1, dx: 0, dy: -1 },
  { type: 'canvasSizePick', view: 1 },
  { type: 'canvasEnginePick', view: 1 },
  { type: 'canvasPiece', view: 1, piece: 'engineStatus' },
  { type: 'canvasMenu', view: 1, x: 120, y: 14 },
  { type: 'addViewMenu', x: 96, y: 40 },
  { type: 'canvasZoom', x: 320, y: 200, delta: -100, phase: 'move' },
  { type: 'canvasPainted', seq: 7 },
  { type: 'getChecksProgress' },
  { type: 'canvasZoomMenu', x: 432, y: 2 },
  { type: 'getTextScale' },
  { type: 'getVideos' },
  { type: 'deleteVideo', recording: '2026-11-16_14-03-07', file: 'mobile.mp4' },
  { type: 'revealVideo', recording: '2026-11-16_14-03-07' },
  { type: 'convertVideo', recording: '2026-11-16_14-03-07', file: 'mobile.mp4', to: 'webm' },
  {
    type: 'nativeMenu',
    menu: 'theme',
    anchor: { x: 600, y: 6, width: 32, height: 32 },
    rows: [
      { kind: 'heading', label: 'Docs' },
      { kind: 'item', id: 'system', label: 'System (Windows: light)', checked: false },
      { kind: 'separator' },
      { kind: 'item', id: 'add', label: 'Bookmark this page', disabled: true },
      {
        kind: 'submenu',
        label: 'Layout',
        rows: [{ kind: 'item', id: 'grid', label: 'Grid', checked: true, radio: true, accel: 'Ctrl+Shift+Space L G' }],
      },
    ],
  },
  ...recordingShellMessages,
  { type: 'activityBar', place: 'top' },
  { type: 'collapseActivity', activity: 'video', collapsed: true },
  { type: 'getSitemapGallery', runId: '2026-11-11_10-00-00' }, // RB-090-86
  // RB-091-05.
  {
    type: 'setup',
    request: { op: 'preview', requestId: 7, root: 'C:/work/shop', url: 'http://localhost:5173', template: 'devices', devices: ['iphone-15'] },
  },
  ...bugReportShellMessages, // RB-093-04
  ...mcpSetupShellMessages, // RB-091-09
  ...basicAuthShellMessages, // RB-094-29
  ...sitemapStartShellMessages, // RB-099-09
  ...authPromptShellMessages, // RB-099-04
  ...cefRuntimeShellMessages, // RB-100-11
] satisfies ShellToCore[];
