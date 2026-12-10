#!/usr/bin/env bash
#
# scripts/lib/package-frame.sh (RB-100-54), the frame of the three package scripts: the common
# options and their errors, the build time from the commit (SOURCE_DATE_EPOCH, exported), the
# bundled plugins, the front ends' check, the texts beside the program, VERSION.txt, and the
# tarball - the same bytes from two stages written at other times and in another order, owners
# and modes normalised, a link kept, a portable marker refused.
#
# Compiles nothing: check.sh --preflight runs it.
#
#   scripts/tests/package-frame.sh
# shellcheck disable=SC2016  # single-quoted on purpose: the snippets and expect_true evaluate them
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT

# shellcheck source=lib/expect.sh
source "$ROOT/scripts/tests/lib/expect.sh"

export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.invalid
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.invalid
export RB_ROOT="$ROOT"
unset SOURCE_DATE_EPOCH

# Runs snippet $1 with scripts/lib/package.sh (and so the frame) sourced; the rest are its
# arguments.
lib() {
    local snippet="$1"
    shift
    bash -c 'set -euo pipefail; source "$RB_ROOT/scripts/lib/package.sh"; '"$snippet" _ "$@"
}

# The options.
parse='rb_package_defaults
while [[ $# -gt 0 ]]; do
    case "$1" in
        --extra) echo "extra"; shift ;;
        *) rb_package_option "usage: x" "$@"; shift "$RB_PACKAGE_TAKEN" ;;
    esac
done
echo "profile=$profile prebuilt=$prebuilt allow_dirty=$allow_dirty"'
run_status lib "$parse"
expect_output "the defaults" "profile=release prebuilt= allow_dirty=0"
mkdir -p "$SCRATCH/signed"
run_status bash -c 'cd "$1" && shift && source "$RB_ROOT/scripts/lib/package.sh" && eval "$0"' "$parse" "$SCRATCH" \
    --profile release-test --extra --plugins signed --allow-dirty
expect_status "every option" 0
expect_output "a script's own option still reaches it" "extra"
expect_output "each one set, the plugins' folder absolute" \
    "profile=release-test prebuilt=$SCRATCH/signed allow_dirty=1"
run_status lib "$parse" --profile debug
expect_status "an unknown profile" 2
expect_output "it is named" "unknown profile 'debug'"
run_status lib "$parse" --profile
expect_status "--profile without a value" 2
expect_output "the usage" "usage: x"
run_status lib "$parse" --plugins "$SCRATCH/none"
expect_status "--plugins without a folder" 2
expect_output "it asks for one" "usage: x (an existing directory)"
run_status lib "$parse" --fast
expect_status "an unknown option" 2

# The build time: the commit's, exported.
repo="$SCRATCH/repo"
mkdir -p "$repo"
git -C "$repo" init -q
GIT_COMMITTER_DATE="2026-01-02T03:04:05Z" git -C "$repo" commit -q --allow-empty -m tree
build_time='cd "$1"; rb_package_build_time "$(rb_package_commit)"; env | grep -E "^(SOURCE_DATE_EPOCH|RB_BUILD_TIME)=" | sort'
run_status lib "$build_time" "$repo"
expect_status "the build time of a clean commit" 0
expect_output "SOURCE_DATE_EPOCH is the commit's time, exported" "SOURCE_DATE_EPOCH=1767323045"
expect_output "and so is RB_BUILD_TIME" "RB_BUILD_TIME=2026-01-02T03:04:05Z"
run_status env SOURCE_DATE_EPOCH=86400 bash -c 'source "$RB_ROOT/scripts/lib/package.sh"; cd "$1"; rb_package_build_time "$(rb_package_commit)"; echo "$RB_BUILD_TIME"' _ "$repo"
expect_output "a caller's SOURCE_DATE_EPOCH wins" "1970-01-02T00:00:00Z"

# The bundled plugins: none without a folder or scripts/build-plugins.sh.
run_status lib 'rb_package_bundled_plugins "$1" ""; echo "count ${#plugins[@]}"' "$SCRATCH/repo"
expect_output "no plugins without a source" "count 0"

# The front ends: rb_build_frontend is a stand-in that writes what the named folder builds.
frontends='rb_build_frontend() { case "$1" in
        */ui) mkdir -p "$1/dist" && echo x > "$1/dist/index.html" ;;
        */agent) mkdir -p "$1/dist" && echo x > "$1/dist/rb-agent.js" && { [[ -n "${NO_PAGE_API:-}" ]] || echo x > "$1/dist/rb-page-api.js"; } ;;
        */sidecar) mkdir -p "$1/dist" && echo x > "$1/dist/main.js" ;;
    esac; }
rb_package_frontends "$1"'
run_status lib "$frontends" "$SCRATCH/front"
expect_status "the front ends built" 0
rm -rf "$SCRATCH/front"
run_status env NO_PAGE_API=1 bash -c 'source "$RB_ROOT/scripts/lib/package.sh"; eval "$0"' "$frontends" "$SCRATCH/front"
expect_status "a missing bundle stops the run" 1
expect_output "it is named" "agent/dist/rb-page-api.js is missing after the build"

# The texts.
tree="$SCRATCH/tree"
mkdir -p "$tree/packaging/linux" "$SCRATCH/cef"
for file in packaging/linux/README.txt packaging/linux/NOTICE packaging/THIRD-PARTY-LICENSES.txt LICENSE CHANGELOG.md; do
    echo "$file" > "$tree/$file"
