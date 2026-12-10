# Changes

## Unreleased

## 0.1.1

- Fixed (RB-099-43): a checks run with `url` (`checks_run`) that names another page than the
  view's is skipped with the reason `url` (`plugins.error.url_view_only`), never compares the
  view's own page and files it under the page asked for.

## 0.1.0

The first version (RB-050-04): the comparisons of the core's `visual.compare` as findings - a
view that differs from its baseline (with its share in percent, the areas and the diff image),
a size mismatch, a missing baseline, a view that could not be compared, and a comparison made
unreliable by another DPI, engine or engine version, viewport or full-page setting (an error
with `visual.failOnMetaMismatch`); machine and operating system are recorded, not compared.
