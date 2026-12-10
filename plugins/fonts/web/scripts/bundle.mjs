// The page-side bundles of fonts (src/page.js), built by the shared preset plugins/web-
// common/bundle.mjs; src/bundle.test.ts holds them fresh.

import { bundler } from '../../../web-common/bundle.mjs';

export const BUNDLES = [
  { entry: 'src/collect-entry.ts', out: '../src/page.js', globalName: 'FontsPage' },
];

export const { bundle } = bundler(import.meta.url, {
  plugin: 'fonts',
  budget: 64 * 1024,
  bundles: BUNDLES,
});
