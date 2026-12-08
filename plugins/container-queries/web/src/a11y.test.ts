// RB-090-08: the container-queries panel passes axe-core's WCAG 2.2 A and AA rules and the keyboard checks in
// the dark and the light theme, its calls answered as scripts/e2e.mjs answers them.
import { describePanelA11y } from '../../../web-common/panel-ui/src/a11y/panelA11y';
import App from './panel/App.vue';

describePanelA11y('container-queries', App);
