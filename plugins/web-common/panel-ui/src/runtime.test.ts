// @vitest-environment node
// The shared panel runtime (RB-100-47, docs/adr/0004-shared-panel-runtime.md): its keys and
// identifiers, the stylesheet subtraction, and the committed runtime and panels - fresh, within
// their budgets, holding neither Vue nor Nuxt UI in a panel, the runtime's module list exactly what
// the panels take.
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { checkBuilt, RUNTIME, RUNTIME_PANEL_BUDGET } from '../vite.panel.ts';
import { ident, keyPath, panelImports, RUNTIME_ABI, RUNTIME_FILES, RUNTIME_URL, runtimeGuard, runtimeKey, runtimeModules, unident, withoutShared } from '../vite.runtime.ts';
import { runtimePanels } from '../scripts/build-runtime.mjs';

const HERE = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const PLUGINS = resolve(HERE, '..', '..');

describe('runtime keys', () => {
  it('names a module below node_modules by its path there and panel-ui by its own', () => {
    expect(runtimeKey('/x/plugins/node_modules/@nuxt/ui/dist/runtime/components/Button.vue')).toBe('@nuxt/ui/dist/runtime/components/Button.vue');
    expect(runtimeKey('/x/plugins/node_modules/vue/dist/vue.runtime.esm-bundler.js?v=1')).toBe('vue/dist/vue.runtime.esm-bundler.js');
    expect(runtimeKey(join(HERE, 'src', 'mount.ts'))).toBe('rbrowser-panel-ui/src/mount.ts');
    expect(keyPath('rbrowser-panel-ui/src/mount.ts')).toBe(join(HERE, 'src', 'mount.ts'));
  });

  it('leaves a panel its own code, its tests, virtual modules and helpers', () => {
    expect(runtimeKey(join(PLUGINS, 'seo', 'web', 'src', 'panel', 'App.vue'))).toBeUndefined();
    expect(runtimeKey(join(HERE, 'src', 'mount.test.ts'))).toBeUndefined();
    expect(runtimeKey('virtual:nuxt-ui-icons')).toBeUndefined();
    expect(runtimeKey('\0plugin-vue:export-helper')).toBeUndefined();
    expect(runtimeKey(join(PLUGINS, 'web-common', 'src', 'is-object.ts'))).toBeUndefined();
  });

  it('turns a key into an identifier and back', () => {
    for (const key of ['@nuxt/ui/dist/runtime/components/Button.vue', 'vue/dist/vue.runtime.esm-bundler.js', 'a$b_c']) {
      expect(ident(key)).toMatch(/^[A-Za-z0-9$]+$/);
      expect(unident(ident(key))).toBe(key);
    }
  });

  it('reads the modules a built panel takes', () => {
    const code = `${runtimeGuard([ident('b/x.js'), ident('a/y.vue')])}(function(e,t){})(__rbPanelRuntime.m.${ident('b/x.js')},__rbPanelRuntime.m.${ident('a/y.vue')});`;
    expect(panelImports(code)).toEqual(['a/y.vue', 'b/x.js']);
    expect(code).toContain(`r.abi!==${RUNTIME_ABI}`);
  });
});

describe('withoutShared', () => {
  it('drops what the runtime holds alike and keeps the rest', async () => {
    const shared = '@layer theme{:root,:host{--a:1;--b:2}}@layer utilities{.p-2,.p-3{padding:1px}.m-1{margin:1px}}.x{color:red}@property --tw{syntax:"*";inherits:false}';
    const panel = '@layer theme{:root,:host{--a:1;--c:3}}@layer utilities{.p-2{padding:1px}.m-1{margin:2px}}.x{color:red}.own{display:block}@property --tw{syntax:"*";inherits:false}';
    const left = await withoutShared(panel, shared);
    expect(left).toContain('--c:3');
    expect(left).not.toContain('--a:1');
    expect(left).not.toContain('.p-2');
    expect(left).toContain('.m-1{margin:2px}');
    expect(left).toContain('.own{display:block}');
    expect(left).not.toContain('.x{');
    expect(left).not.toContain('@property');
  });

  it('keeps a rule one of whose selectors the runtime lacks', async () => {
    const left = await withoutShared('.a,.b{color:red}', '.a{color:red}');
    expect(left).toContain('color:red');
  });
});

describe('the committed runtime and panels', () => {
  const panels = runtimePanels(PLUGINS);
  const dist = (web: string) => join(web, '..', 'panel', 'dist');

  it('every first-party panel is built against the runtime', () => {
    expect(panels.length).toBeGreaterThanOrEqual(28);
  });

  it('the runtime is fresh and within its budget', () => {
    const { stale, over } = checkBuilt(RUNTIME, 'vite.runtime.config.ts');
    expect(stale, 'run `npm run build:runtime` in plugins/web-common/panel-ui').toEqual([]);
    expect(over).toEqual([]);
  }, 180_000);

  it('provides exactly the modules the panels take', () => {
    const taken = new Set(panels.flatMap((web) => panelImports(readFileSync(join(dist(web), 'panel.js'), 'utf8'))));
    expect(runtimeModules()).toEqual([...taken].sort());
  });

  it('no panel bundles Vue, Nuxt UI or Reka UI', () => {
    for (const web of panels) {
      const licences = readFileSync(join(dist(web), 'THIRD-PARTY-LICENSES.txt'), 'utf8');
      const bundled = licences.split('\n').filter((line) => /^(vue|@vue\/[a-z-]+|@nuxt\/ui|reka-ui) \d/.test(line));
      expect(bundled, web).toEqual([]);
      const size = Buffer.byteLength(readFileSync(join(dist(web), 'panel.js')));
      expect(size, web).toBeLessThanOrEqual(RUNTIME_PANEL_BUDGET['panel.js'] ?? 0);
    }
  });

  it('every panel document loads the runtime of its ABI before its own files', () => {
    for (const web of panels) {
      const html = readFileSync(join(web, '..', 'panel', 'index.html'), 'utf8');
      const at = (needle: string) => html.indexOf(needle);
      expect(at(`href="${RUNTIME_URL}${RUNTIME_FILES.css}"`), web).toBeGreaterThan(-1);
      expect(at(`href="${RUNTIME_URL}${RUNTIME_FILES.css}"`), web).toBeLessThan(at('href="dist/panel.css"'));
      expect(at(`src="${RUNTIME_URL}${RUNTIME_FILES.js}"`), web).toBeGreaterThan(-1);
      expect(at(`src="${RUNTIME_URL}${RUNTIME_FILES.js}"`), web).toBeLessThan(at('src="dist/panel.js"'));
    }
  });

  it('all panel/dist folders together stay under 5 MB', () => {
    let total = 0;
    for (const id of readdirSync(PLUGINS)) {
      const folder = join(PLUGINS, id, 'panel', 'dist');
      if (!existsSync(folder)) continue;
      for (const name of readdirSync(folder)) total += statSync(join(folder, name)).size;
    }
    expect(total).toBeLessThan(5_000_000);
  });
});
