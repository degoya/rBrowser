#!/usr/bin/env bash
#
# Writes the wiki's settings reference, reference/settings.md: every settings key, category by
# category and section by section in the settings window's order, with its label, values,
# default, scopes and notes (local only, protected from MCP, the plugin it comes from) and its
# deep link. Generated, never kept by hand; the rules and the sources are those of the settings
# lint (scripts/check-settings.sh). It compiles nothing, so --check runs in
# scripts/check.sh --preflight.
#
# The wiki is RB_WIKI, else the checkout beside the main repository (../rbrowser.wiki, found
# from a worktree too). --check exits 1 when the page is stale, and passes without a wiki or
# without the page (nothing generated yet); exit 2 when the data does not read or the lint finds
# a problem.
#
# Usage:
#   scripts/settings-reference.sh [<root>]            # rewrite the page
#   scripts/settings-reference.sh --check [<root>]    # is the page current?
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=lib/wiki.sh
source "$ROOT/scripts/lib/wiki.sh"
rb_wiki_reference "$ROOT" settings_reference.py settings-reference.sh "$@"
