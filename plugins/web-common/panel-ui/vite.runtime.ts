// The shared panel runtime (RB-100-47, docs/adr/0004-shared-panel-runtime.md). The app serves Vue,
// the Nuxt UI components the first-party panels use, panel-ui and their compiled styles once, at
// `rbrowser://plugin/_runtime/<ABI>/` (`crates/rbrowser/src/plugins/panels.rs`); a first-party
// panel built with `runtime: true` takes them from there instead of bundling its own copy.
//
// - `runtime/modules.json` is the runtime's contract: the modules it provides, by key (the path
//   below `node_modules/`, or `rbrowser-panel-ui/<path>` for panel-ui's own). A panel build names
//   a module outside the list an error; with `RB_PANEL_RUNTIME_COLLECT=<file>` it appends every
//   key it takes there instead (`npm run build:runtime`, scripts/build-runtime.mjs).
// - The runtime is a classic script (the frame is sandboxed, no `type="module"`): it runs the
//   prelude, then sets `globalThis.__rbPanelRuntime = { abi, m }`, `m` each module's namespace by
//   its identifier ([`ident`]). A panel's IIFE takes its imports from there; its first statement
//   throws, before any panel code runs, when the runtime is missing, of another ABI or lacks one
//   of the panel's modules.
// - The runtime's styles are panel-ui's with the classes of every first-party panel (it scans
//   their sources); a panel's own `panel.css` keeps only what the runtime's lacks - its own rules.
// - `RUNTIME_ABI` goes up when a module leaves the list or a package in it changes its major
//   version: the app serves only its own ABI.

import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import type { Plugin } from 'vite';

const HERE = dirname(fileURLToPath(import.meta.url));

/** The runtime's ABI: the folder of its URL and `__rbPanelRuntime.abi`. */
export const RUNTIME_ABI = 1;
/** The global the runtime sets. */
export const RUNTIME_GLOBAL = '__rbPanelRuntime';
/** Where a panel's document finds the runtime (root-relative: `rbrowser://plugin/_runtime/1/`). */
export const RUNTIME_URL = `/_runtime/${RUNTIME_ABI}/`;
/** The runtime's folder: `modules.json`, `entry.ts`, `runtime.css` and the built `dist/`. */
export const RUNTIME_DIR = join(HERE, 'runtime');
/** The built runtime's files. */
export const RUNTIME_FILES = { js: 'panel-runtime.js', css: 'panel-runtime.css' };

const PANEL_UI = 'rbrowser-panel-ui/';
const NODE_MODULES = '/node_modules/';

/** The runtime key of the resolved module `id`, or undefined when the panel bundles it: a module
 * below `node_modules/`, or one of panel-ui's sources (not a test). */
export function runtimeKey(id: string): string | undefined {
  const path = (id.split('?')[0] ?? '').split(sep).join('/');
  if (path.startsWith('\0') || path.startsWith('virtual:')) return undefined;
  const at = path.lastIndexOf(NODE_MODULES);
  if (at >= 0) {
    return path.slice(at + NODE_MODULES.length);
  }
  const own = `${HERE.split(sep).join('/')}/src/`;
  if (path.startsWith(own) && !/\.test\.ts$/.test(path)) return `${PANEL_UI}src/${path.slice(own.length)}`;
  return undefined;
}

/** The file a runtime key names. */
export function keyPath(key: string): string {
  if (key.startsWith(PANEL_UI)) return join(HERE, key.slice(PANEL_UI.length));
  return join(HERE, '..', '..', 'node_modules', key);
}

/** The JavaScript identifier of `key`: every character but a letter or a digit as `$` and its two
 * hex digits, so the identifier gives the key back ([`unident`]). */
export function ident(key: string): string {
  return key.replace(/[^A-Za-z0-9]/g, (c) => `$${c.charCodeAt(0).toString(16).padStart(2, '0')}`);
}

/** The key of identifier `name`. */
export function unident(name: string): string {
  return name.replace(/\$([0-9a-f]{2})/g, (_, hex: string) => String.fromCharCode(Number.parseInt(hex, 16)));
}

/** The runtime's module list (`runtime/modules.json`). */
export function runtimeModules(): string[] {
  const file = join(RUNTIME_DIR, 'modules.json');
  return existsSync(file) ? (JSON.parse(readFileSync(file, 'utf8')) as string[]) : [];
}

/** The modules a built panel takes from the runtime, by key, sorted. */
export function panelImports(code: string): string[] {
  const names = code.matchAll(new RegExp(`${RUNTIME_GLOBAL}\\.m\\.([A-Za-z0-9$]+)`, 'g'));
  return [...new Set([...names].map((match) => unident(match[1] ?? '')))].sort();
}

/** The panel's first statement: refuse to run without the runtime of its ABI and every module of
 * `names` (identifiers). An error, never a text in the panel: it only meets a broken install. */
export function runtimeGuard(names: string[]): string {
  const list = JSON.stringify(names);
  return `(function(r,n){if(!r||r.abi!==${RUNTIME_ABI}||!n.every(function(k){return k in r.m}))throw new Error("this panel needs rBrowser's panel runtime ${RUNTIME_ABI} (${RUNTIME_URL}); update rBrowser or the plugin")})(globalThis.${RUNTIME_GLOBAL},${list});\n`;
}

