// The security-headers panel in the sandboxed frame, loaded by e2e.mjs and by the panel's accessibility test
// (src/a11y/panelA11y.ts, RB-090-08): two environments compared, one that failed, a cookie row - the panel's own test fixture, which Node
// loads as TypeScript.
import { COMPARISON } from '../../../../security-headers/web/src/panel/answers.ts';

export default {
  title: 'Security headers',
  tooltip: '#refresh',
  answer: (call) => (call.tool === 'compare' ? COMPARISON : {}),
};
