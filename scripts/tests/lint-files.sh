#!/usr/bin/env bash
#
# scripts/lib/lint-files.sh (RB-100-34), the files the preflight's lints read: the shell scripts
# of bash -n and shellcheck, and the 500-line rule, both over tests/e2e/ too and never into a
# node_modules/. A scratch tree with a long source under tests/e2e/ turns the rule red; the rule
# counts in one wc pass as wc -l does (RB-100-49).
#
# Pure bash, a second.
#
#   scripts/tests/lint-files.sh
# shellcheck disable=SC2016  # single-quoted on purpose: a child bash evaluates them
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT
# shellcheck source=lib/expect.sh
source "$ROOT/scripts/tests/lib/expect.sh"

# Runs snippet $1 in tree $2 in a bash that sourced the library.
in_tree() {
    run_status env RB_ROOT="$ROOT" bash -c \
        'set -euo pipefail; source "$RB_ROOT/scripts/lib/lint-files.sh"; cd "$1"; '"$1" _ "$2"
}
lines() { seq 1 "$1" | sed 's/^/x/'; }

TREE="$SCRATCH/tree"
mkdir -p "$TREE/scripts" "$TREE/tests/e2e/recorder" "$TREE/tests/e2e/node_modules/pkg"
printf '#!/usr/bin/env bash\n' > "$TREE/scripts/a.sh"
printf '#!/usr/bin/env bash\n' > "$TREE/tests/e2e/recorder/run.sh"
printf '#!/bin/sh\n' > "$TREE/tests/e2e/node_modules/pkg/install.sh"
lines 600 > "$TREE/tests/e2e/node_modules/pkg/big.js"
lines 500 > "$TREE/tests/e2e/run.ts"

in_tree 'rb_shell_scripts | tr "\0" "\n" | sort' "$TREE"
expect "the shell scripts include tests/e2e/, never its node_modules/" \
    "scripts/a.sh"$'\n'"tests/e2e/recorder/run.sh" "$output"

in_tree 'rb_file_length 500' "$TREE"
expect_status "500 lines under tests/e2e/ keep the rule green" 0

lines 501 > "$TREE/tests/e2e/run.ts"
in_tree 'rb_file_length 500' "$TREE"
expect_status "501 lines under tests/e2e/ turn it red" 1
expect_output "naming the file" "tests/e2e/run.ts: 501 lines (limit 500; split it)"
expect_true "and not a dependency under node_modules/" '[[ $output != *node_modules* ]]'

# One wc over every file (RB-100-49): it counts as `wc -l` and file_length.rs count, its total
# is no file, and a name with a space is named whole.
TREE2="$SCRATCH/tree2"
mkdir -p "$TREE2/crates/a/src" "$TREE2/ui/src/with space"
lines 300 > "$TREE2/crates/a/src/one.rs"
lines 300 > "$TREE2/crates/a/src/two.rs"
{ lines 500; printf 'no newline'; } > "$TREE2/ui/src/with space/last.ts"
in_tree 'rb_file_length 500' "$TREE2"
expect_status "two files whose sum is over the limit, and 500 lines and an unterminated one, are green" 0
expect "and nothing is named" "" "$output"
lines 501 > "$TREE2/ui/src/with space/big.vue"
lines 700 > "$TREE2/crates/a/src/two.rs"
in_tree 'rb_file_length 500' "$TREE2"
expect_status "two files over the limit turn it red" 1
expect "each named once, with its count, the total never" \
    "crates/a/src/two.rs: 700 lines (limit 500; split it)"$'\n'"ui/src/with space/big.vue: 501 lines (limit 500; split it)" \
    "$(sort <<< "$output")"
if [[ "$(id -u)" -ne 0 ]]; then
    lines 10 > "$TREE2/crates/a/src/locked.rs"
    rm "$TREE2/crates/a/src/two.rs" "$TREE2/ui/src/with space/big.vue"
    chmod 000 "$TREE2/crates/a/src/locked.rs"
    in_tree 'rb_file_length 500' "$TREE2"
    chmod 644 "$TREE2/crates/a/src/locked.rs"
    expect_status "a file that cannot be read is red, never 0 lines" 1
fi

in_tree 'rb_shell_scripts | tr "\0" "\n"' "$ROOT"
expect_output "in this tree bash -n and shellcheck read the recorder's run.sh" \
    "tests/e2e/recorder/run.sh"

finish_tests "lint-files.sh"
