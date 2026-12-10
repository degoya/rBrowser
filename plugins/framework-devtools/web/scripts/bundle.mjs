// The bundles of framework-devtools and their licence texts (RB-099-12) from the preset
// web-common/bundle.mjs; src/bundle.test.ts holds them fresh.
import { bundler } from '../../../web-common/bundle.mjs';

export const BUNDLES = [
  { entry: 'src/main-bridge.ts', out: '../page/bridge.js', budget: 64 * 1024 },
  { entry: 'src/react-panel.tsx', out: '../panel/dist/react.js', budget: 1536 * 1024 },
  { entry: 'src/vue-panel.ts', out: '../panel/dist/vue.js', budget: 256 * 1024 },
];
// The React DevTools frontend reads the defines as a bundler's constants.
const define = { 'process.env.NODE_ENV': '"production"', 'process.env.NODE_DEBUG': 'undefined' };
const licences = '../panel/dist/THIRD-PARTY-LICENSES.txt';
const preset = { plugin: 'framework-devtools', bundles: BUNDLES, esbuild: { jsx: 'automatic', define }, licences };
export const { bundle, thirdPartyLicences } = bundler(import.meta.url, preset);
