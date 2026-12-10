// The page-side bundles of responsive-images (src/collect.js) from the preset web-
// common/bundle.mjs; src/bundle.test.ts holds them fresh.

import { bundler } from '../../../web-common/bundle.mjs';

export const BUNDLES = [
  { entry: 'src/collect-entry.ts', out: '../src/collect.js', globalName: 'ResponsiveImagesCollect' },
];

export const { bundle } = bundler(import.meta.url, {
  plugin: 'responsive-images',
  budget: 64 * 1024,
  bundles: BUNDLES,
});
