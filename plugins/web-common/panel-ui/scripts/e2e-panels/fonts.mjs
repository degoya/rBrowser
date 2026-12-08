// The Fonts panel in the sandboxed frame, loaded by e2e.mjs and by the panel's accessibility test
// (src/a11y/panelA11y.ts): two views, a web font sent to the panel part by part as the tool
// `preview` sends it, a generic family and one text role.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..', '..', '..', '..', '..');
const INTER = readFileSync(join(ROOT, 'tests', 'fixtures', 'site', 'fonts', 'inter-400.woff2'));
const PART = 40 * 1024;
const INTER_SRC = 'https://site.test/fonts/inter-400.woff2';
const view = (id, label, engine = 'chromium') => ({ id, label, width: id * 400, engine });

export default {
  title: 'Fonts',
  tooltip: '#refresh',
  answer: (call) => {
    if (call.tool === 'preview') {
      const offset = call.args.offset ?? 0;
      const data = INTER.subarray(offset, offset + PART).toString('base64');
      return { src: call.args.src, offset, total: INTER.length, data, done: offset + PART >= INTER.length };
    }
    if (call.tool !== 'list') return {};
    const usage = [{ view: 1, elements: 12, weights: [400], styles: ['normal'], sizes: [16] }];
    return {
      views: [view(1, 'md'), view(2, 'mobile', 'firefox')],
      families: [
        {
          family: 'Inter', provider: 'own', host: 'site.test', webFont: true, formats: ['woff2'], variable: false, fileKb: Math.round(INTER.length / 1024),
          faces: [{ weight: '400', style: 'normal', display: 'swap', unicodeRange: '', src: INTER_SRC, format: 'woff2', kb: 1, preloaded: false, status: [{ view: 1, state: 'loaded' }] }],
          usage, rendered: [],
        },
        { family: 'ui-monospace', provider: 'generic', host: '', webFont: false, formats: [], variable: false, fileKb: null, faces: [], usage, rendered: [] },
      ],
      roles: [{ role: 'h1', views: [{ view: 1, width: 400, min: 32, max: 32 }], growth: null, scaled: null, jump: false }],
      findings: [],
    };
  },
  /** The web font came through the tool as bytes and loaded as a FontFace in the frame. */
  check: async (frame, expect) => {
    await frame.locator('#families [role="option"]:first-child [data-preview]').waitFor({ timeout: 5000 });
    const loaded = await frame.locator('body').evaluate(() => [...document.fonts].filter((face) => face.status === 'loaded').map((face) => face.family));
    expect('fonts: the web font loads from its bytes, no request', loaded.includes('rb-preview-1'), loaded);
  },
};
