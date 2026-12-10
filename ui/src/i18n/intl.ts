// Numbers, sizes, durations, dates, lists and plural categories in the UI language (RB-110-19):
// the formatters are the panel runtime's (`panel-ui/src/intlCore.ts`, one implementation for the
// shell and every panel, RB-100-45); the shell binds them to the locale vue-i18n holds. A
// component takes `useLocaleFormat()`; code outside one passes the locale. The core writes numbers
// alike (`rb_i18n::format_number`); `locales/tests/format-cases.json` holds both.

import { useI18n } from 'vue-i18n';
import { formatDate, formatDecimal, formatList, formatNumber, type ListType } from '../../../plugins/web-common/panel-ui/src/intlCore';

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
} from '../../../plugins/web-common/panel-ui/src/intlCore';

/** The formatters above bound to the UI language of the component's vue-i18n. */
export function useLocaleFormat() {
  const { locale } = useI18n();
  return {
    locale,
    number: (value: number, options?: Intl.NumberFormatOptions) => formatNumber(value, locale.value, options),
    decimal: (value: number, decimals: number) => formatDecimal(value, decimals, locale.value),
    date: (value: Date | number, options?: Intl.DateTimeFormatOptions) => formatDate(value, locale.value, options),
    list: (items: readonly string[], type?: ListType) => formatList(items, locale.value, type),
  };
}
