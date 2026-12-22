#!/usr/bin/env bash
#
# A coding agent's own rBrowser on Windows (RB-099-33): the dev copy %LOCALAPPDATA%\rbrowser-dev
# in the portable mode (its settings, trust store, instance files and logs in its own data\, never
# the person's %LOCALAPPDATA%\rBrowser), started from WSL on a project below tests/fixtures/ with
# --dev-mcp - the flag that switches MCP on without a click, refused by rBrowser anywhere else.
# It grants no workspace trust. The window opens minimized and without the focus; stop ends every
# process whose program lies in the dev copy and nothing else, so the person's own rBrowser (its
# PID, its project, its folder) stays as it was. Each start empties data\ but keeps its trust store:
# the workspace trust a person granted the fixture project once (the plugins' local requests need
# it). The procedure: .claude/skills/mcp-acceptance.
#
# Usage:
#   scripts/agent-instance.sh start [--package <zip> | --app <dir> | --build [--release]] [--project <dir>] [--code-mode]
#   scripts/agent-instance.sh run <RB-MMM-NN[,...]> [the start options] [--keep] [--out <dir>]
#   scripts/agent-instance.sh stop
#   scripts/agent-instance.sh status
#   scripts/agent-instance.sh mcp          # stdio MCP to the agent instance's project (.mcp.json)
#   scripts/agent-instance.sh list         # the acceptance scenarios
#
#   --package <zip>  the package to run (default artifacts/windows/rbrowser-<version>-windows-x64.zip)
#   --app <dir>      an app folder instead (rbrowser.exe and the rest of a package)
#   --build          the dev build of scripts/run-windows.sh --build-only (no bundled plugins)
#   --project <dir>  the project, below tests/fixtures/ (default tests/fixtures/agent-project)
#   --code-mode      also seed mcp.scripts.enabled (MCP code mode and the saved scripts, RB-100-69)
#                    into the dev copy's own settings; trust stays a person's
#   run              start, tests/e2e/acceptance/run.ts for the scenarios, stop (--keep: leave it running)
#   --out <dir>      the evidence folders (default /var/tmp/rbrowser-session/acceptance/<job>/)
#
# Exit: 0 done (status: it runs), 1 failed (stop: processes left), 2 usage, 3 status: it does not
# run. A wave agent never runs this: the coordinator does, after the green check (wave-worker.md).
# Takes no lock except through scripts/run-windows.sh with --build - never wrap it in flock.
# RB_AGENT_DEV_DIR (the dev copy as WSL sees it), RB_AGENT_RUNNER (instead of `node
# tests/e2e/acceptance/run.ts`) and the waits RB_AGENT_START_TIMEOUT, RB_AGENT_STOP_GRACE and
# RB_AGENT_KILL_WAIT (seconds) are for scripts/tests/agent-instance.sh.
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

DEV_NAME=rbrowser-dev
MARKER=.rbrowser-agent
# The trust store beside the user settings (portable: data\trust.json).
TRUST_FILE=trust.json
# Set once start has launched the app: only then may a failed run stop the dev copy's processes.
LAUNCHED=0
# The dev profile's settings: nothing that reaches out or waits for a person. MCP is the flag's,
# never a setting; trust is never seeded. With --code-mode (the owner's word, 2026-12-11, for
# RB-100-69's acceptance) also code mode - in the dev copy's own data\ only, never a person's.
SEED='{"version": 1, "updates": {"enabled": false}, "ui": {"firstRunWizard": false}}'
SEED_CODE_MODE='{"version": 1, "updates": {"enabled": false}, "ui": {"firstRunWizard": false}, "mcp": {"scripts": {"enabled": true}}}'
# Set by start's --code-mode.
CODE_MODE=0

seed() {
    if [[ "$CODE_MODE" == 1 ]]; then printf '%s\n' "$SEED_CODE_MODE"; else printf '%s\n' "$SEED"; fi
}

