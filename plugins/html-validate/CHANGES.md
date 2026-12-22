# Changes

## 0.4.0

- Changed: html-validate 11.30.0 (bundled; RB-100-31): its new rule `valid-table-headers` (`headers`
  attributes of table cells that refer to header cells) is on.

## 0.3.0

- Changed: html-validate 11.28.0 (bundled): its new rule `area-coords` (image map coordinates that match their shape) is on.

## 0.2.0

- Changed: html-validate 11.27.0 (bundled; RB-100-30): an `<option>` in a `<datalist>` takes no markup, and a `<button>` with `command` or `commandfor` takes no form attributes.
- Changed (RB-099-44): the manifest declares `follows_url = true` - the plugin checks the page
  `checks_run`'s `url` names, so the host, which now skips a check plugin without it for a page
  other than its view's, still runs it.
- Fixed (RB-099-42): a checks run with `url` (`checks_run`) that names another page than the
  view's validates that page - its source as served, fetched through the new capability `http`
  (one `GET` per hop, redirects followed, never from a public site into this machine; the host
  signs an environment's origin in with its Basic auth), validated in the view's isolated world as
  the raw source whatever `html-validate.source` says, its findings named by that address. A page
  it cannot read - `http` refused, an address the host refuses, a sign-in still asked for, an
  error status, no HTML, beyond 1 MiB, no view to validate in - skips the job with the reason
  (`errors.url_*`), never validates the view's own page in its place. Only a run that asked for
  a page (`CheckContext::asked_url`) fetches; the page is compared with the view's as a URL (case,
  an empty path, `.` segments), so the view's own page written another way is read from the view.
- Fixed (RB-099-06): a view without its source as served says why in plain words - a sign-in
  request (HTTP 401 or 407; the environment's Basic auth helps), a page still loading, or a
  document the browser did not keep (reload, Collect network requests from the start, or the
  rendered DOM); any other reason keeps the browser's words. Read from the page's navigation
  status and ready state in the isolated world; a sign-in answer's body is never validated in the
  page's place.
- Added (RB-099-06): when the browser did not keep the document, the body the view's own network
  log holds (`Network.getResponseBody` of the document's request, its `loaderId`) is validated -
  from the view's memory, never a second request. New CDP domain `Network` (only that method).
- Changed: html-validate 11.21.1 (bundled).
- Fixed (RB-094-13): a view without its source names the browser's reason, not only the
  host's code.
- Added (RB-094-06): the rendered DOM as a second source - `html-validate.source` (`raw`, the
  default, or `rendered`) and the argument `source` of `html_validate`. The DOM is serialized in
  the view's isolated world (doctype and document element, at most 1 MiB); its findings name the
  element by selector, as the lines of a serialization mean nothing.
- Added (RB-094-06): the project's rule file `.rbrowser/htmlvalidate.json`, applied only in a
  trusted workspace: the levels (`off`, `warn`, `error`, 0 to 2) and options of the plugin's
  html-validate rules, over `html-validate.disabledRules`. Only `rules` is read - a file naming
  plugins, presets (`extends`), elements or transformers, which can load code, is refused, as is
  a rule the plugin does not offer; at most 64 KiB, 128 rules, plain options. The answer of
  `html_validate` says whether it was applied (`projectRules`). New capability `project-read`.
- Added (RB-094-06): `no-unknown-attributes`, off by default - html-validate 11.18.0 misses valid
  attributes (`loading` on `<iframe>`, `viewBox` on `<svg>`) - for a project to switch on.
- Added (RB-094-06): every message with a line names its element's selector - a Nu message, a
  stray end tag - read with html-validate's parser, so the findings panel highlights it in the
  view.

## 0.1.0

The first version (RB-090-97): the page source as the view loaded it (`Page.getResourceContent`
of the main frame, at most 1 MiB) validated like the W3C validator does - the markup, not the
rendered DOM. Offline by default: html-validate 11.18.0 (MIT, bundled) runs in the view's
isolated world with the `html-validate:standard` rules plus `missing-doctype` and
`no-missing-references`. With `html-validate.engine` = `nu` the source goes to the Nu HTML
Checker at `html-validate.nuAddress` (a user setting, empty by default) and its errors,
warnings and information messages become the rules `nu-error`, `nu-warning`, `nu-info`; a
failure of that address fails the run with its reason. Each message is a finding with rule,
line, column, the source line and the views it was found in. Settings under Checks > HTML
validation (engine, Nu address, rules off, lowest severity), the MCP tool `html_validate` and
the command `Ctrl+Shift+Space K V`.
