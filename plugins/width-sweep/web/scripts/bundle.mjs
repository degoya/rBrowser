// The page-side bundles of width-sweep (src/detect.js) from the preset web-common/bundle.mjs;
// src/bundle.test.ts holds them fresh.

import { bundler } from '../../../web-common/bundle.mjs';

export const BUNDLES = [{ entry: 'src/detect-entry.ts', out: '../src/detect.js', globalName: 'WidthSweepDetect' }];

export const { bundle } = bundler(import.meta.url, {
  plugin: 'width-sweep',
  budget: 32 * 1024,
  bundles: BUNDLES,
});
