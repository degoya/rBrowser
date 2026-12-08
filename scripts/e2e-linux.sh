#!/usr/bin/env bash
#
# The end-to-end criteria on Linux (RB-097-05): the same cases as scripts/e2e-windows.sh -
# K1-K12 of docs/roadmap.md, the scroll sync fixture and the milestone smokes (tests/e2e/,
# tests/e2e/README.md) - against the Linux x64 package of scripts/package-linux.sh, or an app
# folder, staged in a folder of its own (${XDG_CACHE_HOME:-~/.cache}/rbrowser-e2e) and run in the
# portable mode with known settings, so a run never touches the person's rBrowser. Everything
# runs on this machine (tests/e2e/run.ts --linux): K6 watches the project with the app's own
# inotify watcher, K7 is `rbrowser mcp` here; there is no WSL part to skip, and the report notes
# the way each of the two took. Without a display (no DISPLAY, no WAYLAND_DISPLAY: the
# ubuntu-24.04 runner of e2e.yml) the run goes under Xvfb (`xvfb-run`). K3's memory comes from
# /proc (scripts/lib/proc-memory.sh, as RB_PERF_MEMORY_CMD of scripts/perf.sh).
#
# Chromium's sandbox must be able to start, as the app checks it (crates/rbrowser/src/
# sandbox_linux.rs): the kernel's user namespaces, or the setuid helper chrome-sandbox. A
# tarball's helper is the user's, so where AppArmor restricts the namespaces (Ubuntu 23.10 and
# later) the run stops first and names the two ways: `--setuid-sandbox` (sudo makes the staged
# helper root's, mode 4755, as the deb and rpm install it) or lifting the restriction
# (`sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0`, the CI runner's way).
#
# Usage:
#   scripts/e2e-linux.sh [--package <tar.gz> | --app <dir>] [--only K4,K10] [--report <path>]
#                        [--keep] [--allow-missing firefox[,webkit]] [--dev-plugins]
#                        [--install-webkit] [--xvfb] [--setuid-sandbox]
#   scripts/e2e-linux.sh --list [--only ...]   # the plan; nothing starts
#
#   --package <tgz>   the package to test (default artifacts/linux/rbrowser-<version>-linux-x64.tar.gz)
#   --app <dir>       an app folder instead (rbrowser and the rest of a package)
#   --only <ids>      only these criteria (K1-K12, SYNC, M7, M9-M12), comma-separated
#   --report <path>   the report JSON (default artifacts/e2e/report.json; report.md beside it)
#   --keep            leave the last app running for a look (not under Xvfb, which ends with the run)
#   --allow-missing   an engine that is not installed skips its criterion instead of failing it
#   --dev-plugins     the package's plugins are unsigned (build-plugins.sh --unsigned): the run's
#                     settings switch plugins.developmentMode on
#   --install-webkit  install WebKit (K11) with the package's sidecar into
#                     ${XDG_STATE_HOME:-~/.local/state}/rBrowser/ms-playwright first, as Update
#                     engines does - the person's own folder, so for a runner (e2e.yml); its system
#                     libraries are the machine's (`npx playwright install-deps webkit`)
#   --xvfb            run under Xvfb even with a display
#   --setuid-sandbox  make the staged chrome-sandbox root's and setuid (sudo) when the user
#                     namespaces are not available
#
# Builds nothing and takes no lock: scripts/package-linux.sh makes the package. Exit: 0 every
# criterion passed, 1 one failed, 2 the run could not start.
# RB_E2E_STAGE_DIR (the staging folder), RB_E2E_RUNNER (instead of `node tests/e2e/run.ts`),
# RB_E2E_XVFB_RUN (instead of `xvfb-run`), RB_E2E_SUDO (instead of `sudo`) and RB_E2E_PROC_SYS
# (instead of /proc/sys) are for scripts/tests/e2e-linux.sh.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=lib/npm.sh
source "$ROOT/scripts/lib/npm.sh"
# shellcheck source=lib/tool-versions.sh
source "$ROOT/scripts/lib/tool-versions.sh"
# shellcheck source=lib/workspace-version.sh
source "$ROOT/scripts/lib/workspace-version.sh"

usage() {
    sed -n '/^# Usage:/,/^# Builds nothing/p' "$0" | sed 's/^# \{0,1\}//' >&2
    exit 2
}

needs_value() {
    [[ -n "${2:-}" && "${2:0:2}" != "--" ]] || { echo "e2e-linux.sh: $1 needs a value" >&2; exit 2; }
}

