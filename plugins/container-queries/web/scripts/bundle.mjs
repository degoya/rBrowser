// The page-side bundles of container-queries (page/containers.js, assets/analyze.js) from the
// preset web-common/bundle.mjs; src/bundle.test.ts holds them fresh.

import { bundler } from '../../../web-common/bundle.mjs';

export const BUNDLES = [
  { entry: 'src/page.ts', out: '../page/containers.js' },
  { entry: 'src/analyze-entry.ts', out: '../assets/analyze.js', globalName: '__rbContainers' },
];

export const { bundle } = bundler(import.meta.url, {
  plugin: 'container-queries',
  budget: 40 * 1024,
  bundles: BUNDLES,
});
