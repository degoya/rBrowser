// RB-090-08: the consent-check panel passes axe-core's WCAG 2.2 A and AA rules and the keyboard
// checks in the dark and the light theme, after a check run: the command's answer comes as its
// post, as the panels window sends it.
import { describePanelA11y } from '../../../web-common/panel-ui/src/a11y/panelA11y';
import { ANSWER } from './panel/answers';
import App from './panel/App.vue';

describePanelA11y('consent-check', App, {
  prepare: () => {
    document.querySelector<HTMLElement>('#run')?.click();
    const message = { type: 'checked', panel: 'consent-check', answer: ANSWER };
    window.dispatchEvent(new MessageEvent('message', { data: { type: 'event', message }, source: window }));
  },
});
