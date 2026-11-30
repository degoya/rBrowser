// vue-i18n over the shared English catalogue (`messages.ts`). Phase 1 ships `en` only (RB-010-14
// adds the language setting and the lint); every visible string goes through `t()` with a key.
// Every page loads the shared half of `locales/en.json`; the pages window adds its own half
// (`pages.ts`, the split in `split.ts`, RB-099-20).

import { createI18n } from 'vue-i18n';
import catalogue from 'virtual:rb-catalogue/shell';
import { PSEUDO_LOCALE, shellMessageCompiler } from './format';
import { mergeCatalogues, type Catalogue } from './messages';
import { attachPluginTexts } from './pluginTexts';

const parts: Record<string, unknown> = import.meta.glob('@locales/parts/*.json', {
  eager: true,
  import: 'default',
});

/** The shared catalogue over the wave parts, with `extra` halves of the catalogue (`pages.ts`). */
export function shellMessages(extra: readonly unknown[] = []): Catalogue {
  return mergeCatalogues(catalogue, [...Object.values(parts), ...extra]);
}

export function createShellI18n(extra: readonly unknown[] = []) {
  const i18n = createI18n({
    legacy: false,
    locale: 'en',
    fallbackLocale: 'en',
    // A missing key shows as itself; the key lint (check-i18n.sh) is the guard (docs/i18n.md).
    missingWarn: false,
    fallbackWarn: false,
    messages: { en: shellMessages(extra) },
    // rBrowser's message format (`format.ts`, docs/i18n.md), not vue-i18n's own syntax.
    messageCompiler: shellMessageCompiler,
  });
  // The plugins' texts the core sends join this catalogue (RB-080-82), and the pseudo-locale's
  // copy of it once there is one. The catalogue types the locale as `en`; that copy is made at
  // run time.
  const merge = i18n.global.mergeLocaleMessage as (locale: string, messages: Record<string, unknown>) => void;
  const locales = (): readonly string[] => i18n.global.availableLocales;
  attachPluginTexts((messages) => {
    merge('en', messages);
    if (locales().includes(PSEUDO_LOCALE)) {
      merge(PSEUDO_LOCALE, messages);
    }
  });
  return i18n;
}

/** What `setShellLocale` needs of vue-i18n's global composer. */
export interface ShellLocale {
  locale: { value: string };
  availableLocales: readonly string[];
  getLocaleMessage: (locale: string) => object;
  setLocaleMessage: (locale: string, messages: never) => void;
}

/**
 * Switches the shell to `locale` (the UI language, RB-110-19). A language without a catalogue
 * shows English through vue-i18n's fallback; the pseudo-locale `en-XA` gets a copy of the English
 * catalogue first, as vue-i18n formats a fallback text in the fallback's locale and the
 * pseudo-localization would not apply.
 */
export function setShellLocale(global: ShellLocale, locale: string): void {
  if (locale === PSEUDO_LOCALE && !global.availableLocales.includes(PSEUDO_LOCALE)) {
    global.setLocaleMessage(PSEUDO_LOCALE, global.getLocaleMessage('en') as never);
  }
  global.locale.value = locale;
}
