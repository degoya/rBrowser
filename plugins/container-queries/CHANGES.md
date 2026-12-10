# Changes

## 0.3.0

- Changed (RB-090-37): the page script's start request answers `$pages`, so rBrowser keeps the
  page script out of every view while no view shows the container overlay; switching it on posts
  to the views, which brings the script back. Behaviour after the switch is unchanged.

## 0.2.0

- Changed (RB-100-47): the panel loads Vue, Nuxt UI and its styles from the app's shared
  panel runtime (`/_runtime/1/`) instead of bundling its own copy; it needs rBrowser 0.9.23
  (`min_app_version`).
- Changed (RB-110-19): a container's switch between two views is one sentence
  (`panel.switch_gains`, `panel.switch_loses`, `panel.switch_both` replace `panel.switch`,
  `panel.gains`, `panel.loses`); the lists of conditions and bounds follow the UI language.
- Changed (RB-094-10): a container's `path` (`containers_analyze`, `containers_resize`, the
  panel) is the element path every check plugin shares (`web-common/src/element-path.ts`,
  `html > body > main > article`) instead of its id or the child positions; `containers_resize`
  still takes any selector, `#hero` included.

## 0.1.0

The first release (RB-094-01): the container overlay in every view - each element with a size
`container-type` framed with its `container-name`, its inline and block size and the
`@container` conditions that match now, a handle that drags its width inline (a double click
resets it) - the commands `plugin.container_queries.overlay` (`Ctrl+Shift+Space O U`) and
`plugin.container_queries.analyze` (`Ctrl+Shift+Space B C`), the MCP tools
`containers_overlay`, `containers_analyze` and `containers_resize`, the panel with every
condition and its bounds and each container per view with the next bound below and above, the
breakpoints that switch it and its reset, and the settings `container-queries.overlay.labels`
and `container-queries.overlay.color` under DevTools & Debugging > Container queries.
