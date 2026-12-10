// The page-side bundles of peek (page/peek.js, src/collect.js) from the preset web-
// common/bundle.mjs; src/bundle.test.ts holds them fresh.

import { bundler } from '../../../web-common/bundle.mjs';

export const BUNDLES = [
  { entry: 'src/main.ts', out: '../page/peek.js' },
  { entry: 'src/collect-entry.ts', out: '../src/collect.js', globalName: 'PeekCollect' },
];

export const { bundle } = bundler(import.meta.url, {
  plugin: 'peek',
  budget: 64 * 1024,
  bundles: BUNDLES,
});