/** The plugin of a panel built against the runtime: its imports of runtime modules become the
 * runtime's globals, the icons its own scan found are registered first, and `panel.css` keeps only
 * what `runtime.css` lacks. `entry` is the panel's entry, absolute. Build only: Vitest compiles a
 * panel's components with everything. */
export function runtimePlugin(entry: string): Plugin {
  const modules = new Set(runtimeModules());
  const collect = process.env.RB_PANEL_RUNTIME_COLLECT;
  const taken = new Set<string>();
  const ICONS = 'virtual:rb-panel-icons';
  return {
    name: 'rbrowser:panel-runtime',
    apply: 'build',
    enforce: 'pre',
    config() {
      return { build: { rolldownOptions: { output: { globals: (key: string) => `${RUNTIME_GLOBAL}.m.${ident(key)}` } } } };
    },
    async resolveId(source, importer, options) {
      if (source === ICONS) return `\0${ICONS}`;
      if (!importer) return null;
      const resolved = await this.resolve(source, importer, { ...options, skipSelf: true });
      if (!resolved || resolved.external) return resolved;
      const key = runtimeKey(resolved.id);
      if (!key) return resolved;
      if (collect) taken.add(key);
      else if (!modules.has(key)) this.error(`${key} is not in the panel runtime: run \`npm run build:runtime\` in plugins/web-common/panel-ui`);
      return { id: key, external: true };
    },
    load(id) {
      if (id !== `\0${ICONS}`) return null;
      // Nuxt UI's icon plugin (runtime/vue/plugins/icons.js) with the panel's icons: `addIcon` is
      // the runtime's, so they join the icons the runtime registered.
      return [
        "import { addIcon } from '@iconify/vue';",
        "import { init } from 'virtual:nuxt-ui-icons';",
        'init((name, data) => {',
        "  const colon = name.indexOf(':');",
        "  if (colon !== -1 && name.slice(0, colon).includes('-')) addIcon(name.replace(':', '-'), data);",
        '  return addIcon(name, data);',
        '});',
        '',
      ].join('\n');
    },
    transform(code, id) {
      return resolve(id.split('?')[0] ?? '') === entry ? `import ${JSON.stringify(ICONS)};\n${code}` : null;
    },
    renderChunk(code, chunk) {
      return runtimeGuard(chunk.imports.filter((key) => !key.startsWith('\0')).map(ident).sort()) + code;
    },
    // After Vite's CSS plugin has put the stylesheet into the bundle.
    generateBundle: { order: 'post', async handler(_, bundle) {
      if (collect) {
        const { appendFileSync } = await import('node:fs');
        appendFileSync(collect, [...taken].map((key) => `${key}\n`).join(''));
      }
      const shared = join(RUNTIME_DIR, 'dist', RUNTIME_FILES.css);
      for (const output of Object.values(bundle)) {
        if (output.type === 'asset' && output.fileName.endsWith('.css') && typeof output.source === 'string') {
          output.source = existsSync(shared) ? await withoutShared(output.source, readFileSync(shared, 'utf8')) : output.source;
        }
      }
    } },
  };
}

/** `css` without what `shared` holds alike: a declaration the same rule there has, a statement
 * at-rule there too, and then every rule and at-rule left empty. A rule matches by its at-rule
 * ancestry and each of its selectors, so `.a{x}` is held by `.a,.b{x}` (the minifier merges). */
export async function withoutShared(css: string, shared: string): Promise<string> {
  const { default: postcss } = await import('postcss');
  type Node = import('postcss').ChildNode;
  type Container = import('postcss').Container;
  // A node's places below one place of its parent: one per selector of a rule.
  const keys = (node: Node): string[] => {
    if (node.type === 'rule') return node.selectors.map((selector) => `rule ${selector}`);
    if (node.type === 'atrule') return [`@${node.name} ${node.params}${node.nodes ? ' {}' : ''}`];
    if (node.type === 'decl') return [`${node.prop}:${node.value}${node.important ? '!' : ''}`];
    return [];
  };
  const placesOf = (node: Node, parents: string[]): string[] => parents.flatMap((parent) => keys(node).map((key) => `${parent}\n${key}`));
  // Every place of `shared`: each declaration and statement under each of its paths.
  const held = new Set<string>();
  const walk = (container: Container, parents: string[]): void => {
    container.each((node) => {
      if (node.type === 'comment') return;
      const places = placesOf(node, parents);
      for (const place of places) held.add(place);
      if ('nodes' in node && node.nodes) walk(node as Container, places);
    });
  };
  walk(postcss.parse(shared), ['']);
  const prune = (container: Container, parents: string[]): void => {
    container.each((node) => {
      if (node.type === 'comment') return;
      const places = placesOf(node, parents);
      const inShared = places.length > 0 && places.every((place) => held.has(place));
      if ('nodes' in node && node.nodes) {
        const empty = node.nodes.length === 0;
        prune(node as Container, places);
        // Left empty by the pruning, or empty in both (`@layer components {}`).
        if (node.nodes.every((child) => child.type === 'comment') && (!empty || inShared)) node.remove();
      } else if (inShared) {
        node.remove();
      }
    });
  };
  const root = postcss.parse(css);
  prune(root, ['']);
  return root.toString();
}
