// Every core -> shell message once, typed against `protocol.ts` - the core half of the IPC
// contract fixtures that `contract.test.ts` holds to `contract-fixtures.json`.

import { videoMessages } from './contractVideoMessages';
import { galleryCoreMessages } from './contractGalleryMessages';
import { bugReportCoreMessages } from './contractBugReportMessages';
import { mcpSetupCoreMessages } from './contractMcpSetupMessages';
import { basicAuthCoreMessages } from './contractBasicAuthMessages';
import { cefRuntimeCoreMessages } from './contractCefRuntimeMessages';
import { sitemapStartCoreMessages } from './contractSitemapStartMessages';
import { authPromptCoreMessages } from './contractAuthPromptMessages';
import { recordingCoreMessages } from './contractRecordingMessages';
import type { CoreToShell } from './protocol';

export const coreToShell = [
  { type: 'ack' },
  {
    type: 'state',
    project: { name: 'shop', root: 'C:/work/shop', trusted: true },
    views: [
      {
        id: 1,
        label: 'Mobile',
        breakpoint: 'mobile',
        cellBreakpoint: 'mobile',
        engine: 'chromium',
        width: 393,
        height: 852,
        dpr: 2.75,
        scale: 0.5,
        url: 'http://localhost:5173/',
        title: 'Shop',
        loading: false,
        session: 'default',
        cell: {
          breakpoint: 'mobile',
          col: 0,
          row: 0,
          colSpan: 1,
          rowSpan: 1,
          zoom: 'fit',
          rect: { x: 8, y: 72, width: 300, height: 650 },
          label: { x: 8, y: 52, width: 300, height: 20 },
        },
      },
    ],
    activeView: 1,
    url: 'http://localhost:5173/',
    environment: 'local',
    environments: [{ id: 'local', url: 'http://localhost:5173/', color: '#14b8a6' }],
    layout: { preset: 'grid-main', presets: ['grid-main', 'focus'], mode: 'grid', focus: null },
    sync: {
      enabled: true,
      features: {
        navigation: true,
        scroll: true,
        click: true,
        input: true,
        keyboard: true,
        hover: true,
        leaderOnlySubmit: true,
        leaderPerSession: true,
        activateOnFocus: true,
        hoverThrottleMs: 100,
        desyncTimeoutMs: 750,
        contextMenu: false,
        forms: true,
        focus: false,
        navigationSettleMs: 1000,
        navigationIncludeHash: false,
        detectBrowsersync: true,
        scrollMode: 'anchor',
        scrollDebounceMs: 150,
      },
      excluded: [2],
      desynced: [{ view: 3, reason: 'notFound', selector: 'nav > a', event: 'click' }],
      navigationDecoupled: [3],
      browsersync: 'http://localhost:3000',
    },
    breakpoints: [{ id: 'mobile', label: 'Mobile', width: 393, height: 852 }],
    sessions: [{ id: 'default' }, { id: 'admin', color: '#e5484d' }],
    detected: [{ width: 768, kind: 'min', label: 'md', count: 12, heuristic: false }],
    devtools: { view: 1, mode: 'docked-bottom' },
    recorder: { phase: 'recording', name: 'login', steps: 3 },
    video: { views: [1, 2], startedAtMs: 1763380800000, maxDurationSec: 600, pausedAtMs: 1763380830000, pausedMs: 5000 },
    activityBar: { place: 'top', collapsed: ['video', 'desync'], recorded: 'login' },
    timeControl: {
      clock: { start: '2026-12-24T10:00:00', local: true, speed: 1.5 },
      animations: [{ view: 2, rate: 0.25 }],
    },
    pluginProgress: [
      { plugin: 'width-sweep', name: 'Width sweep', done: 12, total: 160, cancel: 'plugin.width_sweep.cancel' },
      { plugin: 'seo', name: 'SEO', done: 0, total: 0 },
    ],
    forcedStates: [{ view: 1, states: ['hover', 'focus-within'] }],
    bookmarks: [
      {
        id: 'checkout',
        label: 'Checkout',
        group: 'Shop',
        url: 'http://localhost:5173/checkout',
        shortcut: 'Alt+F7',
        path: '/checkout',
      },
      { id: 'docs', label: 'Docs' },
    ],
    metrics: [
      {
        view: 1,
        vitals: [
          { metric: 'lcp', value: 1840.5, rating: 'good', highlight: true },
          { metric: 'inp', unavailable: 'pending' },
        ],
        resources: { cpuPercent: 12.5, memoryMb: 48.5, ramWarn: true },
        throttle: { state: 'cpuLimited', fps: 30 },
      },
    ],
    frameworks: [
      { view: 1, vue: { version: '3.5.22', hook: true, devtools: true } },
      { view: 2, react: { hook: false, devtools: false } },
    ],
  },
  { type: 'settings', values: [{ key: 'ui.theme', value: 'dark', origin: 'user' }] },
  { type: 'metrics', metrics: [{ view: 1, soft: true }] },
  { type: 'pluginProgress', progress: [{ plugin: 'seo', name: 'SEO', done: 1, total: 4, cancel: 'plugin.seo.cancel' }] },
  {
    type: 'commands',
    leader: 'Ctrl+Shift+Space',
    commands: [
      {
        id: 'sync.toggle',
        titleKey: 'commands.sync.toggle',
        group: 'sync',
        bindings: ['Ctrl+Shift+Space S S'],
        defaultBindings: ['Ctrl+Shift+Space S S'],
        changed: false,
        mcp: { covered: 'sync_set' },
      },
    ],
    texts: { 'plugin.overlays.commands.content_chaos': 'Toggle content chaos' },
  },
  {
    type: 'notification',
    level: 'warning',
    messageKey: 'config.warning.local_only_ignored',
    args: { key: 'network.proxy' },
    settingsKey: 'network.proxy',
  },
  {
    type: 'trustPrompt',
    promptId: 7,
    projectRoot: 'C:/work/shop',
    blocked: [{ kind: 'headers', path: '/emulation/headers' }],
  },
  {
    type: 'about',
    version: '0.1.0',
    commit: 'f98c7fa',
    cef: '156.4.0',
    chromium: '156.0.0.0',
    built: '2026-11-10T12:00:00Z',
    platform: 'windows x86_64',
    apis: { configSchema: '1', plugin: 'rbrowser:plugin@0.1.0' },
    dirs: { logs: 'C:/Users/a/AppData/Local/rBrowser/logs' },
    updates: 'onStart',
  },
  { type: 'uiCommand', id: 'view.focus_address_bar' },
  { type: 'canvasLive', board: { spacePan: true, wheelZoom: true, items: [{ view: 2, label: { x: 0, y: 0, width: 200, height: 20 }, rect: { x: 0, y: 20, width: 200, height: 400 }, visible: true, text: 'Tablet', pageZoom: 110, engineStatus: { text: 'Firefox \u00b7 window closed', tooltip: 'The Firefox window was closed.' } }], camera: { x: 0, y: 0, zoomPermille: 500 }, levelPermille: 250 }, seq: 7 },
  {
    type: 'whichKey',
    typed: 'Ctrl+Shift+Space S',
    entries: [
      { kind: 'command', key: 'S', id: 'sync.toggle', titleKey: 'commands.sync.toggle' },
    ],
  },
  { type: 'whichKeyHide' },
  {
    type: 'bindingCheck',
    ok: false,
    reasonKey: 'shortcuts.rejected.conflict',
    conflict: 'reload.all',
  },
  { type: 'bindingsExport', json: '{\n  "version": 1,\n  "bindings": {}\n}' },
  {
    type: 'emulation',
    view: 2,
    emulation: {
      width: 393,
      height: 852,
      dpr: 2.75,
      mobile: true,
      touch: true,
      locale: 'de-DE',
      colorScheme: 'dark',
      media: { forcedColors: 'active' },
      network: { offline: false, latencyMs: 400, downloadKbps: 400, uploadKbps: 400 },
      headers: { 'X-Debug': '1' },
    },
  },
  {
    type: 'trust',
    current: {
      projectRoot: 'C:/work/shop',
      trusted: false,
      blocked: [
        { kind: 'apiRequests', path: '.rbrowser/api/users' },
        { kind: 'hostGrants', path: '.rbrowser/config.local.json#/api-client/allowedHosts' },
        { kind: 'assetOrigins', path: '/environments/0/assetOrigins' },
        { kind: 'hostResolverRules', path: '/network/hostResolverRules' },
        { kind: 'plugins', path: '.rbrowser/plugins/audit.rbplugin' },
      ],
      pluginCapabilities: { '.rbrowser/plugins/audit.rbplugin': ['evaluate', 'cdp', 'http'] },
      pluginGrants: {
        '.rbrowser/plugins/audit.rbplugin': {
          evaluate: true,
          cdpDomains: ['CSS', 'Network'],
          projectGlobs: [],
          sidecarMethods: [],
          httpRatePerSecond: 4,
          pageScripts: ['document-idle'],
          risky: ['evaluate', 'cdp:Network'],
        },
      },
    },
    projects: [{ root: 'C:/work/blog', decidedAt: '2026-11-10T12:00:00Z' }],
  },
  { type: 'pickedPath', path: 'C:/Program Files/nodejs/node.exe' },
  { type: 'diagnosticsSaved', path: 'C:/Users/me/Desktop/rbrowser-diagnostics-20261114-120000.zip', failed: false },
  {
    type: 'settingSources',
    sources: {
      plugins: { options: [{ value: 'seo', label: 'SEO' }] },
      'check-rules': { options: [], open: true, loading: true },
    },
  },
  { type: 'settingSourcesChanged' },
  {
    type: 'devices',
    items: [
      {
        id: 'pixel-8',
        kind: 'mobile',
        viewport: { width: 412, height: 915 },
        dpr: 2.625,
        touch: true,
        orientation: 'portrait',
      },
    ],
  },
  {
    type: 'breakpointProposal',
    proposalId: 3,
    existing: true,
    detected: [
      { width: 768, kind: 'min', label: 'md', count: 12, source: 'tailwind.config.js: md', heuristic: false },
    ],
    sources: [{ url: 'http://localhost:5173/app.css', count: 31 }],
    breakpoints: [{ id: 'md', label: 'md', width: 768, height: 1024, isNew: true }],
    hints: [
      {
        path: 'tailwind.config.js',
        key: 'plugin.breakpoint-analyzer.hints.dynamic',
        params: { name: 'lg', path: 'tailwind.config.js' },
      },
    ],
  },
  { type: 'settingsChanged', keys: ['ui.theme'], values: [{ key: 'ui.theme', value: 'dark', origin: 'user' }] },
  {
    type: 'settingRejected',
    key: 'breakpoints',
    issues: [{ path: '/1/width', messageKey: 'config.error.invalid_value' }],
  },
  {
    type: 'findings',
    run: {
      version: 1,
      runId: 'run-0001731254400000',
      startedAt: 1731254400,
      target: 'all',
      plugins: ['seo'],
      views: [{ id: 1, breakpoint: 'mobile' }],
      findings: [
        {
          id: '9f2c4e1a',
          ruleId: 'seo.images',
          plugins: ['seo'],
          severity: 'warning',
          message: { key: 'plugin.seo.findings.alt', params: { count: '2' } },
          views: [1],
          breakpoints: ['mobile'],
          element: { selector: 'img.hero' },
        },
      ],
      summary: { total: 1, error: 0, warning: 1, info: 0, byPlugin: { seo: 1 } },
    },
    messages: { 'plugin.seo.findings.alt': '{count} images without alt text' },
    projectOff: {
      rules: ['seo.title'],
      ignore: [{ rule: 'a11y.*', url: 'http://localhost:5173/legacy/*' }],
    },
  },
  { type: 'flows', items: [{ name: 'login', description: 'Log in as the test user' }, { name: 'cart' }] },
  {
    type: 'projectShortcuts',
    items: [
      { breakpoint: 'mobile', binding: 'Ctrl+Shift+F9' },
      { breakpoint: 'tablet', binding: 'Alt+M', reasonKey: 'shortcuts.reserved.accesskey' },
      { breakpoint: 'wide', binding: 'Ctrl+Shift+F9', reasonKey: 'shortcuts.rejected.conflict', other: 'mobile' },
    ],
  },
  {
    type: 'pluginPanel',
    message: { event: { plugin: 'hello-panel', view: 2, message: { text: 'hi' } } },
  },
  {
    type: 'statusMessage',
    id: 3,
    at: 1762946400000,
    level: 'success',
    messageKey: 'diagnostics.created',
    args: { path: 'C:/logs/rbrowser-diagnostics.zip' },
    copy: { labelKey: 'report.action.copy_markdown', report: '2026-11-20_14-03-07' }, // RB-093-04
  },
  {
    type: 'statusMessages',
    items: [
      { id: 1, at: 1762946400000, level: 'error', messageKey: 'cdp.notice.off', settingsKey: 'cdp.enabled' },
      {
        id: 2,
        at: 1762946400000,
        level: 'warning',
        messageKey: 'portal.offer.unmapped',
        args: { environment: 'local', origin: 'http://localhost:5173' },
        settingsKey: 'environments',
        action: {
          command: 'portal.add_asset_origin',
          labelKey: 'portal.offer.add',
          labelArgs: { origin: 'http://localhost:5173' },
          args: { environment: 'local', origin: 'http://localhost:5173' },
        },
      },
    ],
  },
  {
    type: 'portal',
    enabled: true,
    running: true,
    address: 'http://192.168.1.20:4000',
    devices: [
      {
        id: 1,
        name: 'Mozilla/5.0 (iPhone)',
        ip: '192.168.1.31',
        pairedAtMs: 1762950000000,
        lastSeenMs: 1762950060000,
        contacted: true,
        connected: true,
        replayed: 12,
        failed: 1,
        skipped: 3,
      },
    ],
    pairing: {
      url: 'http://192.168.1.20:4000/__rbrowser/pair?t=00112233445566778899aabbccddeeff',
      size: 2,
      rows: ['10', '01'],
      expiresAtMs: 1762950300000,
    },
  },
  { type: 'portalChanged' },
  {
    type: 'extensionPrompt',
    promptId: 9,
    kind: 'update',
    id: 'nhdogjmejiglipccpnnnanhbledajbpd',
    name: 'Vue.js devtools',
    version: '7.6.4',
    currentVersion: '7.6.0',
  },
  {
    type: 'webStoreExtensions',
    items: [{ id: 'nhdogjmejiglipccpnnnanhbledajbpd', name: 'Vue.js devtools', version: '7.6.4', loaded: true }],
  },
  {
    type: 'checksProgress',
    runId: 'run-0000000000001',
    elapsedMs: 1500,
    estimateMs: 12000,
    jobs: [
      { plugin: 'seo', view: 1, breakpoint: 'mobile', state: 'done', findings: 3, elapsedMs: 900 },
      {
        plugin: 'a11y-axe',
        view: 1,
        breakpoint: 'mobile',
        state: 'failed',
        reason: 'plugins.error.timed_out',
        elapsedMs: 30000,
      },
      { plugin: 'lighthouse', state: 'skipped', reason: 'checks.skip.cancelled' },
    ],
    finished: true,
    cancelled: true,
  },
  { type: 'textScale', percent: 150 },
  ...videoMessages,
  { type: 'nativeMenuClosed', menu: 'theme', item: 'dark' },
  ...recordingCoreMessages,
  ...galleryCoreMessages, // RB-090-86
  // RB-091-05.
  {
    type: 'setup',
    answer: {
      op: 'proposal',
      requestId: 7,
      proposalId: 3,
      root: 'C:/work/shop',
      config: { version: 1, breakpoints: [{ id: 'iphone-15', label: 'iPhone 15', device: 'iphone-15' }] },
      source: 'devices',
    },
  },
  ...bugReportCoreMessages, // RB-093-04
  ...mcpSetupCoreMessages, // RB-091-09
  ...basicAuthCoreMessages, // RB-094-29
  ...sitemapStartCoreMessages, // RB-099-09
  ...authPromptCoreMessages, // RB-099-04
  ...cefRuntimeCoreMessages, // RB-100-11
] satisfies CoreToShell[];
