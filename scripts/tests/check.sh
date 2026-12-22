#!/usr/bin/env bash
#
# scripts/check.sh --preflight on a scratch repository (RB-100-49): check.sh and scripts/lib/
# copied in, every tool and checking script a stand-in. Green, the run ends with `REAL EXIT: 0`
# and the stages stand in `summary` in their order and under their names. A deliberately red
# stage - a file over the 500-line rule, a red script test, a checking script that exits 3 - ends
# it with `REAL EXIT: 1`, each named in `failures`, and the stages after it still run. The script
# tests run RB_JOBS at a time, their output in the order of the files, the red one named last.
#
# --rust, its other stages stood in: `plugin-tests` runs every plugin and shared library, and a
# plugin list that fails or names nothing fails the gate (RB-100-74).
#
# No npm stage (no package.json), no build: a few seconds.
#
#   scripts/tests/check.sh
# shellcheck disable=SC2016  # single-quoted on purpose: expect_true and the stand-ins evaluate them
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t \
    GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
unset RB_CHECK_LOGS RB_RED

# shellcheck source=lib/expect.sh
source "$ROOT/scripts/tests/lib/expect.sh"
# shellcheck source=../lib/tool-versions.sh
source "$ROOT/scripts/lib/tool-versions.sh"

TREE="$SCRATCH/repo"
BIN="$SCRATCH/bin"
mkdir -p "$TREE/scripts/lib" "$TREE/scripts/tests" "$TREE/crates/x/src" "$BIN"
cp "$ROOT/scripts/check.sh" "$TREE/scripts/"
cp "$ROOT"/scripts/lib/*.sh "$TREE/scripts/lib/"
echo 'print("links ok")' > "$TREE/scripts/lib/check_links.py"

# The checking scripts the preflight calls: green unless named in RB_RED.
for script in archive-jobs check-settings check-settings-read settings-reference \
    keyboard-reference mcp-reference check-actions-pinned check-i18n set-version tool-versions; do
    printf '%s\n' '#!/usr/bin/env bash' \
        '[[ " ${RB_RED:-} " != *" $(basename "$0" .sh) "* ]] || { echo "red on purpose"; exit 3; }' \
        > "$TREE/scripts/$script.sh"
    chmod +x "$TREE/scripts/$script.sh"
done
# The tools: cargo (fmt, deny), shellcheck, gitleaks and actionlint at their pinned versions.
printf '%s\n' '#!/usr/bin/env bash' 'exit 0' > "$BIN/cargo"
printf '%s\n' '#!/usr/bin/env bash' \
    "[[ \"\${1:-}\" != --version ]] || echo 'version: $RB_SHELLCHECK_VERSION'" > "$BIN/shellcheck"
printf '%s\n' '#!/usr/bin/env bash' "[[ \"\${1:-}\" != --version ]] || echo '$RB_ACTIONLINT_VERSION'" \
    > "$BIN/actionlint"
printf '%s\n' '#!/usr/bin/env bash' 'exit 0' > "$BIN/gitleaks"
chmod +x "$BIN"/*

printf '%s\n' '#!/usr/bin/env bash' 'echo "a: fine"' > "$TREE/scripts/tests/a.sh"
printf '%s\n' '#!/usr/bin/env bash' 'echo "b: fine"' > "$TREE/scripts/tests/b.sh"
printf 'fn main() {}\n' > "$TREE/crates/x/src/main.rs"
git -C "$TREE" init -q -b main
git -C "$TREE" add -A
git -C "$TREE" commit -qm start

# Runs the preflight in the scratch tree, its logs under $SCRATCH/logs-$1; LOGS is the run's
# directory.
preflight() {
    rm -rf "$SCRATCH/logs-$1"
    run_status env -u RB_CHECK_LOGS RB_CHECK_LOGS="$SCRATCH/logs-$1" PATH="$BIN:$PATH" \
        GITLEAKS="$BIN/gitleaks" RB_JOBS=2 "${@:2}" bash "$TREE/scripts/check.sh" --preflight
    LOGS="$(find "$SCRATCH/logs-$1" -mindepth 1 -maxdepth 1 -type d -print -quit)"
}
stage_names() { awk '{ print $2 }' "$LOGS/summary" | tr '\n' ' '; }

# --- green ---
preflight green
expect_status "the green preflight" 0
expect_output "says so" "==> all requested checks passed"
expect_output "and ends with the real exit" "REAL EXIT: 0"
expect "the stages, in their order and under their names" \
    "fmt syntax shellcheck script-tests gitleaks diff-check archive-jobs file-length links settings settings-read settings-ref keyboard-ref mcp-ref actions-pinned actionlint i18n deny version tool-versions " \
    "$(stage_names)"
expect "no failures" "" "$(cat "$LOGS/failures")"
expect_true "the script tests ran, each named" \
    'grep -qx "==> scripts/tests/a.sh" "$LOGS/script-tests.log" && grep -qx "a: fine" "$LOGS/script-tests.log"'
expect "and counted" "==> 2 of 2 script tests passed" "$(tail -n 1 "$LOGS/script-tests.log")"

# --- red: three stages at once ---
seq 1 501 | sed 's/^/x/' > "$TREE/crates/x/src/long.rs"
printf '%s\n' '#!/usr/bin/env bash' 'echo "red: broken"' 'exit 1' > "$TREE/scripts/tests/red.sh"
printf '%s\n' '#!/usr/bin/env bash' 'echo "c: fine"' > "$TREE/scripts/tests/c.sh"
preflight red RB_RED=check-settings
expect_status "a red stage fails the preflight" 1
expect_output "with the real exit" "REAL EXIT: 1"
expect_output "and lists the failed stages" "!! failed stages"
expect_true "the file over the limit stands in failures" \
    'grep -q "^file-length exit 1 " "$LOGS/failures"'
expect_output "naming the file" "crates/x/src/long.rs: 501 lines (limit 500; split it)"
expect_true "the red script test stands in failures" 'grep -q "^script-tests exit 1 " "$LOGS/failures"'
expect_true "the red checking script, with its exit" 'grep -q "^settings exit 3 " "$LOGS/failures"'
expect "only these three" "3" "$(wc -l < "$LOGS/failures" | tr -d ' ')"
expect_true "the stages after a red one still ran" 'grep -q "ok   tool-versions" "$LOGS/summary"'
expect "the same stages in the same order" \
    "fmt syntax shellcheck script-tests gitleaks diff-check archive-jobs file-length links settings settings-read settings-ref keyboard-ref mcp-ref actions-pinned actionlint i18n deny version tool-versions " \
    "$(stage_names)"
log="$LOGS/script-tests.log"
expect "the script tests' output in the order of the files" \
    "==> scripts/tests/a.sh ==> scripts/tests/b.sh ==> scripts/tests/c.sh ==> scripts/tests/red.sh " \
    "$(grep '^==> scripts/tests/' "$log" | tr '\n' ' ')"
expect_true "each with its own output under it" \
    'grep -A1 -x "==> scripts/tests/red.sh" "$log" | grep -qx "red: broken"'
expect "the red one named at the end" "!! 1 of 4 script tests failed: scripts/tests/red.sh" \
    "$(tail -n 1 "$log")"

# --- rust: the plugin list ---
# The build lock, CEF and the WSL helper are not this test's: the lock may be held by the very
# --full that runs it.
printf '%s\n' 'rb_take_lock() { :; }' > "$TREE/scripts/lib/lock.sh"
printf '%s\n' 'rb_linux_app_cef() { :; }' 'rb_linux_app_check() { :; }' > "$TREE/scripts/lib/linux-app.sh"
printf '%s\n' 'rb_wsl_helper_build() { :; }' 'rb_wsl_helper_check() { :; }' \
    > "$TREE/scripts/lib/wsl-helper.sh"
mkdir -p "$TREE/plugins/schema-org"
touch "$TREE/plugins/schema-org/Cargo.toml"
# Runs --rust with a scripts/build-plugins.sh of the lines $2..., its logs under $SCRATCH/logs-$1.
rust() {
    printf '%s\n' '#!/usr/bin/env bash' "${@:2}" > "$TREE/scripts/build-plugins.sh"
    chmod +x "$TREE/scripts/build-plugins.sh"
    run_status env RB_CHECK_LOGS="$SCRATCH/logs-$1" PATH="$BIN:$PATH" RB_JOBS=2 \
        bash "$TREE/scripts/check.sh" --rust
    LOGS="$(find "$SCRATCH/logs-$1" -mindepth 1 -maxdepth 1 -type d -print -quit)"
}
rust list-green 'echo seo'
expect_status "--rust with a plugin list" 0
expect "tests every plugin and shared library" "==> plugins/seo ==> plugins/schema-org " \
    "$(grep '^==> plugins/' "$LOGS/plugin-tests.log" | tr '\n' ' ')"
rust list-fails 'echo seo' 'exit 3'
expect_status "a plugin list that fails fails the gate" 1
expect_true "in the plugin tests" 'grep -q "^plugin-tests exit 1 " "$LOGS/failures"'
expect_true "and says so" 'grep -q "the plugin list" "$LOGS/plugin-tests.log"'
rust list-empty 'exit 0'
expect_status "an empty plugin list fails the gate" 1
expect_true "in the plugin tests too" 'grep -q "^plugin-tests exit 1 " "$LOGS/failures"'

finish_tests "check.sh"
