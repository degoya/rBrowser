# shellcheck shell=bash
#
# What the scripts that stage and drive a built rBrowser share (RB-100-54):
# scripts/e2e-windows.sh, scripts/e2e-linux.sh and scripts/agent-instance.sh.
#
#   source "$ROOT/scripts/lib/e2e.sh"
#   rb_needs_value e2e-linux.sh "$1" "${2:-}"      # an option's value, else exit 2
#   path="$(rb_absolute "$2")"                     # read against the caller's folder
#   rb_e2e_runner "${RB_E2E_RUNNER:-}" node tests/e2e/run.ts "$@"
#   local_app="$(rb_windows_local_appdata 0)"      # %LOCALAPPDATA% as this shell sees it
#   rb_e2e_stage_dir "$dest" "<hint>"              # named rbrowser-e2e*, writable
#   rb_e2e_copy_app "$app" "$dest/app"             # an app folder, copied fresh
#
# Tests: scripts/tests/e2e.sh; the scripts' own tests drive them.

# Exits 2, naming script $1 and option $2, when the value $3 is empty or another option.
rb_needs_value() {
    [[ -n "${3:-}" && "${3:0:2}" != "--" ]] || { echo "$1: $2 needs a value" >&2; exit 2; }
}

# The path $1 the caller gave, read against the caller's folder (the scripts work from $ROOT).
rb_absolute() {
    case "$1" in
        /*) printf '%s\n' "$1" ;;
        *) printf '%s\n' "$PWD/$1" ;;
    esac
}

# Runs the runner with the arguments $4...: the override $1 when set - a command line of a test,
# split on purpose - else program $2 with script $3.
rb_e2e_runner() {
    local override="$1" program="$2" script="$3"
    shift 3
    if [[ -n "$override" ]]; then
        # shellcheck disable=SC2086  # a command line of the test, split on purpose
        $override "$@"
    else
        "$program" "$script" "$@"
    fi
}

# %LOCALAPPDATA% of the Windows user as this shell sees it: with $1 = 1 (Git Bash on Windows)
# from the environment, else (WSL) read through cmd.exe - $2, else found on PATH or at its place
# under /mnt/c - and turned into a WSL path. A failure says why.
rb_windows_local_appdata() {
    local native="$1" cmd="${2:-}" local_app
    if [[ "$native" == 1 ]]; then
        [[ -n "${LOCALAPPDATA:-}" ]] || { echo "!! LOCALAPPDATA is not set: --native runs on Windows" >&2; return 1; }
        cygpath -u "$LOCALAPPDATA"
        return
    fi
    [[ -n "$cmd" ]] || cmd="$(command -v cmd.exe || echo /mnt/c/Windows/System32/cmd.exe)"
    if ! command -v wslpath > /dev/null 2>&1 || [[ ! -e "$cmd" ]]; then
        echo "!! wslpath or cmd.exe not found: this needs WSL (or --native on Windows)" >&2
        return 1
    fi
    # From /mnt/c, so cmd.exe does not warn about a UNC working folder; stdin from /dev/null, so
    # cmd.exe does not swallow the caller's (the MCP client's first message to the bridge).
    local_app="$(cd /mnt/c && "$cmd" /d /c 'echo %LOCALAPPDATA%' 2> /dev/null < /dev/null | tr -d '\r')"
    if [[ -z "$local_app" || "$local_app" == "%LOCALAPPDATA%" ]]; then
        echo "!! could not read %LOCALAPPDATA% through cmd.exe" >&2
        return 1
    fi
    wslpath -u "$local_app"
}

# Fails, saying why, unless the staging folder $1 is named rbrowser-e2e* and can be written; $2 is
# a hint added to the failure to write.
rb_e2e_stage_dir() {
    local dest="$1" hint="${2:-}"
    if [[ "$(basename "$dest")" != rbrowser-e2e* ]]; then
        echo "!! the staging folder must be named rbrowser-e2e*: $dest" >&2
        return 1
    fi
    if ! mkdir -p "$dest" 2> /dev/null || [[ ! -w "$dest" ]]; then
        echo "!! $dest is not writable${hint:+ ($hint)}" >&2
        return 1
    fi
}

# Copies the app folder $1 into folder $2, which is emptied first.
rb_e2e_copy_app() {
    local app="$1" folder="$2"
    echo "==> copying $app to $folder"
    rm -rf "$folder"
    mkdir -p "$folder"
    cp -r "$app/." "$folder/"
}
