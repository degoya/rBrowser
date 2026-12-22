#!/usr/bin/env bash
#
# The checks of the repository, one mode per occasion. Every stage runs even after another one
# failed; the summary lists them all and the run ends with `REAL EXIT: <n>`, and with
# `==> all requested checks passed` only when every stage was green.
#
# Usage:
#   scripts/check.sh --preflight   # compiles nothing: cargo fmt --check, bash -n, shellcheck
#                                  # (at the pinned version), the script tests (RB_JOBS at
#                                  # a time; scripts/lib/preflight.sh), gitleaks,
#                                  # git diff --check, the job layout (archive-jobs.sh --check),
#                                  # the file length, the i18n lint (check-i18n.sh),
#                                  # cargo deny --offline check,
#                                  # set-version.sh --check, tool-versions.sh --check, the
#                                  # settings lint and reference (check-settings.sh,
#                                  # settings-reference.sh --check), the settings read rule
#                                  # (check-settings-read.sh), the keyboard reference
#                                  # (keyboard-reference.sh --check), the MCP tool
#                                  # reference (mcp-reference.sh --check), the action pins
#                                  # (check-actions-pinned.sh), actionlint over .github/ and
#                                  # sdk/ci/ (at the pinned version), and
#                                  # `npm run build && npm test` in ui/, agent/, sidecar/,
#                                  # the plugins' workspace plugins/ and the end-to-end harness
#                                  # tests/e2e/ (each only once it exists;
#                                  # `npm ci` first when node_modules/ is missing or older than
#                                  # package-lock.json, scripts/lib/npm.sh), then the shell's
#                                  # bundle budget over ui/'s build (bundle-budget.sh); no lock,
#                                  # but each npm stage waits for free memory
#   scripts/check.sh --rust        # clippy over the workspace (-D warnings), the app again with
#                                  # `--no-default-features`, without self-update (RB-090-14),
#                                  # every test
#                                  # (--no-fail-fast: every failing test is named); the native
#                                  # tests of each first-party plugin, its unsigned build
#                                  # (build-plugins.sh --unsigned) and the analyser's end-to-end
#                                  # test on that build (analyzer_e2e, RB-010-13), and
#                                  # Playwright's connectOverCDP against the CDP proxy
#                                  # (playwright-e2e, RB-040-06; node and sidecar/node_modules);
#                                  # the plugins build and test in target/lanes/plugins
#                                  # (RB-080-25);
#                                  # the WSL helper rbrowser-wsl built for musl and held to a
#                                  # static x86-64 executable (wsl-helper, RB-030-04); the
#                                  # native Linux app linked against CEF, its RUNPATH and the
#                                  # CEF archive's pin (linux-app, RB-097-05)
#   scripts/check.sh --windows     # cargo xwin clippy for x86_64-pc-windows-msvc (-D warnings),
#                                  # all targets, then the libraries alone with the features
#                                  # they ship with, then the app with `--no-default-features`;
#                                  # in target/lanes/windows
#   scripts/check.sh --full        # all three (also the default without a mode)
#
# A green --full on a clean tree leaves a stamp, HEAD's commit in `$(git rev-parse --git-path
# rb-check-full)` of that checkout (per worktree); `scripts/worktree.sh finish` warns when the
# branch it merges has none for its tip. The tests run in nextest's profile NEXTEST_PROFILE
# (nextest's own variable; `ci` in .config/nextest.toml).
#
# A tool a preflight stage needs (shellcheck, gitleaks, actionlint, cargo-deny, npm) that is not
# installed, or a ShellCheck or actionlint other than the version scripts/lib/tool-versions.sh
# pins, is a visible skip
# under --preflight and a failure under --full, the gate.
#
# Logs: one directory per run, $RB_CHECK_LOGS/<time>-<pid>/ (default RB_CHECK_LOGS is
# /tmp/claude-<uid>/check-<checkout>), one log per stage plus `failures` and `summary`.
# Parallelism: scripts/lib/jobs.sh (RB_JOBS, RB_CLIPPY_JOBS, RB_TEST_THREADS). The compiling modes
# take the build lock (scripts/lib/lock.sh) - never wrap this script in flock.
# shellcheck disable=SC2317,SC2329  # the stage functions are called through stage(), not directly
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
WINDOWS_TARGET="x86_64-pc-windows-msvc"
LIMIT=500

