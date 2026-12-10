# shellcheck shell=bash
#
# Where the wiki is, for the scripts that write or export it (RB-100-54): the generated
# references (scripts/settings-reference.sh, keyboard-reference.sh, mcp-reference.sh),
# scripts/export-wiki.sh and scripts/export-public-wiki.sh.
#
#   source "$ROOT/scripts/lib/wiki.sh"
#   wiki="$(rb_wiki_dir "$ROOT")"     # RB_WIKI, else rbrowser.wiki beside the main checkout
#   rb_wiki_reference "$ROOT" settings_reference.py settings-reference.sh "$@"
#
# Tests: scripts/tests/wiki.sh.

# RB_WIKI when it is set, else the checkout rbrowser.wiki beside the main repository of checkout
# $1 - found from a worktree too: the parent of the common git directory. Without git (an export
# without .git) the folder beside $1.
rb_wiki_dir() {
    local root="$1" common
    if [[ -n "${RB_WIKI:-}" ]]; then
        printf '%s\n' "$RB_WIKI"
        return 0
    fi
    common="$(git -C "$root" rev-parse --path-format=absolute --git-common-dir 2> /dev/null || echo "$root/.git")"
    printf '%s\n' "$(dirname "$(dirname "$common")")/rbrowser.wiki"
}

# The body of a generated reference: `scripts/<name> [--check] [<root>]` runs the generator
# scripts/lib/<generator> of checkout $1 for <root> (default $1) against the wiki. Replaces the
# shell (exec); a usage error exits 2.
rb_wiki_reference() {
    local root="$1" generator="$2" name="$3" wiki
    shift 3
    local check=()
    if [[ "${1:-}" == --check ]]; then
        check=(--check)
        shift
    fi
    [[ $# -le 1 ]] || { echo "usage: scripts/$name [--check] [<root>]" >&2; exit 2; }
    wiki="$(rb_wiki_dir "$root")"
    exec python3 -I "$root/scripts/lib/$generator" "${1:-$root}" "$wiki" "${check[@]}"
}
