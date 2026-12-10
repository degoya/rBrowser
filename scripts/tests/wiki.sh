#!/usr/bin/env bash
#
# scripts/lib/wiki.sh (RB-100-54): where the wiki is - RB_WIKI, else rbrowser.wiki beside the
# main checkout, from a worktree too, and beside the folder without git - and the body of the
# generated references: the usage error, and the generator called with the checkout, the wiki and
# --check. The generator is a stand-in that prints its arguments.
#
# Compiles nothing: check.sh --preflight runs it.
#
#   scripts/tests/wiki.sh
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT

# shellcheck source=lib/expect.sh
source "$ROOT/scripts/tests/lib/expect.sh"

export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.invalid
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.invalid
unset RB_WIKI

# Runs rb_wiki_dir of the library for checkout $1.
wiki_dir() {
    bash -c 'source "$1/scripts/lib/wiki.sh" && rb_wiki_dir "$2"' _ "$ROOT" "$1"
}

main="$SCRATCH/projects/repo"
mkdir -p "$main"
git -C "$main" init -q -b main
git -C "$main" commit -q --allow-empty -m tree
expect "beside the main checkout" "$SCRATCH/projects/rbrowser.wiki" "$(wiki_dir "$main")"

git -C "$main" worktree add -q -b feature "$SCRATCH/worktrees/feature"
expect "from a worktree, beside the main checkout" "$SCRATCH/projects/rbrowser.wiki" \
    "$(wiki_dir "$SCRATCH/worktrees/feature")"

plain="$SCRATCH/export/tree"
mkdir -p "$plain"
expect "without git, beside the folder" "$SCRATCH/export/rbrowser.wiki" \
    "$(GIT_CEILING_DIRECTORIES="$SCRATCH" wiki_dir "$plain")"

expect "RB_WIKI wins" "$SCRATCH/elsewhere" "$(RB_WIKI="$SCRATCH/elsewhere" wiki_dir "$main")"

# A checkout with a stand-in generator: scripts/lib/fake_reference.py prints its arguments.
tree="$SCRATCH/tree"
mkdir -p "$tree/scripts/lib"
printf '%s\n' 'import sys' 'print("generator:", " ".join(sys.argv[1:]))' > "$tree/scripts/lib/fake_reference.py"
reference() {
    bash -c 'source "$1/scripts/lib/wiki.sh" && shift && rb_wiki_reference "$@"' \
        _ "$ROOT" "$tree" fake_reference.py fake-reference.sh "$@"
}

RB_WIKI="$SCRATCH/wiki" run_status reference
expect_status "the page is written" 0
expect_output "for the checkout itself, into the wiki" "generator: $tree $SCRATCH/wiki"

RB_WIKI="$SCRATCH/wiki" run_status reference --check "$SCRATCH/other"
expect_status "--check runs" 0
expect_output "the root and --check reach the generator" "generator: $SCRATCH/other $SCRATCH/wiki --check"

run_status reference --check a b
expect_status "two roots are a usage error" 2
expect_output "the usage names the script" "usage: scripts/fake-reference.sh [--check] [<root>]"

finish_tests "wiki"