# A path the caller gave, read against the caller's folder (the script works from $ROOT).
absolute() {
    case "$1" in
        /*) printf '%s\n' "$1" ;;
        *) printf '%s\n' "$PWD/$1" ;;
    esac
}

list=0
xvfb=0
setuid_sandbox=0
package=""
app=""
runner_args=(--linux)
while [[ $# -gt 0 ]]; do
    case "$1" in
        --list) list=1; shift ;;
        --xvfb) xvfb=1; shift ;;
        --setuid-sandbox) setuid_sandbox=1; shift ;;
        --keep) runner_args+=(--keep); shift ;;
        --dev-plugins) runner_args+=(--dev-plugins); shift ;;
        --install-webkit) runner_args+=(--install-webkit); shift ;;
        --only|--allow-missing)
            needs_value "$1" "${2:-}"
            runner_args+=("$1" "$2"); shift 2 ;;
        --report) needs_value "$1" "${2:-}"; runner_args+=("$1" "$(absolute "$2")"); shift 2 ;;
        --package) needs_value "$1" "${2:-}"; package="$(absolute "$2")"; shift 2 ;;
        --app) needs_value "$1" "${2:-}"; app="$(absolute "$2")"; shift 2 ;;
        -h|--help) usage ;;
        *) echo "e2e-linux.sh: unknown argument $1" >&2; usage ;;
    esac
done
if [[ -n "$package" && -n "$app" ]]; then
    echo "e2e-linux.sh: --package and --app exclude each other" >&2
    exit 2
fi
cd "$ROOT"

runner() {
    if [[ -n "${RB_E2E_RUNNER:-}" ]]; then
        # shellcheck disable=SC2086  # a command line of the test, split on purpose
        ${RB_E2E_RUNNER} "$@"
    else
        node tests/e2e/run.ts "$@"
    fi
}

if [[ -z "${RB_E2E_RUNNER:-}" ]]; then
    rb_use_pinned_node "$ROOT" || exit 2
fi
if [[ "$list" == 1 ]]; then
    set +e
    runner --list "${runner_args[@]}"
    exit $?
fi

if [[ "$(uname -s)" != Linux ]]; then
    echo "!! e2e-linux.sh runs the Linux build on Linux (scripts/e2e-windows.sh for Windows)" >&2
    exit 2
fi
if [[ "${EUID:-$(id -u)}" == 0 ]]; then
    echo "!! not as root: Chromium refuses root with its sandbox on; run as a normal user" >&2
    exit 2
fi

# The display: the session's, or Xvfb when there is none (or --xvfb).
xvfb_run=()
if [[ "$xvfb" == 1 || ( -z "${DISPLAY:-}" && -z "${WAYLAND_DISPLAY:-}" ) ]]; then
    read -r -a xvfb_run <<< "${RB_E2E_XVFB_RUN:-xvfb-run}"
    if ! command -v "${xvfb_run[0]}" > /dev/null 2>&1; then
        echo "!! no display and no xvfb-run: install Xvfb (apt install xvfb) or run in a desktop session" >&2
        exit 2
    fi
    # -a: the first free display; a screen wide enough for the grids of the fixtures.
    xvfb_run+=(-a -s "-screen 0 2560x1440x24")
    if [[ " ${runner_args[*]} " == *" --keep "* ]]; then
        echo "!! --keep has nothing to keep under Xvfb: the display ends with the run (use a desktop session)" >&2
        exit 2
    fi
fi

stage_dir() {
    if [[ -n "${RB_E2E_STAGE_DIR:-}" ]]; then
        echo "$RB_E2E_STAGE_DIR"
        return
    fi
    local cache="${XDG_CACHE_HOME:-}"
    [[ -n "$cache" ]] || cache="${HOME:?HOME is not set}/.cache"
    echo "$cache/rbrowser-e2e"
}

dest="$(stage_dir)" || exit 2
if [[ "$(basename "$dest")" != rbrowser-e2e* ]]; then
    echo "!! the staging folder must be named rbrowser-e2e*: $dest" >&2
    exit 2
fi
if ! mkdir -p "$dest" 2> /dev/null || [[ ! -w "$dest" ]]; then
    echo "!! $dest is not writable" >&2
    exit 2
fi

# Unpacks the tarball $1 into folder $2 and prints its one top folder, which is emptied first. A
# tarball with more than one top folder, or a member that leaves it, is refused; tarfile's `data`
# filter drops setuid bits and links out of the folder.
untar() {
    python3 -I - "$1" "$2" << 'PY'
import os
import shutil
import sys
import tarfile

archive, target = sys.argv[1], sys.argv[2]
with tarfile.open(archive, "r:gz") as package:
    names = package.getnames()
    tops = {name.split("/", 1)[0] for name in names}
    if len(tops) != 1 or any(name.startswith("/") or ".." in name.split("/") for name in names):
        sys.exit(f"!! {archive} is no package: one top folder, no member outside it")
    folder = os.path.join(target, tops.pop())
    shutil.rmtree(folder, ignore_errors=True)
    package.extractall(target, filter="data")
print(folder)
PY
}

if [[ -n "$app" ]]; then
    [[ -f "$app/rbrowser" && -x "$app/rbrowser" ]] \
        || { echo "!! $app holds no executable rbrowser" >&2; exit 2; }
    folder="$dest/app"
    echo "==> copying $app to $folder"
    rm -rf "$folder"
    mkdir -p "$folder"
    cp -r "$app/." "$folder/"
else
    [[ -n "$package" ]] || package="$ROOT/artifacts/linux/rbrowser-$(rb_workspace_version < Cargo.toml)-linux-x64.tar.gz"
    if [[ ! -f "$package" ]]; then
        echo "!! no package $package: scripts/package-linux.sh makes it (or name one with --package, an app folder with --app)" >&2
        exit 2
    fi
    echo "==> unpacking $package into $dest"
    folder="$(untar "$package" "$dest")" || exit 2
fi
# What tests/e2e/lib/app.ts requires before it empties the folder's data/.
: > "$folder/.rbrowser-e2e"

# Which sandbox Chromium will find, as crates/rbrowser/src/sandbox_linux.rs's `verdict` decides:
# namespaces, setuid-helper, apparmor-restricted or unavailable.
sandbox_verdict() {
    local sys="${RB_E2E_PROC_SYS:-/proc/sys}" helper="$folder/chrome-sandbox"
    local clone max restrict owner mode namespaces=1 setuid=0
    clone="$(cat "$sys/kernel/unprivileged_userns_clone" 2> /dev/null || true)"
    max="$(cat "$sys/user/max_user_namespaces" 2> /dev/null || true)"
    restrict="$(cat "$sys/kernel/apparmor_restrict_unprivileged_userns" 2> /dev/null || true)"
    [[ "${clone//[[:space:]]/}" != 0 && "${max//[[:space:]]/}" != 0 ]] || namespaces=0
    if [[ -f "$helper" ]] && read -r owner mode < <(stat -c '%u %a' "$helper" 2> /dev/null); then
        # Root's, setuid, writable by root alone.
        if [[ "$owner" == 0 ]] && (((8#$mode & 8#4000) != 0 && (8#$mode & 8#022) == 0)); then
            setuid=1
        fi
    fi
    if [[ "$namespaces" == 1 && "${restrict//[[:space:]]/}" != 1 ]]; then
        echo namespaces
    elif [[ "$setuid" == 1 ]]; then
        echo setuid-helper
    elif [[ "$namespaces" == 1 ]]; then
        echo apparmor-restricted
    else
        echo unavailable
    fi
}

verdict="$(sandbox_verdict)"
if [[ "$verdict" != namespaces && "$verdict" != setuid-helper && "$setuid_sandbox" == 1 ]]; then
    [[ -f "$folder/chrome-sandbox" ]] || { echo "!! $folder has no chrome-sandbox to make setuid" >&2; exit 2; }
    read -r -a sudo <<< "${RB_E2E_SUDO:-sudo}"
    echo "==> making $folder/chrome-sandbox root's and setuid (sudo)"
    if ! "${sudo[@]}" chown root:root "$folder/chrome-sandbox" \
        || ! "${sudo[@]}" chmod 4755 "$folder/chrome-sandbox"; then
        echo "!! sudo could not make chrome-sandbox setuid" >&2
        exit 2
    fi
    verdict="$(sandbox_verdict)"
fi
case "$verdict" in
    namespaces|setuid-helper) echo "==> the Chromium sandbox: $verdict" ;;
    *)
        echo "!! the Chromium sandbox cannot start here ($verdict): the user namespaces are off or" >&2
        echo "   restricted (AppArmor) and $folder/chrome-sandbox is not root's and setuid. Either" >&2
        echo "   --setuid-sandbox (sudo chown root:root and chmod 4755 on the staged helper) or" >&2
        echo "   sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0 (until the next boot)." >&2
        exit 2
        ;;
esac

# K3's memory sample: the Linux app's processes from /proc, not PowerShell.
memory_cmd="bash '$ROOT/scripts/lib/proc-memory.sh'"
export RB_PERF_MEMORY_CMD="${RB_PERF_MEMORY_CMD:-$memory_cmd}"

if [[ -z "${RB_E2E_RUNNER:-}" ]]; then
    rb_npm_install_if_stale "$ROOT/tests/e2e" || exit 2
fi
echo "==> end-to-end run against $folder${xvfb_run[*]:+ (under Xvfb)}"
set +e
if ((${#xvfb_run[@]})); then
    # shellcheck disable=SC2086  # a command line of the test, split on purpose
    "${xvfb_run[@]}" ${RB_E2E_RUNNER:-node tests/e2e/run.ts} --app "$folder" "${runner_args[@]}"
else
    runner --app "$folder" "${runner_args[@]}"
fi
status=$?
set -e
exit "$status"