usage() {
    echo "usage: scripts/check.sh [--preflight|--rust|--windows|--full]" >&2
    exit 2
}

[[ $# -le 1 ]] || usage
mode="${1:---full}"
case "$mode" in
    --preflight | --rust | --windows | --full) ;;
    -h | --help) sed -n '2,/^set -euo/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
    *) usage ;;
esac

# shellcheck source=lib/jobs.sh
source "$ROOT/scripts/lib/jobs.sh"
# shellcheck source=lib/tool-versions.sh
source "$ROOT/scripts/lib/tool-versions.sh"
# shellcheck source=lib/wsl-helper.sh
source "$ROOT/scripts/lib/wsl-helper.sh"
# shellcheck source=lib/npm.sh
source "$ROOT/scripts/lib/npm.sh"
# shellcheck source=lib/lock.sh
source "$ROOT/scripts/lib/lock.sh"
# shellcheck source=lib/linux-app.sh
source "$ROOT/scripts/lib/linux-app.sh"
# shellcheck source=lib/lint-files.sh
source "$ROOT/scripts/lib/lint-files.sh"
[[ "$mode" == --preflight ]] || rb_take_lock "$@"
cd "$ROOT"

LOGS="${RB_CHECK_LOGS:-/tmp/claude-$(id -u)/check-$(basename "$ROOT")}/$(date +%Y%m%d-%H%M%S)-$$"
mkdir -p "$LOGS"
: > "$LOGS/failures"
: > "$LOGS/summary"
echo "==> scripts/check.sh $mode in $ROOT (jobs $JOBS, clippy jobs $CLIPPY_JOBS, test threads $TEST_THREADS)"
echo "    logs: $LOGS"

failed=0
skipped=0

# The commit a green --full may stamp: HEAD, when the tree is clean as the run starts.
stamp_head=""
if [[ "$mode" == --full ]] && git rev-parse -q --verify HEAD > /dev/null \
    && [[ -z "$(git status --porcelain)" ]]; then
    stamp_head="$(git rev-parse HEAD)"
fi

# Runs one stage: `stage <name> <command...>`, its output into <name>.log. A failure is recorded
# and its log's end printed; the run goes on.
stage() {
    local name="$1" started status=0
    shift
    started="$(date +%s)"
    echo "--> $name"
    "$@" > "$LOGS/$name.log" 2>&1 || status=$?
    local took=$(($(date +%s) - started))
    if [[ "$status" -eq 0 ]]; then
        printf '  ok   %-14s %4ss\n' "$name" "$took" | tee -a "$LOGS/summary"
    else
        printf '  FAIL %-14s %4ss  exit %s  %s\n' "$name" "$took" "$status" "$LOGS/$name.log" \
            | tee -a "$LOGS/summary"
        echo "$name exit $status $LOGS/$name.log" >> "$LOGS/failures"
        echo "     --- last 30 lines of $name.log ---"
        tail -n 30 "$LOGS/$name.log" | sed 's/^/     /'
        failed=1
    fi
}

skip() {
    printf '  skip %-14s       %s\n' "$1" "$2" | tee -a "$LOGS/summary"
    skipped=$((skipped + 1))
}

# A stage whose tool is missing or not at its pinned version: a skip under --preflight alone, a
# failure under --full, so the gate never passes with a stage that did not run.
missing() {
    local name="$1" reason="$2"
    if [[ "$mode" == --full ]]; then
        printf '  FAIL %-14s       %s\n' "$name" "$reason" | tee -a "$LOGS/summary"
        echo "$name $reason" >> "$LOGS/failures"
        failed=1
    else
        skip "$name" "$reason (a failure under --full)"
    fi
}

