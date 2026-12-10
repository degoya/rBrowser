# shellcheck shell=bash
#
# The files the lints of scripts/check.sh --preflight read, from the checkout root: the shell
# scripts (bash -n, shellcheck) and the sources of the 500-line rule - the same rule as
# crates/rbrowser/tests/repo_lints/file_length.rs, whose lists are empty: Rust sources and
# scripts, the TypeScript and Vue sources of the front ends, the plugins and the SDK (a wave
# agent who compiles nothing still sees a long plugin file) and the end-to-end harness tests/e2e/
# (RB-100-34). Build output and node_modules/ are never read; the spikes are throw-away.
#
#   source "$ROOT/scripts/lib/lint-files.sh"
#   rb_shell_scripts          # every shell script of the repository, NUL-separated
#   rb_file_length <limit>    # each source over <limit> lines named; 1 when there is one
#
# Tests: scripts/tests/lint-files.sh.

rb_shell_scripts() {
    find scripts .claude/hooks tests/e2e -name node_modules -prune -o -type f -name '*.sh' \
        -print0 2> /dev/null
}

# One `wc -l` over all of them through xargs, not one per file (RB-100-49): lines counted as
# file_length.rs counts them, newlines. wc's `total` lines (LC_ALL=C, never translated) are no
# file - every covered name ends in its extension. A file wc cannot read is red, never 0 lines.
rb_file_length() {
    local limit="$1" counts status=0
    # find's own status is no verdict: a folder this checkout lacks is not an error.
    counts="$( {
        find crates plugins sdk scripts .claude/hooks ui agent sidecar tests/e2e \
            \( -name target -o -name node_modules -o -name dist \) -prune -o -type f \
            \( -name '*.rs' -o -name '*.sh' -o -name '*.py' -o -name '*.ts' -o -name '*.mts' \
            -o -name '*.js' -o -name '*.mjs' -o -name '*.vue' \) -print0 2> /dev/null || true
    } | LC_ALL=C xargs -0 -r wc -l)" || status=1
    awk -v limit="$limit" '
        { count = $1; name = $0; sub(/^ *[0-9]+ /, "", name) }
        name != "total" && count > limit { print name ": " count " lines (limit " limit "; split it)"; red = 1 }
        END { exit red }' <<< "$counts" || status=1
    return "$status"
}
