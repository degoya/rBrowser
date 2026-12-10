// The consent check panel's test fixtures (RB-094-05): the English texts as the panels window sends
// them and an answer of `check` from the probe session of the acceptance page - a script of a
// second site and a cookie kept a year before consent, a pixel and a cookie more after "Reject
// all".
import { panelStrings } from '../../../../web-common/panel-ui/src/testing';

export const STRINGS = panelStrings('consent-check');

export * from './answers';
