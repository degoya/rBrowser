// The Nuxt UI panels in a real headless Chromium, the way rBrowser runs them (RB-080-83): each
// built panel in an `<iframe sandbox="allow-scripts">` of a stand-in panels window, its files
// served with the panel CSP as a header (with `sandbox allow-scripts`) and as the document's first
// element, exactly as crates/rbrowser/src/plugins/panels.rs serves them, with the shared panel
// runtime at `/_runtime/<ABI>/` (RB-100-47). Every request outside the panel's files is aborted
// and counted. The stand-in answers `settings` with the plugin's English
// texts and the theme, and every `call` with a canned answer. A panel passes when it draws its
// title, no request left the frame, no console message and no page error came, a tooltip opens,
// and dark switches the colours. With a layout it also runs what happy-dom cannot (RB-090-08):
// axe-core with every WCAG 2.2 A and AA rule, `color-contrast` and `target-size` included, in the
// dark and the light theme, and the panel at 200 % text (`ui.textScale`), where every control
// must still be reachable - scrolled into sight, its middle is the control, not cut off or
// covered. Opt-in, not part of `npm test`: `npm run test:e2e` (Playwright's
// Chromium headless shell must be installed: `npx playwright-core install chromium-headless-shell`).
// With RB_PANEL_SHOTS=<folder> it saves each panel light and dark as `<plugin>-<theme>.png` there.
// Beside the two below, every `e2e-panels/<plugin>.mjs` adds a panel (RB-080-87): its default
// export is a spec as here - `title`, `tooltip` (an element with a tooltip), `answer(call)` and an
// optional `check(frame, expect, page)` (`page.evaluate((m) => window.send(m), message)` posts as
// the panels window). With RB_PANELS=<id>,<id> only those panels run.

import { chromium } from 'playwright-core';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join, normalize, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { createRequire, registerHooks } from 'node:module';
import { cutOffControls } from './e2e-zoom.mjs';
import { RUNTIME_ABI, RUNTIME_DIR } from '../vite.runtime.ts';

const here = dirname(fileURLToPath(import.meta.url));
const PLUGINS = resolve(here, '..', '..', '..');
// crates/rbrowser/src/plugins/panels.rs PANEL_CSP; a test there holds the header form.
const CSP =
  "default-src 'none'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; " +
  "font-src 'self' data:; media-src 'self' data:; connect-src 'none'; frame-src 'none'; worker-src 'none'; " +
  "form-action 'none'; base-uri 'none'";
const TYPES = { html: 'text/html', js: 'text/javascript', css: 'text/css', txt: 'text/plain' };
// A spec may take a panel's own TypeScript fixture (Node strips the types): its relative imports
// are written as Vite resolves them, without the `.ts` and JSON without its attribute.
registerHooks({
  resolve(specifier, context, next) {
    const relative = specifier.startsWith('./') || specifier.startsWith('../');
    if (relative && specifier.endsWith('.json')) return { ...next(specifier, context), importAttributes: { type: 'json' } };
    if (relative && !/\.[a-z]+$/.test(specifier) && context.parentURL?.endsWith('.ts')) return next(`${specifier}.ts`, context);
    return next(specifier, context);
  },
});

/** The panels' canned answers: every `e2e-panels/<plugin>.mjs`. */
const PANELS = {};

const more = join(here, 'e2e-panels');
for (const file of existsSync(more) ? readdirSync(more).filter((name) => name.endsWith('.mjs')).sort() : []) {
  PANELS[file.slice(0, -'.mjs'.length)] = (await import(pathToFileURL(join(more, file)).href)).default;
}
const only = process.env.RB_PANELS?.split(',').filter(Boolean);

function flatten(value, prefix, into) {
  if (typeof value === 'string') into[prefix] = value;
  else if (value && typeof value === 'object') for (const [key, child] of Object.entries(value)) flatten(child, prefix ? `${prefix}.${key}` : key, into);
  return into;
}

const parent = (plugin) => `<!doctype html><html><body style="margin:0">
<iframe id="panel" sandbox="allow-scripts" style="width:900px;height:700px;border:0" src="http://plugin.test/${plugin}/panel/index.html"></iframe>
<script>
  window.posted = [];
  const frame = document.getElementById('panel');
  window.send = (message) => frame.contentWindow.postMessage(message, '*');
  addEventListener('message', (event) => {
    if (event.source !== frame.contentWindow) return;
    window.posted.push(event.data);
    window.onPanelMessage(event.data);
  });
</script></body></html>`;

const AXE = readFileSync(createRequire(import.meta.url).resolve('axe-core/axe.min.js'), 'utf8');
const WCAG_TAGS = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'];

/** axe-core's WCAG violations in `frame`, each as its rule and the first elements it names. */
async function axeIn(frame) {
  if (!(await frame.evaluate(() => 'axe' in window))) await frame.evaluate(AXE);
  return frame.evaluate(async (tags) => {
    // No preload: axe would fetch the stylesheets, which the panel CSP refuses (connect-src 'none').
    const result = await window.axe.run(document, { runOnly: { type: 'tag', values: tags }, resultTypes: ['violations'], preload: false });
    return result.violations.map((v) => `${v.id} (${v.nodes.length}): ${v.nodes.slice(0, 3).map((n) => `${n.target.join(' ')} - ${n.any.concat(n.all).map((c) => c.message).join('; ')}`).join(' | ')}`);
  }, WCAG_TAGS);
}

