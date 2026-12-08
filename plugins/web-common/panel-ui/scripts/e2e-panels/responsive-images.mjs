// The responsive-images panel in the sandboxed frame, loaded by e2e.mjs and by the panel's
// accessibility test (src/a11y/panelA11y.ts, RB-090-08): the check of two breakpoints and a
// Firefox view without the engine - the panel's own test fixture, which Node loads as TypeScript.
import { ANSWER } from '../../../../responsive-images/web/src/panel/fixtures.ts';

export default {
  title: 'Responsive images',
  tooltip: '#refresh',
  answer: (call) => (call.tool === 'check' ? ANSWER : {}),
};
