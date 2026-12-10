// Numbers, sizes, durations, dates and lists in a panel's UI language (RB-110-19): the formatters
// of intlCore.ts (one implementation with the shell's, RB-100-45) and the same bound to the
// language the panel's `settings` message carries as `ui.language`. A component takes
// `useLocaleFormat()` (mount.ts); code outside one passes the locale.

import { computed, type ComputedRef, type Ref } from 'vue';
import { languageOf } from './document';
import { formatDate, formatDecimal, formatList, formatNumber, type ListType } from './intlCore';

export {
  formatBytes,
  formatDate,
  formatDecimal,
  formatList,
  formatMillis,
  formatNumber,
  intlLocale,
  type ListType,
  pluralRules,
  PSEUDO_LOCALE,
} from './intlCore';

/** The formatters above bound to one language. */
export interface LocaleFormat {
  /** The panel's UI language (`ui.language`, `en` without one). */
  locale: ComputedRef<string>;
  number: (value: number, options?: Intl.NumberFormatOptions) => string;
  decimal: (value: number, decimals: number) => string;
  date: (value: Date | number, options?: Intl.DateTimeFormatOptions) => string;
  list: (items: readonly string[], type?: ListType) => string;
}

/** The formatters bound to `ui.language` of `settings` (a panel's `settings` ref), following it
 * when the language changes. */
export function localeFormat(settings: Ref<Record<string, unknown>>): LocaleFormat {
  const locale = computed(() => languageOf(settings.value));
  return {
    locale,
    number: (value, options) => formatNumber(value, locale.value, options),
    decimal: (value, decimals) => formatDecimal(value, decimals, locale.value),
    date: (value, options) => formatDate(value, locale.value, options),
    list: (items, type) => formatList(items, locale.value, type),
  };
}