usage() {
    sed -n '/^# Usage:/,/^# Exit:/p' "$0" | sed '$d' | sed 's/^# \{0,1\}//' >&2
    exit 2
}

die() { echo "!! $*" >&2; exit "${2:-1}"; }

# A Windows program by name (WSL appends the Windows PATH) or at its place under /mnt/c.
windows_tool() {
    command -v "$1" 2> /dev/null || printf '%s\n' "$2"
}
CMD="$(windows_tool cmd.exe /mnt/c/Windows/System32/cmd.exe)"
POWERSHELL="$(windows_tool powershell.exe /mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe)"
TASKKILL="$(windows_tool taskkill.exe /mnt/c/Windows/System32/taskkill.exe)"

# The dev copy as this shell sees it; it must be named rbrowser-dev.
dev_dir() {
    local dir
    if [[ -n "${RB_AGENT_DEV_DIR:-}" ]]; then
        dir="$RB_AGENT_DEV_DIR"
    else
        local local_app
        local_app="$(rb_windows_local_appdata 0 "$CMD")" || exit 1
        dir="$local_app/$DEV_NAME"
    fi
    [[ "$(basename "$dir")" == "$DEV_NAME" ]] || die "the dev copy must be named $DEV_NAME: $dir" 2
    printf '%s\n' "${dir%/}"
}

# The PIDs of every process whose program lies in the dev copy, one a line.
processes() {
    local dir="$1" dir_win
    [[ -d "$dir" ]] || return 0
    dir_win="$(wslpath -w "$dir")"
    # The folder goes over WSLENV, never into the command's text.
    # shellcheck disable=SC2016  # PowerShell's variables, not the shell's
    RB_AGENT_DIR_WIN="$dir_win" WSLENV="${WSLENV:+$WSLENV:}RB_AGENT_DIR_WIN" "$POWERSHELL" -NoProfile -NonInteractive -Command \
        '$d = $env:RB_AGENT_DIR_WIN.TrimEnd("\") + "\"; Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -and $_.ExecutablePath.StartsWith($d, [System.StringComparison]::OrdinalIgnoreCase) } | ForEach-Object { $_.ProcessId }' \
        | tr -d '\r' | grep -E '^[0-9]+$' || true
}

