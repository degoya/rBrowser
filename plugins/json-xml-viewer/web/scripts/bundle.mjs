// The page-side bundles of json-xml-viewer (page/viewer.js) from the preset web-common/bundle.mjs;
// src/bundle.test.ts holds them fresh.

import { bundler } from '../../../web-common/bundle.mjs';

export const BUNDLES = [{ entry: 'src/main.ts', out: '../page/viewer.js' }];

export const { bundle } = bundler(import.meta.url, {
  plugin: 'json-xml-viewer',
  budget: 64 * 1024,
  bundles: BUNDLES,
});