/** Waits until the colour transitions of a theme switch ended (a spinner's endless one aside):
 * axe measures the colours as drawn. */
async function settled(frame) {
  await frame.waitForFunction(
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

const browser = await chromium.launch();
for (const [plugin, spec] of Object.entries(PANELS)) {
  if (only && !only.includes(plugin)) continue;
  const strings = flatten(JSON.parse(readFileSync(join(PLUGINS, plugin, 'locales', 'en.json'), 'utf8')), '', {});
  const context = await browser.newContext();
  const blocked = [];
  await context.route('**/*', async (route) => {
    const url = new URL(route.request().url());
    if (url.host === 'shell.test') return route.fulfill({ contentType: 'text/html', body: parent(plugin) });
    const path = normalize(decodeURIComponent(url.pathname)).replace(/^\/+/, '');
    // The shared runtime (RB-100-47) at the path panels.rs serves it, every plugin's origin.
    const runtime = `_runtime/${RUNTIME_ABI}/`;
    if (url.host === 'plugin.test' && (path.startsWith(`${plugin}/panel/`) || path.startsWith(runtime))) {
      let body = readFileSync(path.startsWith(runtime) ? join(RUNTIME_DIR, 'dist', path.slice(runtime.length)) : join(PLUGINS, path));
      const type = TYPES[path.split('.').pop()] ?? 'application/octet-stream';
      if (type === 'text/html') body = `<meta http-equiv="Content-Security-Policy" content="${CSP}">\n${body}`;
      return route.fulfill({ contentType: type, body, headers: { 'Content-Security-Policy': `${CSP}; sandbox allow-scripts` } });
    }
    blocked.push(url.href);
    return route.abort();
  });
  const page = await context.newPage();
  const logs = [];
  page.on('console', (message) => logs.push(`${message.type()}: ${message.text()}`));
  page.on('pageerror', (error) => logs.push(`pageerror: ${error.message}`));
  const settings = (theme, more = {}) => ({ type: 'settings', strings, settings: { 'ui.theme': theme, ...more } });
  await page.exposeFunction('onPanelMessage', async (message) => {
    if (message?.type === 'settings') await page.evaluate((m) => window.send(m), settings('light'));
    else if (message?.type === 'call') {
      await page.evaluate((m) => window.send(m), { type: 'result', id: message.id, ok: true, value: spec.answer(message) });
    }
  });
  const started = Date.now();
  await page.goto('http://shell.test/');
  const frame = page.frameLocator('#panel');
  try {
    await frame.locator('#title').filter({ hasText: spec.title }).waitFor({ timeout: 15_000 });
    console.log(`     ${plugin}: drawn ${Date.now() - started} ms after the window's navigation`);
    expect(`${plugin}: draws its title`, true);
    await frame.locator(spec.tooltip).hover();
    const name = await frame.locator(spec.tooltip).getAttribute('aria-label');
    await frame.getByRole('tooltip').filter({ hasText: name ?? '' }).first().waitFor({ timeout: 3000 });
    expect(`${plugin}: a tooltip opens in the frame`, true);
    const background = () => frame.locator('body').evaluate((body) => getComputedStyle(body).backgroundColor);
    const light = await background();
    const shots = process.env.RB_PANEL_SHOTS;
    if (shots) await page.screenshot({ path: join(shots, `${plugin}-light.png`) });
    await page.evaluate((m) => window.send(m), settings('dark'));
    await frame.locator('html.dark').waitFor({ timeout: 3000 });
    const dark = await background();
    if (shots) await page.screenshot({ path: join(shots, `${plugin}-dark.png`) });
    expect(`${plugin}: dark switches the colours`, light !== dark, { light, dark });
    if (spec.check) await spec.check(frame, expect, page);
    const panel = page.frames().find((one) => one.url().startsWith(`http://plugin.test/${plugin}/`));
    await page.mouse.move(0, 0);
    for (const theme of ['dark', 'light']) {
      await page.evaluate((m) => window.send(m), settings(theme));
      await frame.locator(theme === 'dark' ? 'html.dark' : 'html:not(.dark)').waitFor({ timeout: 3000 });
      await settled(panel);
      const violations = await axeIn(panel);
      expect(`${plugin}: axe-core finds no WCAG 2.2 A/AA violation, contrast and target size included (${theme})`, violations.length === 0, violations);
    }
    await page.evaluate((m) => window.send(m), settings('light', { 'ui.textScale': 200 }));
    await frame.locator('html[style*="font-size: 200%"]').waitFor({ timeout: 3000 });
    await settled(panel);
    const cut = await panel.evaluate(cutOffControls);
    expect(`${plugin}: at 200 % text every control is reachable, none cut off`, cut.length === 0, cut);
  } catch (error) {
    expect(`${plugin}: runs`, false, String(error));
  }
  const origin = await frame.locator('body').evaluate(() => origin).catch(() => '?');
  expect(`${plugin}: runs with an opaque origin`, origin === 'null', origin);
  expect(`${plugin}: no request leaves the frame`, blocked.length === 0, blocked);
  expect(`${plugin}: no console message or page error`, logs.length === 0, logs);
  await context.close();
}
await browser.close();

if (failures.length > 0) {
  console.error(`\n${failures.length} failed:\n${failures.join('\n')}`);
  process.exit(1);
}
console.log('\nall panels passed');
