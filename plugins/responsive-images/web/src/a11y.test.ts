// RB-090-08: the responsive-images panel passes axe-core's WCAG 2.2 A and AA rules and the keyboard checks in
// the dark and the light theme, with its check answered as in Chromium (`e2e-panels/responsive-images.mjs`).
import { describePanelA11y } from '../../../web-common/panel-ui/src/a11y/panelA11y';
import App from './panel/App.vue';

describePanelA11y('responsive-images', App);
