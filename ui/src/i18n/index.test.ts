import { describe, expect, it } from 'vitest';
import { createShellI18n, setShellLocale } from './index';
import { takePluginTexts } from './pluginTexts';

describe('the shell i18n', () => {
  it('finds the toolbar texts in the catalogue or the job part', () => {
    const { t, te } = createShellI18n().global;
    expect(te('shell.toolbar.back')).toBe(true);
    expect(t('shell.toolbar.reload')).toBe('Reload all views');
    expect(t('shell.error.request_failed', { code: 501, message: 'later' })).toBe(
      'The core refused the request: later',
    );
  });

  // RB-110-19: the layout tests run the shell under en-XA.
  it('shows the pseudo-locale when its locale is en-XA, then English again', () => {
    const { global } = createShellI18n();
    setShellLocale(global, 'en-XA');
    expect(global.t('shell.toolbar.reload')).toBe('[Rélóád áll víéws~~~~~]');
    global.mergeLocaleMessage('en', { test: { later: 'Later' } });
    setShellLocale(global, 'en');
    expect(global.t('shell.toolbar.reload')).toBe('Reload all views');
    setShellLocale(global, 'de');
    expect(global.t('shell.toolbar.reload')).toBe('Reload all views');
  });

  it('gives the pseudo-locale the plugin texts that arrive after it', () => {
    // The key through a constant: the lint holds literal keys to locales/en.json.
    const DEMO = 'plugin.demo.title';
    const { global } = createShellI18n();
    setShellLocale(global, 'en-XA');
    takePluginTexts({ type: 'commands', leader: 'Ctrl+Shift+Space', commands: [], texts: { [DEMO]: 'Demo' } });
    expect(global.t(DEMO)).toBe('[Démó]');
  });
});
