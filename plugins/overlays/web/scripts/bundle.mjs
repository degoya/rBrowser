// The page-side bundles of overlays (page/overlays.js, assets/measure.js) from the preset web-
// common/bundle.mjs.

import { bundler } from '../../../web-common/bundle.mjs';

export const BUNDLES = [
  { entry: 'src/page.ts', out: '../page/overlays.js' },
  { entry: 'src/measure-entry.ts', out: '../assets/measure.js', globalName: '__rbOverlaysMeasure' },
];

export const { bundle } = bundler(import.meta.url, {
  plugin: 'overlays',
  budget: 40 * 1024,
  bundles: BUNDLES,
});
