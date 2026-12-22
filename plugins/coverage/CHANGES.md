# Changes

## 0.3.0

- Fixed (RB-100-73): a late answer no longer shows the file asked for before, nor opens the
  detail again after it was closed.

## 0.2.0

- Changed (RB-100-47): the panel loads Vue, Nuxt UI and its styles from the app's shared
  panel runtime (`/_runtime/1/`) instead of bundling its own copy; it needs rBrowser 0.9.23
  (`min_app_version`).
- Fixed (RB-099-43): a check run that asks for another page (`checks_run`'s `url`) than the
  views show is skipped with reason `url` instead of filing the views' measurement under it.
- Changed (RB-110-19): sizes, shares and the lists of views and files in the panel follow the UI
  language (`ui.language`).
- Fixed (RB-094-10): a file at the page's origin with the default port written out
  (`https://a.test:443/app.js` on `https://a.test/`) is no third-party file.
- Text size (RB-090-39): the panel follows the shell's text size - Windows' *Accessibility >
  Text size* while `ui.followWindowsTextSize` is on -, live; its bundle is rebuilt with
  panel-ui's root font size from `ui.textScale`.
- Changed (RB-080-84): the panel is built on Nuxt UI (Vue, `panel/dist`) and reads at a glance:
  one row per file with one value - the bytes and share unused in every breakpoint that loads it,
  with a bar -, the largest lever first, a badge with the span when the breakpoints differ; the
  values per breakpoint open with the row; the views that could not be measured named once above
  the table; the type by content (a style sheet a dev server delivers as a script module is CSS);
  filter CSS/JS, search by address, the total below; the source in the detail coloured by the one
  highlighter with the unused parts marked.
- Changed (RB-080-98): a check run over one Firefox or WebKit view answers that the view's engine
  cannot be checked (`plugins.error.not_available` with `engine`), so the findings panel shows
  the view skipped for its engine instead of "Nothing found"; a run over every view leaves such
  views out as before.
- Changed (RB-080-62): the panel is laid out with the panel kit - icon buttons with tooltips
  (Start and Stop now say "measuring"), the status line with an icon, the files as a kit table,
  the file's detail as a card.

## 0.1.0

The first version (RB-080-07): unused CSS and JavaScript per breakpoint. CSS rule usage tracking
and V8's precise coverage run in every Chromium view at once - after a reload of every view
(page load: precise coverage before the reload, the rules the loaded page matches after it) or
from `start` to `stop` while the person interacts - and each file's used and unused units
(UTF-16, as DevTools counts them) are compared across the views. Findings for `checks_run` (from
the last measurement): `unused-file` (a file of at least `minBytes` with more than
`unusedPercent` unused in every view), `rule-partial` (a CSS rule only some breakpoints use, with
their names) and `function-unused` (a function no view ran, interaction runs only). A panel with
the table file x breakpoint, a detail with the rules, the marked source and the functions, and
the export into `.rbrowser/out/coverage/coverage.json` and `coverage.csv`. MCP `coverage_get`
(`mode: load|delta|last`), `coverage_start`, `coverage_stop`, `coverage_file`; commands
`plugin.coverage.run_load` (`Ctrl+Shift+Space K C`), `start` (`K I`), `stop` (`K X`), `export`
(`K J`). Settings in Checks > Coverage. Firefox and WebKit views are marked unavailable.
