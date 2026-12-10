// The security header panel's test fixtures (RB-093-03): the English texts as the panels window
// sends them and an answer of `compare` with two environments read, one that failed and a cookie
// row.
import { panelStrings } from '../../../../web-common/panel-ui/src/testing';

export const STRINGS: Record<string, string> = {
  ...panelStrings('security-headers'),
  'plugins.error.http_failed': 'The request failed: {reason}',
};

export * from './answers';
