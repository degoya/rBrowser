// The UI language at run time (RB-110-19): `ui.language` sets vue-i18n's locale - so plurals,
// numbers and dates follow it (`format.ts`, `intl.ts`) - and the page's `<html lang>` and
// `<title>`, which the HTML entry only starts with. A language without a catalogue shows the
// English texts (vue-i18n's fallback) with its own number and date formats.

import { watchEffect } from 'vue';
import { setShellLocale, type ShellLocale } from './index';

/** What `followUiLanguage` needs of vue-i18n's global composer. */
export interface LocaleHolder extends ShellLocale {
  t: (key: string) => string;
}

/** A BCP 47 tag of letters and digits (`de`, `pt-BR`, `en-XA`). */
const TAG = /^[A-Za-z]{2,3}(?:-[A-Za-z0-9]{2,8})*$/;

/** The locale for the setting's value: a language tag, else English. */
export function uiLocaleOf(value: unknown): string {
  return typeof value === 'string' && TAG.test(value) ? value : 'en';
}

/**
 * Keeps `i18n`'s locale, `doc`'s `lang` and - with `titleKey` - its title on the value
 * `language` reads (`ui.language` of the shell's settings); the function it answers stops that.
 */
export function followUiLanguage(
  i18n: LocaleHolder,
  language: () => unknown,
  doc: Document,
  titleKey?: string,
): () => void {
  return watchEffect(() => {
    const locale = uiLocaleOf(language());
    setShellLocale(i18n, locale);
    doc.documentElement.lang = locale;
    if (titleKey !== undefined) {
      doc.title = i18n.t(titleKey);
    }
  });
}