# The PIDs the dev copy's MCP instance files name.
instance_pids() {
    local dir="$1/data/local/mcp" file
    [[ -d "$dir" ]] || return 0
    for file in "$dir"/*.json; do
        [[ -f "$file" ]] || continue
        python3 -I -c 'import json, sys
try:
    pid = json.load(open(sys.argv[1], encoding="utf-8")).get("pid")
except (OSError, ValueError, AttributeError):
    pid = None
if isinstance(pid, int) and pid > 0:
    print(pid)' "$file"
    done
}

# Waits up to $2 seconds until no process runs from the dev copy $1.
wait_gone() {
    local dir="$1" seconds="$2" step
    for ((step = 0; step < seconds; step++)); do
        [[ -z "$(processes "$dir")" ]] && return 0
        sleep 1
    done
    [[ -z "$(processes "$dir")" ]]
}

stop() {
    local dir pid running instance
    dir="$(dev_dir)"
    running="$(processes "$dir")"
    if [[ -z "$running" ]]; then
        echo "==> no process runs from $dir"
        return 0
    fi
    # The instance's main process first, asked to close (its window, its instance file); only a
    # PID that runs from the dev copy is ever named, so a stale file cannot reach another program.
    for instance in $(instance_pids "$dir"); do
        if grep -qx "$instance" <<< "$running"; then
            "$TASKKILL" /PID "$instance" /T > /dev/null 2>&1 || true
        fi
    done
    if ! wait_gone "$dir" "${RB_AGENT_STOP_GRACE:-15}"; then
        for pid in $(processes "$dir"); do
            "$TASKKILL" /PID "$pid" /T /F > /dev/null 2>&1 || true
        done
    fi
    if wait_gone "$dir" "${RB_AGENT_KILL_WAIT:-10}"; then
        echo "==> stopped: 0 processes from $dir"
        return 0
    fi
    echo "!! still running from $dir: $(processes "$dir" | tr '\n' ' ')" >&2
    return 1
}

status() {
    local dir running count
    dir="$(dev_dir)"
    running="$(processes "$dir")"
    count="$(grep -c . <<< "$running" || true)"
    if [[ "$count" -gt 0 ]]; then
        echo "==> the agent instance runs: $count processes from $dir (instance pid $(instance_pids "$dir" | tr '\n' ' '))"
        return 0
    fi
    echo "==> no agent instance: 0 processes from $dir"
    return 3
}

# The project, absolute; below tests/fixtures/ of this checkout, as --dev-mcp requires.
project_dir() {
    local project root
    project="$(realpath -m "$1")"
    root="$(realpath -m "$ROOT")"
    [[ "$project" == "$root/tests/fixtures/"?* ]] || die "the project must lie below $root/tests/fixtures/: $project" 2
    [[ -d "$project" ]] || die "no project folder $project" 2
    printf '%s\n' "$project"
}

# The app folder to copy: $1 the source (package, app or build), $2 its path, $3 the profile.
source_app() {
    local kind="$1" path="$2" profile="$3" scratch
    case "$kind" in
        app)
            [[ -f "$path/rbrowser.exe" ]] || die "$path holds no rbrowser.exe" 2
            printf '%s\n' "$path"
            ;;
        build)
            local directory=debug
            [[ "$profile" == release ]] && directory=release
            if [[ "$profile" == release ]]; then "$ROOT/scripts/run-windows.sh" --release --build-only >&2
            else "$ROOT/scripts/run-windows.sh" --build-only >&2; fi
            printf '%s\n' "${CARGO_TARGET_DIR:-$ROOT/target}/x86_64-pc-windows-msvc/$directory/app"
            ;;
        package)
            [[ -n "$path" ]] || path="$ROOT/artifacts/windows/rbrowser-$(rb_workspace_version < "$ROOT/Cargo.toml")-windows-x64.zip"
            [[ -f "$path" ]] || die "no package $path: scripts/package-windows.sh makes it (or name one with --package, an app folder with --app)" 2
            scratch="$(mktemp -d)"
            rb_package_unzip "$path" "$scratch"
            ;;
    esac
}

# The dev copy written from WSL: the app alone - nothing of an earlier package stays, so a plugin
# it no longer ships cannot load beside the new one -, the portable mode, data\ emptied but its
# trust store kept (the workspace trust a person granted the fixture project once - the plugins'
# requests to the project's own local origins need it; --dev-mcp grants none), the seeded
# settings and the marker.
stage_here() {
    local app="$1" dir="$2" project="$3"
    local kept=""
    if [[ -f "$dir/data/$TRUST_FILE" ]]; then
        kept="$(mktemp)"
        cp "$dir/data/$TRUST_FILE" "$kept"
    fi
    find "${dir:?}" -mindepth 1 -maxdepth 1 -exec rm -rf {} +
    echo "==> copying $app to $dir"
    cp -r "$app/." "$dir/"
    : > "$dir/portable"
    mkdir -p "$dir/data"
    if [[ -n "$kept" ]]; then
        mv "$kept" "$dir/data/$TRUST_FILE"
    fi
    seed > "$dir/data/settings.json"
    # The marker names the project this instance opened (`mcp` bridges to it).
    printf '%s\n' "$project" > "$dir/$MARKER"
}

# The same when C: is read-only in WSL: the copy is staged on the Linux side and robocopy, a
# Windows program, mirrors it into the dev copy (what the package does not ship goes); data\ is
# emptied there but its trust store kept.
stage_through_windows() {
    local app="$1" dir="$2" project="$3" stage
    stage="$(mktemp -d /var/tmp/rbrowser-agent-stage.XXXXXX)"
    cp -r "$app/." "$stage/"
    : > "$stage/portable"
    mkdir -p "$stage/data"
    seed > "$stage/data/settings.json"
    printf '%s\n' "$project" > "$stage/$MARKER"
    echo "==> copying $app to $dir through Windows (C: is read-only in WSL)"
    local status=0
    # The folders go over WSLENV, never into the command's text.
    # shellcheck disable=SC2016  # PowerShell's variables, not the shell's
    (cd /mnt/c 2> /dev/null || cd /
        RB_AGENT_SRC="$(wslpath -w "$stage")" RB_AGENT_DST="$(wslpath -w "$dir")" \
        WSLENV="${WSLENV:+$WSLENV:}RB_AGENT_SRC:RB_AGENT_DST" "$POWERSHELL" -NoProfile -NonInteractive -Command \
        '$s = $env:RB_AGENT_SRC; $d = $env:RB_AGENT_DST; $data = Join-Path $d "data"; $t = Join-Path $data "trust.json"; $keep = $null
         if (Test-Path -LiteralPath $t) { $keep = [IO.File]::ReadAllBytes($t) }
         if (Test-Path -LiteralPath $data) { Remove-Item -LiteralPath $data -Recurse -Force }
         New-Item -ItemType Directory -Force -Path $d | Out-Null
         robocopy $s $d /MIR /NFL /NDL /NJH /NJS /NP | Out-Null
         if ($LASTEXITCODE -ge 8) { exit 1 }
         if ($keep) { [IO.File]::WriteAllBytes($t, $keep) }
         exit 0') || status=$?
    rm -rf "$stage"
    [[ "$status" -eq 0 ]] || die "Windows could not write the dev copy $dir"
}

start() {
    local kind=package path="" profile=dev project="$ROOT/tests/fixtures/agent-project"
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --package) rb_needs_value agent-instance.sh "$1" "${2:-}"; kind=package; path="$(rb_absolute "$2")"; shift 2 ;;
            --app) rb_needs_value agent-instance.sh "$1" "${2:-}"; kind=app; path="$(rb_absolute "$2")"; shift 2 ;;
            --build) kind=build; shift ;;
            --release) profile=release; shift ;;
            --project) rb_needs_value agent-instance.sh "$1" "${2:-}"; project="$(rb_absolute "$2")"; shift 2 ;;
            --code-mode) CODE_MODE=1; shift ;;
            *) echo "agent-instance.sh: unknown argument $1" >&2; usage ;;
        esac
    done
    [[ "$profile" == dev || "$kind" == build ]] || die "--release goes with --build" 2
    project="$(project_dir "$project")"
    local dir app running
    dir="$(dev_dir)"
    running="$(processes "$dir")"
    [[ -z "$running" ]] || die "rBrowser runs from $dir ($(grep -c . <<< "$running") processes): scripts/agent-instance.sh stop first"
    app="$(source_app "$kind" "$path" "$profile")"
    if mkdir -p "$dir" 2> /dev/null && [[ -w "$dir" ]]; then
        stage_here "$app" "$dir" "$project"
    else
        # C: mounted read-only in WSL: staged in WSL, copied by Windows itself.
        stage_through_windows "$app" "$dir" "$project"
    fi
    [[ "$kind" != package ]] || rm -rf "$(dirname "$app")"
    local exe_win project_win cwd=/mnt/c
    exe_win="$(wslpath -w "$dir/rbrowser.exe")"
    project_win="$(wslpath -w "$project")"
    [[ -d "$cwd" ]] || cwd=/
    echo "==> starting the agent instance on $project_win"
    LAUNCHED=1
    # `start "" /min`: detached on the Windows side, minimized; --background: without the focus.
    (cd "$cwd" && setsid "$CMD" /d /c start "" /min "$exe_win" --dev-mcp --install-all-bundled-plugins \
        --background --project "$project_win" > /dev/null 2>&1 < /dev/null &)
    local step timeout="${RB_AGENT_START_TIMEOUT:-120}" pid
    for ((step = 0; step < timeout; step++)); do
        pid="$(instance_pids "$dir" | head -n 1)"
        if [[ -n "$pid" ]]; then
            echo "==> the agent instance runs (pid $pid); MCP: scripts/agent-instance.sh mcp"
            return 0
        fi
        sleep 1
    done
    echo "!! no MCP instance file in $dir/data/local/mcp after ${timeout} s: see $dir/data/local/logs/rbrowser.log" >&2
    return 1
}

runner() { rb_e2e_runner "${RB_AGENT_RUNNER:-}" node "$ROOT/tests/e2e/acceptance/run.ts" "$@"; }

prepare_node() {
    [[ -z "${RB_AGENT_RUNNER:-}" ]] || return 0
    rb_use_pinned_node "$ROOT" || exit 2
    rb_npm_install_if_stale "$ROOT/tests/e2e" || exit 2
}

run() {
    [[ $# -gt 0 && "${1:0:2}" != "--" ]] || die "agent-instance.sh run: name the scenarios (RB-099-28,...); list shows them" 2
    local scenarios="$1" keep=0 out=/var/tmp/rbrowser-session/acceptance start_args=() project="$ROOT/tests/fixtures/agent-project"
    shift
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --keep) keep=1; shift ;;
            --out) rb_needs_value agent-instance.sh "$1" "${2:-}"; out="$(rb_absolute "$2")"; shift 2 ;;
            --project) rb_needs_value agent-instance.sh "$1" "${2:-}"; project="$(rb_absolute "$2")"; start_args+=("$1" "$project"); shift 2 ;;
            --package|--app) rb_needs_value agent-instance.sh "$1" "${2:-}"; start_args+=("$1" "$(rb_absolute "$2")"); shift 2 ;;
            --build|--release|--code-mode) start_args+=("$1"); shift ;;
            *) echo "agent-instance.sh: unknown argument $1" >&2; usage ;;
        esac
    done
    prepare_node
    runner --list > /dev/null
    local status=0 dir
    dir="$(dev_dir)"
    project="$(project_dir "$project")"
    # A start that fails after it launched the app leaves nothing running either; a start refused
    # before (the dev copy runs already - perhaps a person's own run-windows.sh) stops nothing.
    trap '[[ "$LAUNCHED" == 0 ]] || stop || true' EXIT
    start "${start_args[@]}"
    set +e
    runner --scenario "$scenarios" --app "$dir" --project "$project" --out "$out"
    status=$?
    set -e
    trap - EXIT
    if [[ "$keep" == 0 ]]; then
        stop || status=1
    else
        echo "==> --keep: the agent instance runs on; scripts/agent-instance.sh stop ends it"
    fi
    return "$status"
}

mcp() {
    local dir project_win bridge
    dir="$(dev_dir)"
    bridge="$dir/rbrowser.com"
    [[ -f "$bridge" ]] || bridge="$dir/rbrowser.exe"
    [[ -f "$bridge" ]] || die "no dev copy in $dir: scripts/agent-instance.sh start" 3
    local project="$ROOT/tests/fixtures/agent-project"
    if [[ -s "$dir/$MARKER" ]]; then project="$(head -n 1 "$dir/$MARKER")"; fi
    project_win="$(wslpath -w "$project")"
    exec "$bridge" mcp --project "$project_win"
}

[[ $# -gt 0 ]] || usage
command="$1"
shift
case "$command" in
    start) start "$@" ;;
    run) run "$@" ;;
    stop) [[ $# -eq 0 ]] || usage; stop ;;
    status) [[ $# -eq 0 ]] || usage; status ;;
    mcp) [[ $# -eq 0 ]] || usage; mcp ;;
    list) [[ $# -eq 0 ]] || usage; prepare_node; runner --list ;;
    -h|--help) usage ;;
    *) echo "agent-instance.sh: unknown command $command" >&2; usage ;;
esac
