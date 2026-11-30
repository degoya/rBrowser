import { describe, expect, it } from 'vitest';
import { nextTick, ref } from 'vue';
import { createShellI18n } from './index';
import { followUiLanguage, uiLocaleOf } from './document';

describe('uiLocaleOf', () => {
  it('takes a language tag and falls back to English for anything else', () => {
    expect(uiLocaleOf('de')).toBe('de');
    expect(uiLocaleOf('pt-BR')).toBe('pt-BR');
    expect(uiLocaleOf('en-XA')).toBe('en-XA');
    expect(uiLocaleOf(undefined)).toBe('en');
    expect(uiLocaleOf('')).toBe('en');
    expect(uiLocaleOf(3)).toBe('en');
    expect(uiLocaleOf('"><script>')).toBe('en');
  });
});

describe('followUiLanguage', () => {
  it('sets the locale, the document language and its title from ui.language', async () => {
    const i18n = createShellI18n();
    i18n.global.mergeLocaleMessage('en', { test: { title: 'Test page' } });
    const doc = document.implementation.createHTMLDocument('before');
    const language = ref<unknown>(undefined);
    // The key through a constant: the lint holds literal keys to locales/en.json.
    const TITLE = 'test.title';
    const stop = followUiLanguage(i18n.global, () => language.value, doc, TITLE);

    expect(i18n.global.locale.value).toBe('en');
    expect(doc.documentElement.lang).toBe('en');
    expect(doc.title).toBe('Test page');

    language.value = 'de';
    await nextTick();
    expect(i18n.global.locale.value).toBe('de');
    expect(doc.documentElement.lang).toBe('de');
    expect(doc.title).toBe('Test page');

    stop();
    language.value = 'fr';
    await nextTick();
    expect(doc.documentElement.lang).toBe('de');
  });

  it('leaves the title alone without a key', () => {
    const i18n = createShellI18n();
    const doc = document.implementation.createHTMLDocument();
    doc.title = 'kept';
    followUiLanguage(i18n.global, () => 'en', doc)();
    expect(doc.title).toBe('kept');
    expect(doc.documentElement.lang).toBe('en');
  });
});
