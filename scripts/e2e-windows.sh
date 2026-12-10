#!/usr/bin/env bash
#
# The end-to-end criteria on Windows (RB-099-02): K1-K12 of docs/roadmap.md, the scroll sync
# fixture and the milestone smokes, against the Windows package - the version's ZIP of
# scripts/package-windows.sh, or an app folder - staged in a folder of its own
# (%LOCALAPPDATA%\rbrowser-e2e) and run in the portable mode with known settings, so a run never
# touches the person's rBrowser. The cases are TypeScript in tests/e2e/ (tests/e2e/README.md),
# run by tests/e2e/run.ts with the Node of .nvmrc; the report is artifacts/e2e/report.json and
# report.md, each criterion's log under artifacts/e2e/logs/.
#
# From WSL (the default) the app runs on Windows through the interop and the fixture server and
# the projects stay in WSL (K6 watches a WSL project, K7 speaks MCP across the interop). With
# --native the whole run is on Windows (Git Bash, the windows-2025 runner of e2e.yml): no WSL, no
# run-windows.sh.
#
# Usage:
#   scripts/e2e-windows.sh [--package <zip> | --app <dir>] [--native] [--only K4,K10]
#                          [--report <path>] [--keep] [--allow-missing firefox[,webkit]]
#                          [--dev-plugins] [--install-webkit]
#   scripts/e2e-windows.sh --list [--only ...] [--native]   # the plan; nothing starts
#
#   --package <zip>   the package to test (default artifacts/windows/rbrowser-<version>-windows-x64.zip)
#   --app <dir>       an app folder instead (rbrowser.exe, rbrowser.com and the rest of a package)
#   --only <ids>      only these criteria (K1-K12, SYNC, M7, M9-M12), comma-separated
#   --report <path>   the report JSON (default artifacts/e2e/report.json; report.md beside it)
#   --keep            leave the last app running for a look
#   --allow-missing   an engine that is not installed skips its criterion instead of failing it
#   --dev-plugins     the package's plugins are unsigned (build-plugins.sh --unsigned, as e2e.yml
#                     builds it): the run's settings switch plugins.developmentMode on
#   --install-webkit  install WebKit (K11) with the package's sidecar into
#                     %LOCALAPPDATA%\rBrowser\ms-playwright first, as Update engines does - the
#                     person's own folder, so for a runner (e2e.yml); with --native only
#
# Builds nothing and takes no lock: scripts/package-windows.sh makes the package. Exit: 0 every
# criterion passed, 1 one failed, 2 the run could not start.
# RB_E2E_STAGE_DIR (the staging folder) and RB_E2E_RUNNER (instead of `node tests/e2e/run.ts`)
# are for scripts/tests/e2e-windows.sh. The parts it shares with scripts/e2e-linux.sh and
# scripts/agent-instance.sh are scripts/lib/e2e.sh.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=lib/e2e.sh
source "$ROOT/scripts/lib/e2e.sh"
# shellcheck source=lib/npm.sh
source "$ROOT/scripts/lib/npm.sh"
# shellcheck source=lib/package.sh
source "$ROOT/scripts/lib/package.sh"
# shellcheck source=lib/tool-versions.sh
source "$ROOT/scripts/lib/tool-versions.sh"
# shellcheck source=lib/workspace-version.sh
source "$ROOT/scripts/lib/workspace-version.sh"

usage() {
    sed -n '/^# Usage:/,/^# Builds nothing/p' "$0" | sed 's/^# \{0,1\}//' >&2
    exit 2
}

native=0
list=0
package=""
app=""
runner_args=()
while [[ $# -gt 0 ]]; do
    case "$1" in
        --native) native=1; runner_args+=(--native); shift ;;
        --list) list=1; shift ;;
        --keep) runner_args+=(--keep); shift ;;
        --dev-plugins) runner_args+=(--dev-plugins); shift ;;
        --install-webkit) runner_args+=(--install-webkit); shift ;;
        --only|--allow-missing)
            rb_needs_value e2e-windows.sh "$1" "${2:-}"
            runner_args+=("$1" "$2"); shift 2 ;;
        --report) rb_needs_value e2e-windows.sh "$1" "${2:-}"; runner_args+=("$1" "$(rb_absolute "$2")"); shift 2 ;;
        --package) rb_needs_value e2e-windows.sh "$1" "${2:-}"; package="$(rb_absolute "$2")"; shift 2 ;;
        --app) rb_needs_value e2e-windows.sh "$1" "${2:-}"; app="$(rb_absolute "$2")"; shift 2 ;;
        -h|--help) usage ;;
        *) echo "e2e-windows.sh: unknown argument $1" >&2; usage ;;
    esac
done
if [[ -n "$package" && -n "$app" ]]; then
    echo "e2e-windows.sh: --package and --app exclude each other" >&2
    exit 2
fi
cd "$ROOT"

runner() { rb_e2e_runner "${RB_E2E_RUNNER:-}" node tests/e2e/run.ts "$@"; }

if [[ -z "${RB_E2E_RUNNER:-}" ]]; then
    rb_use_pinned_node "$ROOT" || exit 2
fi
if [[ "$list" == 1 ]]; then
    set +e
    runner --list "${runner_args[@]}"
    exit $?
fi

# The staging folder on Windows, as this shell sees it.
stage_dir() {
    if [[ -n "${RB_E2E_STAGE_DIR:-}" ]]; then
        echo "$RB_E2E_STAGE_DIR"
        return
    fi
    local local_app
    local_app="$(rb_windows_local_appdata "$native")" || return 1
    echo "$local_app/rbrowser-e2e"
}

dest="$(stage_dir)" || exit 2
rb_e2e_stage_dir "$dest" "C: mounted read-only in WSL? then run --native on the Windows host" || exit 2

if [[ -n "$app" ]]; then
    [[ -f "$app/rbrowser.exe" && -f "$app/rbrowser.com" ]] \
        || { echo "!! $app holds no rbrowser.exe and rbrowser.com" >&2; exit 2; }
    folder="$dest/app"
    rb_e2e_copy_app "$app" "$folder"
else
    [[ -n "$package" ]] || package="$ROOT/artifacts/windows/rbrowser-$(rb_workspace_version < Cargo.toml)-windows-x64.zip"
    if [[ ! -f "$package" ]]; then
        echo "!! no package $package: scripts/package-windows.sh makes it (or name one with --package, an app folder with --app)" >&2
        exit 2
    fi
    echo "==> unpacking $package into $dest"
    folder="$(rb_package_unzip "$package" "$dest")" || exit 2
fi
# What tests/e2e/lib/app.ts requires before it empties the folder's data\.
: > "$folder/.rbrowser-e2e"

if [[ -z "${RB_E2E_RUNNER:-}" ]]; then
    rb_npm_install_if_stale "$ROOT/tests/e2e" || exit 2
fi
echo "==> end-to-end run against $folder"
set +e
runner --app "$folder" "${runner_args[@]}"
status=$?
set -e
exit "$status"