# The preflight's stages (RB-100-49): syntax, shellcheck, the script tests, gitleaks, the
# diff check, npm and the rest, and preflight() itself.
# shellcheck source=lib/preflight.sh
source "$ROOT/scripts/lib/preflight.sh"

# The native tests of every first-party plugin (each its own workspace under plugins/), all in
# the one target directory scripts/build-plugins.sh builds them in (RB-080-25), so what the
# plugins share is compiled once. A plugin list that fails or names nothing is a failure, never a
# stage without tests (RB-100-74).
plugin_tests() {
    local id ids libraries status=0
    ids="$(scripts/build-plugins.sh --list)" || { echo "!! the plugin list failed (scripts/build-plugins.sh --list)"; return 1; }
    [[ -n "$ids" ]] || { echo "!! the plugin list is empty (scripts/build-plugins.sh --list)"; return 1; }
    libraries="$(plugin_libraries)" || return 1
    while IFS= read -r id; do
        [[ -n "$id" ]] || continue
        echo "==> plugins/$id"
        CARGO_BUILD_JOBS="$JOBS" CARGO_TARGET_DIR="${RB_PLUGIN_TARGET_DIR:-$ROOT/target/lanes/plugins}" \
            cargo test --locked --manifest-path "plugins/$id/Cargo.toml" \
            -- --test-threads "$TEST_THREADS" || status=1
    done <<< "$ids"$'\n'"$libraries"
    return "$status"
}

