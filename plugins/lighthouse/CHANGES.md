# Changes

## Unreleased

## 0.2.0

- Changed (RB-100-47): the panel loads Vue, Nuxt UI and its styles from the app's shared
  panel runtime (`/_runtime/1/`) instead of bundling its own copy; it needs rBrowser 0.9.23
  (`min_app_version`).
- Fixed (RB-090-08): the report button's name holds its visible label: "Open report for
  <breakpoint>" (it was "Open the report of", which a speech user saying "Open report" missed).
- Changed (RB-100-27): the rules table is Lighthouse 13.7.0's (the sidecar measures with 13.7.0 and
  puppeteer-core 26.0.0); its 155 audits are unchanged.
- Fixed (RB-100-10): `check.run` saves its measurement as a run like the command `run` (reports,
  `run.json`, `latest.json`), so the history, the comparison, the retention and the Lighthouse
  bar under the views see the checks' measurements; a checks job's run id names its view
  (`YYYYMMDD-HHMMSS-v<view>`), so views measured at once never share a folder (the `reports`
  tool's `run` and `runs` take it). The findings stay the checks' to report. A page Lighthouse
  could not load (`runtimeError`) ends the check with `errors.page_not_loaded` (Lighthouse's
  code and the `net::` error or status) or `errors.sign_in_required` (`net::ERR_INVALID_AUTH_CREDENTIALS`
  or 401) instead of 0 findings; the saved run keeps its `runtimeError`. A breakpoint without a
  pixel ratio (the view's 0) is measured at 1, no longer at 0.1. Measuring and saving is one
  module, `measure`, for the command and the checks.
- Changed (RB-099-44): the manifest declares `follows_url = true` - the plugin checks the page
  `checks_run`'s `url` names, so the host, which now skips a check plugin without it for a page
  other than its view's, still runs it.
- Changed (RB-110-19): the running line with runs waiting is one sentence
  (`panel.running_queued` replaces `panel.queued`); a sidecar failure without a text is said
  by its reason, never its code; the measured breakpoints are listed in the UI language; a
  score tile's title and name are whole sentences (`panel.scoreDelta`, `panel.tileName`); the
  compared metrics follow the UI language, not English.
- Added (RB-099-10): a run over the views the grid shows or chosen breakpoints - the panel's
  scope pick list (remembered as the summary's `scope`), the command `run_visible`
  (`Ctrl+Shift+Space K 4`, manifest `scope = "visible"`) and `lighthouse_run`'s `target`
  `"visible"` or a list; the host resolves `$scope` into `breakpoints`. `status` names the
  breakpoints the views show; a chosen breakpoint no view shows is skipped as `not_found`.
- Fixed (RB-094-10): the page of a run is checked as the app checks a web page - `http(s)`
  with a host, nothing trimmed: `url` with a space in front or `https://` alone is refused.
- The image audits `image-delivery-insight`, `image-size-responsive` and `lcp-discovery-insight`
  share their findings' ids with the responsive-images plugin, so the same image problem is one
  finding with both as sources (RB-093-02).
- Text size (RB-090-39): the panel follows the shell's text size - Windows' *Accessibility >
  Text size* while `ui.followWindowsTextSize` is on -, live; its bundle is rebuilt with
  panel-ui's root font size from `ui.textScale`.
- Added (RB-091-02): the tool `reports` (MCP `lighthouse_reports`: `list`, `open`, `compare`),
  the commands `open_report` (`Ctrl+Shift+Space K R`) and `delete_run`
  (`Ctrl+Shift+Space K D`), the settings `reportWindow` and `keepRuns` (protected, 0 = keep every run, the default); each report opens in
  rBrowser's report window, the panel lists the runs with a delete that asks first and compares
  two runs of a breakpoint by scores and metrics; a run's summary carries its metrics.
- Fixed (RB-090-23): a score tile is a group named by its category, score, rating and change.
- Changed (RB-080-98): a check run over one Firefox or WebKit view answers that the view's engine
  cannot be checked (`plugins.error.not_available` with `engine`), so the findings panel shows
  the view skipped for its engine instead of "Nothing found"; a run over every view leaves such
  views out as before.
- Changed (RB-080-83): the panel is built on Nuxt UI - the cards, tiles, badges and notes are
  Nuxt UI's; the measured page opens in the browser from the panel (`open_link`); the findings
  count is plural-aware.
- Changed (RB-080-62): the panel is laid out with the panel kit - a card per breakpoint with
  its scores as tiles coloured by their rating, the change since the last run as an arrow, Run
  and Cancel in the header, the reports with a file icon.
- Fixed (RB-080-58): an installed Google Chrome or Microsoft Edge in the machine-wide program
  folders is found again; the browser can be named in Settings > Engines > Node runtime >
  Lighthouse browser (`engines.lighthouseBrowserPath`), and `errors.no_browser` says so.

## 0.1.0

The first version (RB-060-07): Lighthouse (13.6.0, in the Node sidecar) for every Chromium
breakpoint with its own emulation - size, device pixel ratio, mobile from the breakpoint's
`mobile` or `touch` (else a width below 768 px), its user agent - one breakpoint after another in
a headless browser of the sidecar's own, so the views never navigate. The HTML and JSON reports
and a summary go to `.rbrowser/out/lighthouse/<run>/`, `latest.json` keeps the newest summary
with the previous run's scores. Failed audits become findings (one rule per audit,
`lighthouse.<audit-id>`), merged across the breakpoints by element. Firefox and WebKit
breakpoints are skipped with the reason. Categories from the project's
`checks.lighthouse.categories`, throttling from `lighthouse.throttling`; the MCP tools
`lighthouse_run`, `lighthouse_status`, `lighthouse_cancel`, the command `Ctrl+Shift+Space K L`
and a panel with the score table.
