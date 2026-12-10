// The page-side bundles of simulators (page/simulators.js) from the preset web-common/bundle.mjs.

import { bundler } from '../../../web-common/bundle.mjs';

export const BUNDLES = [
  { entry: 'src/page.ts', out: '../page/simulators.js' },
];

export const { bundle } = bundler(import.meta.url, {
  plugin: 'simulators',
  budget: 24 * 1024,
  bundles: BUNDLES,
});
