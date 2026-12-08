// The load-test panel in the sandboxed frame, loaded by e2e.mjs and by the panel's accessibility test
// (src/a11y/panelA11y.ts, RB-090-08): a trusted workspace with one scenario, nothing running - the panel's own test fixture, which Node
// loads as TypeScript.
import { STATE } from '../../../../load-test/web/src/panel/fixtures.ts';

export default {
  title: 'Load test',
  tooltip: '#refresh',
  answer: (call) => (call.args?.op?.op === 'state' ? STATE : {}),
};
