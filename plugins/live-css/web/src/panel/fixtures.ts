// The Live CSS panel's draft as the tool `set` answers it (RB-094-04 panel tests, RB-090-08
// accessibility test): the workspace trusted, two blocks - one for every view, one for two
// breakpoints - and three breakpoints.
import type { DraftState } from './model';

export const MD_COPY = '@media (min-width: 768px) and (max-width: 1279px) {\n  body { outline: 3px solid red }\n}';

export const STATE: DraftState = {
  available: 'trusted',
  enabled: true,
  blocks: [
    { css: 'body { margin: 0 }', breakpoints: [], scope: 'all', media: null, copy: 'body { margin: 0 }' },
    {
      css: 'body { outline: 3px solid red }',
      breakpoints: ['md', 'xl'],
      scope: 'query',
      media: '(min-width: 768px) and (max-width: 1279px)',
      copy: MD_COPY,
    },
  ],
  breakpoints: [
    { id: 'mobile', label: 'Mobile', width: 375 },
    { id: 'md', label: 'MD', width: 768 },
    { id: 'lg', label: 'LG', width: 1280 },
  ],
  file: '.rbrowser/out/live-css/draft.css',
};