done
echo credits > "$SCRATCH/cef/CREDITS.html"
echo plugin > "$SCRATCH/signed/a-1.0.0.rbplugin"
run_status lib 'rb_package_texts "$1" packaging/linux "$2" "$3" "$4"' \
    "$tree" "$SCRATCH/cef/CREDITS.html" "$SCRATCH/texts" "$SCRATCH/signed/a-1.0.0.rbplugin"
expect_status "the texts are installed" 0
for file in licenses/chromium-credits.html README.txt NOTICE THIRD-PARTY-LICENSES.txt LICENSE CHANGELOG.md plugins/a-1.0.0.rbplugin; do
    expect_true "$file is there" "[[ -f \"$SCRATCH/texts/$file\" ]]"
done
run_status lib 'rb_package_texts "$1" packaging/linux "$2" "$3"' "$tree" "$SCRATCH/cef/none.html" "$SCRATCH/texts2"
expect_status "without the credits nothing ships" 1
expect_output "they are named" "the Chromium licences cannot be shipped"

# VERSION.txt.
run_status lib 'RB_BUILD_COMMIT=1a2b3c4d RB_BUILD_TIME=2026-01-02T03:04:05Z rb_package_version_txt "$1" 1.2.3 x86_64-unknown-linux-gnu release 158.0.7 "26.15.0 (node SHA-256 ab)"; cat "$1"' \
    "$SCRATCH/VERSION.txt"
expect "VERSION.txt" "rBrowser 1.2.3
commit 1a2b3c4d
built 2026-01-02T03:04:05Z
target x86_64-unknown-linux-gnu, profile release
cef 158.0.7
node 26.15.0 (node SHA-256 ab)" "$output"

# The tarball: two stages of the same files, written in another order, at other times and with
# other modes, pack the same bytes under SOURCE_DATE_EPOCH.
stage() {
    local dir="$1/rbrowser-1.2.3-linux-x64" order="$2"
    mkdir -p "$dir/node/bin" "$dir/locales"
    if [[ "$order" == 1 ]]; then
        echo app > "$dir/rbrowser"; echo pak > "$dir/locales/en-US.pak"; echo node > "$dir/node/bin/node"
    else
        echo node > "$dir/node/bin/node"; echo pak > "$dir/locales/en-US.pak"; echo app > "$dir/rbrowser"
    fi
    chmod 700 "$dir/rbrowser" "$dir/node/bin/node"
    chmod 600 "$dir/locales/en-US.pak"
    ln -s rbrowser "$dir/rbrowser-link"
    touch -d "@$3" "$dir/rbrowser" "$dir/locales/en-US.pak" "$dir/node/bin/node" "$dir/locales" "$dir"
}
stage "$SCRATCH/one" 1 1000000
stage "$SCRATCH/two" 2 2000000
pack='SOURCE_DATE_EPOCH=1767323045 rb_package_tar "$1" rbrowser-1.2.3-linux-x64 "$2"'
run_status lib "$pack" "$SCRATCH/one" "$SCRATCH/one.tar.gz"
expect_status "the tarball is written" 0
run_status lib "$pack" "$SCRATCH/two" "$SCRATCH/two.tar.gz"
expect "two stages pack the same bytes" "$(sha256sum < "$SCRATCH/one.tar.gz")" "$(sha256sum < "$SCRATCH/two.tar.gz")"
# shellcheck disable=SC2034  # read by the conditions expect_true evaluates
listing="$(TZ=UTC tar -tvzf "$SCRATCH/one.tar.gz")"
expect_true "the folder is at the top, members sorted" \
    '[[ "$(tar -tzf "$SCRATCH/one.tar.gz" | head -n 1)" == rbrowser-1.2.3-linux-x64/ ]]'
expect_true "an executable is 0755, owned by 0/0, dated to the commit" \
    'grep -qE "^-rwxr-xr-x 0/0 .* 2026-01-02 03:04 rbrowser-1.2.3-linux-x64/rbrowser$" <<< "$listing"'
expect_true "a file is 0644" 'grep -qE "^-rw-r--r-- 0/0 .* rbrowser-1.2.3-linux-x64/locales/en-US.pak$" <<< "$listing"'
expect_true "a link stays a link" 'grep -qE "^l.* rbrowser-1.2.3-linux-x64/rbrowser-link -> rbrowser$" <<< "$listing"'
expect_true "the gzip header holds no time" '[[ "$(od -An -tu4 -j4 -N4 "$SCRATCH/one.tar.gz" | tr -d " ")" == 0 ]]'
mkdir -p "$SCRATCH/unpacked"
tar -xzf "$SCRATCH/one.tar.gz" -C "$SCRATCH/unpacked"
expect "tar unpacks it" "app" "$(cat "$SCRATCH/unpacked/rbrowser-1.2.3-linux-x64/rbrowser")"

: > "$SCRATCH/one/rbrowser-1.2.3-linux-x64/portable"
run_status lib "$pack" "$SCRATCH/one" "$SCRATCH/portable.tar.gz"
expect_status "a stage with the portable marker is refused" 1
expect_true "and no tarball is left" '[[ ! -e "$SCRATCH/portable.tar.gz" ]]'

finish_tests "package-frame"
