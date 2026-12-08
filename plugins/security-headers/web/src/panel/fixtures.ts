// The security header panel's test fixtures (RB-093-03): the English texts by full key and an
// answer of `compare` with two environments read, one that failed and a cookie row.
import en from '../../../locales/en.json';

function flatten(value: unknown, prefix = ''): Record<string, string> {
  if (typeof value === 'string') return { [prefix]: value };
  return Object.entries(value as Record<string, unknown>).reduce<Record<string, string>>(
    (all, [key, child]) => ({ ...all, ...flatten(child, prefix ? `${prefix}.${key}` : key) }),
    {},
  );
}
export const STRINGS: Record<string, string> = {
  ...flatten(en),
  'plugins.error.http_failed': 'The request failed: {reason}',
};

export * from './answers';
