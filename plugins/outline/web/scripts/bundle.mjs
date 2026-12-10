// The page-side bundles of outline (src/collect.js) from the preset web-common/bundle.mjs;
// src/bundle.test.ts holds them fresh.

import { bundler } from '../../../web-common/bundle.mjs';

export const BUNDLES = [
  { entry: 'src/collect-entry.ts', out: '../src/collect.js', globalName: 'OutlineCollect' },
];

export const { bundle } = bundler(import.meta.url, {
  plugin: 'outline',
  budget: 64 * 1024,
  bundles: BUNDLES,
});
