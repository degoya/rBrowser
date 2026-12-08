// The live-css panel in the sandboxed frame, loaded by e2e.mjs and by the panel's accessibility test
// (src/a11y/panelA11y.ts, RB-090-08): a trusted draft of two blocks - the panel's own test fixture, which Node
// loads as TypeScript.
import { STATE } from '../../../../live-css/web/src/panel/fixtures.ts';

export default {
  title: 'Live CSS',
  tooltip: '#add',
  answer: (call) => (call.tool === 'set' ? STATE : {}),
};
