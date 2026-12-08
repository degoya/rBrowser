// The structured-data panel in the sandboxed frame, loaded by e2e.mjs and by the panel's accessibility test
// (src/a11y/panelA11y.ts, RB-090-08): nested nodes, a reference and findings - the panel's own test fixture, which Node
// loads as TypeScript.
import { ANSWER } from '../../../../structured-data/web/src/panel/answers.ts';

export default {
  title: 'Structured data',
  tooltip: '#refresh',
  answer: (call) => (call.tool === 'inspect' ? ANSWER : {}),
};
