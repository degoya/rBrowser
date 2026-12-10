#!/usr/bin/env bash
#
# scripts/lib/e2e.sh (RB-100-54), what e2e-windows.sh, e2e-linux.sh and agent-instance.sh share:
# an option's value, a path read against the caller's folder, the runner and its override,
# %LOCALAPPDATA% read through a stand-in cmd.exe and wslpath, the staging folder's checks and the
# copy of an app folder. Their own tests drive the scripts.
#
# Compiles nothing: check.sh --preflight runs it.
#
#   scripts/tests/e2e.sh
# shellcheck disable=SC2016  # single-quoted on purpose: expect_true evaluates them
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT

# shellcheck source=lib/expect.sh
source "$ROOT/scripts/tests/lib/expect.sh"

# Runs snippet $1 with the library sourced; the rest are its arguments.
lib() {
    local snippet="$1"
    shift
    bash -c 'set -euo pipefail; source "$RB_ROOT/scripts/lib/e2e.sh"; '"$snippet" _ "$@"
}
export RB_ROOT="$ROOT"

run_status lib 'rb_needs_value e2e-x.sh --only ""; echo after'
expect_status "a missing value exits 2" 2
expect_output "it names the script and the option" "e2e-x.sh: --only needs a value"
run_status lib 'rb_needs_value e2e-x.sh --only --keep; echo after'
expect_status "another option is no value" 2
run_status lib 'rb_needs_value e2e-x.sh --only K4; echo after'
expect_status "a value passes" 0
expect_output "and the script goes on" "after"

expect "an absolute path stays" "/a/b" "$(lib 'rb_absolute "$1"' /a/b)"
expect "a relative path is the caller's" "$SCRATCH/rel/x" "$(cd "$SCRATCH" && lib 'rb_absolute "$1"' rel/x)"

printf '%s\n' '#!/usr/bin/env bash' 'echo "fake: $*"' > "$SCRATCH/fake.sh"
run_status lib 'rb_e2e_runner "" echo "the script" --app "a b"'
expect_output "without an override, program and script" "the script --app a b"
run_status lib 'rb_e2e_runner "bash $1" node never.ts --list' "$SCRATCH/fake.sh"
expect_output "the override is a command line, split" "fake: --list"

# %LOCALAPPDATA%: a stand-in cmd.exe and wslpath on PATH.
BIN="$SCRATCH/bin"
mkdir -p "$BIN"
printf '%s\n' '#!/usr/bin/env bash' 'printf "%s\r\n" "${FAKE_LOCALAPPDATA-C:\\Users\\t\\AppData\\Local}"' > "$BIN/cmd.exe"
printf '%s\n' '#!/usr/bin/env bash' 'echo "/mnt/c/Users/t/AppData/Local"' > "$BIN/wslpath"
chmod +x "$BIN/cmd.exe" "$BIN/wslpath"
if [[ -d /mnt/c ]]; then
    run_status env PATH="$BIN:$PATH" bash -c 'source "$RB_ROOT/scripts/lib/e2e.sh"; rb_windows_local_appdata 0 "$1"' _ "$BIN/cmd.exe"
    expect_status "WSL: read through cmd.exe" 0
    expect_output "and made a WSL path" "/mnt/c/Users/t/AppData/Local"
    run_status env PATH="$BIN:$PATH" FAKE_LOCALAPPDATA="%LOCALAPPDATA%" \
        bash -c 'source "$RB_ROOT/scripts/lib/e2e.sh"; rb_windows_local_appdata 0 "$1"' _ "$BIN/cmd.exe"
    expect_status "an unexpanded variable is a failure" 1
    expect_output "it says so" "could not read %LOCALAPPDATA% through cmd.exe"
else
    ok "WSL: no /mnt/c here, the cmd.exe read is skipped"
fi
run_status lib 'rb_windows_local_appdata 0 "$1"' "$SCRATCH/no-cmd.exe"
expect_status "without cmd.exe" 1
expect_output "it names what is missing" "wslpath or cmd.exe not found"
run_status env -u LOCALAPPDATA bash -c 'source "$RB_ROOT/scripts/lib/e2e.sh"; rb_windows_local_appdata 1'
expect_status "native without LOCALAPPDATA" 1
expect_output "it says so" "LOCALAPPDATA is not set"

run_status lib 'rb_e2e_stage_dir "$1"' "$SCRATCH/elsewhere"
expect_status "a staging folder of another name is refused" 1
expect_output "it names the rule" "must be named rbrowser-e2e*"
run_status lib 'rb_e2e_stage_dir "$1"' "$SCRATCH/rbrowser-e2e-x"
expect_status "a rbrowser-e2e folder is made" 0
expect_true "it exists" '[[ -d "$SCRATCH/rbrowser-e2e-x" ]]'
: > "$SCRATCH/rbrowser-e2e-file"
run_status lib 'rb_e2e_stage_dir "$1" "a hint"' "$SCRATCH/rbrowser-e2e-file"
expect_status "a folder that cannot be made" 1
expect_output "the hint goes with it" "is not writable (a hint)"

app="$SCRATCH/app"
mkdir -p "$app/locales"
: > "$app/rbrowser"
: > "$app/locales/en-US.pak"
mkdir -p "$SCRATCH/rbrowser-e2e-x/app"
: > "$SCRATCH/rbrowser-e2e-x/app/stale"
run_status lib 'rb_e2e_copy_app "$1" "$2"' "$app" "$SCRATCH/rbrowser-e2e-x/app"
expect_status "the app is copied" 0
expect_true "with its folders" '[[ -f "$SCRATCH/rbrowser-e2e-x/app/locales/en-US.pak" ]]'
expect_true "and nothing of the last copy" '[[ ! -e "$SCRATCH/rbrowser-e2e-x/app/stale" ]]'

finish_tests "e2e"
