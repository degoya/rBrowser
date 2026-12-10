// The selectors a finding carries: the short one for people and the highlight
// (web-common/src/selector.ts, RB-100-55), and the full path from the root (the findings' shared
// form), which the finding's stable id is made of - the same element at every width.

export { cssPath, MAX_SELECTOR_CHARS } from '../../../web-common/src/selector';

/** The element's path from the root, the findings' shared form (web-common/src/element-path.ts):
 *  `html > body > main > div:nth-of-type(2)`, the same in every plugin. */
export { elementPath as fullPath } from '../../../web-common/src/element-path';
