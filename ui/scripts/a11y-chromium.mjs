// The shell's pages in a real headless Chromium (RB-090-08): what happy-dom cannot measure. The
// Vite dev server serves the shell with its mock core (`src/ipc/mockTransport.ts`, the theme
// `system`), and every page - the toolbar, the status bar, the canvas board and each route of the
// pages window - is loaded in the dark and the light colour scheme and runs axe-core with every
// WCAG 2.2 A and AA rule, `color-contrast` and `target-size` included. At 200 % text (the root
// font size, as `src/theme/textScale.ts` sets it) every control of the pages window must still be
// reachable: scrolled into sight, its middle is the control, not cut off or covered
// (`plugins/web-common/panel-ui/scripts/e2e-zoom.mjs`). Opt-in, not part of `npm test`:
// `npm run test:a11y` (Playwright's Chromium headless shell must be installed:
// `npx playwright-core install chromium-headless-shell`). With RB_PAGES=<page>,<page> only those
// run (`toolbar`, `status-bar`, `canvas-board`, `#/<route>`).

import { chromium } from 'playwright-core';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createServer } from 'vite';
import { cutOffControls } from '../../plugins/web-common/panel-ui/scripts/e2e-zoom.mjs';

const UI = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const WCAG_TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];
const AXE = readFileSync(createRequire(import.meta.url).resolve('axe-core/axe.min.js'), 'utf8');

/** The routes of the pages window, read from `src/settings/routes.ts`'s `PAGES`. */
function routes() {
  const source = readFileSync(join(UI, 'src', 'settings', 'routes.ts'), 'utf8');
  const body = source.slice(source.indexOf('export const PAGES'), source.indexOf('};', source.indexOf('export const PAGES')));
  const gallery = readFileSync(join(UI, 'src', 'sitemap', 'gallery', 'gallery.ts'), 'utf8').match(/GALLERY_ROUTE = '([^']+)'/)?.[1];
  return [...body.matchAll(/^\s*(?:'([^']+)'|(\w+)|\[GALLERY_ROUTE\])\s*[,:]/gm)].map((m) => m[1] ?? m[2] ?? gallery);
}

/** Each page: its name, its file and the size of the view CEF gives it. */
const PAGES = [
  // The toolbar as wide as every group stays in the row.
  { name: 'toolbar', file: 'index.html', viewport: { width: 2560, height: 48 } },
  { name: 'status-bar', file: 'status-bar.html', viewport: { width: 1280, height: 28 } },
  { name: 'canvas-board', file: 'canvas-board.html', viewport: { width: 1280, height: 720 } },
  ...routes().map((route) => ({ name: `#/${route}`, file: `settings.html#/${route}`, viewport: { width: 1000, height: 720 }, zoom: true })),
];
const only = process.env.RB_PAGES?.split(',').filter(Boolean);

async function axeIn(page) {
  if (!(await page.evaluate(() => 'axe' in window))) await page.evaluate(AXE);
  return page.evaluate(async (tags) => {
    const result = await window.axe.run(document, { runOnly: { type: 'tag', values: tags }, resultTypes: ['violations'] });
    return result.violations.map((v) => `${v.id} (${v.nodes.length}): ${v.nodes.slice(0, 3).map((n) => `${n.target.join(' ')} - ${n.any.concat(n.all).map((c) => c.message).join('; ')}`).join(' | ')}`);
  }, WCAG_TAGS);
}

/** Waits until the page drew and its transitions ended (a spinner's endless one aside). */
async function settled(page) {
  await page.waitForLoadState('networkidle');
  await page.waitForFunction(() => (document.querySelector('#app')?.textContent ?? '').trim() !== '' || document.querySelector('#app')?.children.length, null, { timeout: 10000 });
  await page.waitForFunction(
    () => document.getAnimations().every((a) => a.playState !== 'running' || a.effect?.getComputedTiming().iterations === Infinity),
    null,
    { timeout: 5000 },
  );
}

const failures = [];
function expect(what, ok, actual) {
  if (!ok) failures.push(`${what}: got ${JSON.stringify(actual)}`);
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${what}`);
}

const server = await createServer({ root: UI, configFile: join(UI, 'vite.config.ts'), logLevel: 'error', server: { host: '127.0.0.1', port: 0 } });
await server.listen();
const base = server.resolvedUrls?.local[0] ?? '';
const browser = await chromium.launch();
try {
  for (const spec of PAGES) {
    if (only && !only.includes(spec.name)) continue;
    for (const colorScheme of ['dark', 'light']) {
      const context = await browser.newContext({ viewport: spec.viewport, colorScheme });
      const page = await context.newPage();
      const errors = [];
      page.on('pageerror', (error) => errors.push(String(error)));
      try {
        await page.goto(`${base}${spec.file}`);
        await settled(page);
        const dark = await page.evaluate(() => document.documentElement.classList.contains('dark'));
        expect(`${spec.name}: draws in ${colorScheme}`, dark === (colorScheme === 'dark'), dark);
        const violations = await axeIn(page);
        expect(`${spec.name}: axe-core finds no WCAG 2.2 A/AA violation, contrast and target size included (${colorScheme})`, violations.length === 0, violations);
        if (spec.zoom && colorScheme === 'light') {
          await page.evaluate(() => {
            document.documentElement.style.fontSize = '200%';
          });
          await settled(page);
          const cut = await page.evaluate(cutOffControls);
          expect(`${spec.name}: at 200 % text every control is reachable, none cut off`, cut.length === 0, cut);
        }
      } catch (error) {
        expect(`${spec.name}: runs (${colorScheme})`, false, String(error));
      }
      expect(`${spec.name}: no page error (${colorScheme})`, errors.length === 0, errors);
      await context.close();
    }
  }
} finally {
  await browser.close();
  await server.close();
}

if (failures.length > 0) {
  console.error(`\n${failures.length} failed:\n${failures.join('\n')}`);
  process.exit(1);
}
console.log('\nall pages passed');
