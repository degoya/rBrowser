// The container-queries panel in the sandboxed frame, loaded by e2e.mjs and by the panel's accessibility test
// (src/a11y/panelA11y.ts, RB-090-08): two named containers in two views, one resized across a boundary - the panel's own test fixture, which Node
// loads as TypeScript.
import { ANALYSIS } from '../../../../container-queries/web/src/panel/fixtures.ts';

export default {
  title: 'Container queries',
  tooltip: '#analyze',
  answer: (call) => (call.tool === 'analyze' ? ANALYSIS : {}),
};