# The plugins' shared libraries (RB-090-96, plugins/schema-org): a folder of plugins/ with a
# Cargo.toml and no manifest.toml, built into the plugins that use them; their own tests run here.
plugin_libraries() {
    local dir
    for dir in plugins/*/; do
        [[ -f "$dir/Cargo.toml" && ! -f "$dir/manifest.toml" ]] && basename "$dir"
    done
    return 0
}

# The WSL helper as the package ships it (RB-030-04): built for x86_64-unknown-linux-musl and
# held to a static x86-64 executable; the dev profile, so it costs little.
wsl_helper() {
    local helper
    helper="$(rb_wsl_helper_build dev "$JOBS")" || return 1
    rb_wsl_helper_check "$helper"
}

rust() {
    echo "==> rust"
    # The Linux app links CEF (RB-097-05): the shared cache (scripts/lib/linux-app.sh).
    rb_linux_app_cef
    stage clippy env CARGO_BUILD_JOBS="$CLIPPY_JOBS" \
        cargo clippy --locked --workspace --all-targets -j "$CLIPPY_JOBS" -- -D warnings
    # The app without self-update (RB-090-14: on by default), linted in both variants.
    stage clippy-no-self-update env CARGO_BUILD_JOBS="$CLIPPY_JOBS" \
        cargo clippy --locked -p rbrowser --all-targets --no-default-features -j "$CLIPPY_JOBS" \
        -- -D warnings
    stage tests env CARGO_BUILD_JOBS="$JOBS" \
        cargo nextest run --locked --workspace --no-fail-fast --test-threads "$TEST_THREADS"
    stage wsl-helper wsl_helper
    if [[ "$(uname -s)" == Linux ]]; then
        stage linux-app rb_linux_app_check "$ROOT" "$JOBS" "$LOGS"
    fi
    # Ignored in the run above: they start node with the sidecar's playwright-core (RB-040-06)
    # and its flow worker (RB-040-07), which the preflight's npm stage installs.
    if command -v node > /dev/null 2>&1 && [[ -d sidecar/node_modules/playwright-core ]]; then
        stage playwright-e2e env CARGO_BUILD_JOBS="$JOBS" \
            cargo nextest run --locked -p rbrowser --lib --run-ignored only \
            -E 'test(/^(cdp_proxy::playwright_tests|flows::e2e_tests)::/)' \
            --test-threads "$TEST_THREADS"
    else
        missing playwright-e2e "needs node and sidecar/node_modules (npm ci in sidecar/)"
    fi
    stage plugin-tests plugin_tests
    if ! command -v wasm-tools > /dev/null 2>&1; then
        missing plugin-build "wasm-tools is not installed (scripts/build-plugins.sh)"
        missing analyzer-e2e "needs the plugin build"
        return 0
    fi
    # Unsigned: the gate never needs the release key; the e2e test loads the component in
    # development mode.
    stage plugin-build env CARGO_BUILD_JOBS="$JOBS" scripts/build-plugins.sh --unsigned
    stage analyzer-e2e env CARGO_BUILD_JOBS="$JOBS" \
        cargo nextest run --locked -p rbrowser --test analyzer_e2e --run-ignored all \
        --test-threads "$TEST_THREADS"
}

windows() {
    echo "==> windows"
    if ! cargo xwin --version > /dev/null 2>&1; then
        skip windows-clippy "cargo-xwin is not installed (AGENTS.md, Toolchain)"
        failed=1
        echo "windows-clippy cargo-xwin missing" >> "$LOGS/failures"
        return 0
    fi
    stage windows-clippy env CARGO_BUILD_JOBS="$CLIPPY_JOBS" CARGO_TARGET_DIR="$ROOT/target/lanes/windows" \
        cargo xwin clippy --locked --target "$WINDOWS_TARGET" --workspace --all-targets \
        -j "$CLIPPY_JOBS" -- -D warnings
    # `--all-targets` builds the tests, which switches on the dev-dependencies' features
    # (`test-support`, `testkit`, `memory`, ...) in every library; the libraries as they ship are
    # linted only by this second run.
    stage windows-lib env CARGO_BUILD_JOBS="$CLIPPY_JOBS" CARGO_TARGET_DIR="$ROOT/target/lanes/windows" \
        cargo xwin clippy --locked --target "$WINDOWS_TARGET" --workspace -j "$CLIPPY_JOBS" \
        -- -D warnings
    # The app without self-update (`--no-default-features`, RB-090-14), as a build may ship it.
    stage windows-no-self-update env CARGO_BUILD_JOBS="$CLIPPY_JOBS" \
        CARGO_TARGET_DIR="$ROOT/target/lanes/windows" \
        cargo xwin clippy --locked --target "$WINDOWS_TARGET" -p rbrowser --all-targets \
        --no-default-features -j "$CLIPPY_JOBS" -- -D warnings
}

# The stamp of a green --full, for scripts/worktree.sh finish: only when the tree was clean from
# the start, HEAD is the commit it started on and nothing changed the tree on the way.
write_stamp() {
    local file
    if [[ -z "$stamp_head" ]]; then
        echo "    no green stamp: the tree had uncommitted changes when the run started"
        return 0
    fi
    if [[ "$(git rev-parse HEAD)" != "$stamp_head" || -n "$(git status --porcelain)" ]]; then
        echo "    no green stamp: HEAD or the tree changed during the run"
        return 0
    fi
    file="$(git rev-parse --path-format=absolute --git-path rb-check-full)"
    printf '%s %s %s\n' "$stamp_head" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$LOGS" > "$file"
    echo "    green stamp for ${stamp_head:0:12} in $file"
}

case "$mode" in
    --preflight) preflight ;;
    --rust) rust ;;
    --windows) windows ;;
    --full)
        preflight
        rust
        windows
        ;;
esac

echo
echo "==> summary ($mode)"
cat "$LOGS/summary"
if [[ "$failed" -eq 0 ]]; then
    [[ "$skipped" -eq 0 ]] || echo "    $skipped stage(s) skipped, see above"
    [[ "$mode" != --full || "$skipped" -ne 0 ]] || write_stamp
    echo "==> all requested checks passed"
else
    echo "!! failed stages (logs in $LOGS):"
    sed 's/^/   /' "$LOGS/failures"
fi
echo "REAL EXIT: $failed"
exit "$failed"
