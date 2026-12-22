#!/usr/bin/env bash
#
# scripts/agent-instance.sh (RB-099-33) without Windows: the usage errors, the project and dev
# copy it refuses, the staging of an app folder and a package into the dev copy (the portable
# marker, the emptied data folder, the seeded settings without MCP), the command line the app
# gets (--dev-mcp, minimized, without the focus), the refusal to start over a running copy, and
# a stop that ends only processes from the dev copy - a stale instance file's PID that runs from
# elsewhere is never named. cmd.exe, powershell.exe, taskkill.exe and wslpath are fakes on PATH;
# the fake app "runs" as PIDs in a file; the acceptance runner is a fake (RB_AGENT_RUNNER).
#
#   scripts/tests/agent-instance.sh
# shellcheck disable=SC2016  # single-quoted on purpose: expect_true evaluates them
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT

# shellcheck source=lib/expect.sh
source "$ROOT/scripts/tests/lib/expect.sh"

SCRIPT="$ROOT/scripts/agent-instance.sh"
BIN="$SCRATCH/bin"
mkdir -p "$BIN"
export FAKE="$SCRATCH"
export RB_AGENT_DEV_DIR="$SCRATCH/AppData/Local/rbrowser-dev"
export RB_AGENT_START_TIMEOUT=5 RB_AGENT_STOP_GRACE=2 RB_AGENT_KILL_WAIT=2
export PATH="$BIN:$PATH"

# wslpath: a Linux path as C:<path with backslashes>; -u gives it back.
cat > "$BIN/wslpath" << 'EOF'
#!/usr/bin/env bash
case "$1" in
    -w) printf 'C:%s\n' "${2//\//\\}" ;;
    -u) printf '%s\n' "$2" ;;
esac
EOF
# cmd.exe: logs its arguments; `start` runs the fake app - PIDs 4242 (the instance) and 4243 (a
# child) from the dev copy, and its instance file - unless FAKE_NO_START.
cat > "$BIN/cmd.exe" << 'EOF'
#!/usr/bin/env bash
echo "$*" >> "$FAKE/cmd.log"
# `echo %LOCALAPPDATA%` (the dev copy without RB_AGENT_DEV_DIR): like the real cmd.exe it reads
# what its stdin holds - the line an MCP client sent the bridge, unless the caller gave it none.
if [[ "$*" == *"%LOCALAPPDATA%"* ]]; then
    read -r -t 1 _ || true
    printf '%s\r\n' "$FAKE_LOCALAPPDATA"
    exit 0
fi
if [[ " $* " == *" start "* && -z "${FAKE_NO_START:-}" ]]; then
    printf '4242\n4243\n' >> "$FAKE/procs"
    mkdir -p "$RB_AGENT_DEV_DIR/data/local/mcp"
    printf '{"version": 1, "pid": 4242, "port": 1, "token": "%s", "project": "x"}\n' "$(printf 'a%.0s' {1..64})" \
        > "$RB_AGENT_DEV_DIR/data/local/mcp/project.json"
fi
EOF
# powershell.exe: the PIDs running from the folder it is given over WSLENV.
cat > "$BIN/powershell.exe" << 'EOF'
#!/usr/bin/env bash
echo "${RB_AGENT_DIR_WIN:-}" >> "$FAKE/powershell.log"
# One PID a line, with Windows line ends.
[[ -f "$FAKE/procs" ]] && sed 's/$/\r/' "$FAKE/procs"
exit 0
EOF
# taskkill.exe: logs; /T ends the instance's tree (every PID) unless FAKE_STUCK; /F ends one.
cat > "$BIN/taskkill.exe" << 'EOF'
#!/usr/bin/env bash
echo "$*" >> "$FAKE/taskkill.log"
[[ -z "${FAKE_STUCK:-}" ]] || exit 0
pid="$2"
if [[ "$*" == *"/F"* ]]; then
    grep -vx "$pid" "$FAKE/procs" > "$FAKE/procs.new" || true
    mv "$FAKE/procs.new" "$FAKE/procs"
elif [[ "$pid" == 4242 && -z "${FAKE_IGNORE_CLOSE:-}" ]]; then
    : > "$FAKE/procs"
fi
EOF
cat > "$SCRATCH/runner.sh" << 'EOF'
#!/usr/bin/env bash
echo "runner: $*"
[[ "$1" == --list ]] && exit 0
exit "${FAKE_EXIT:-0}"
EOF
chmod +x "$BIN"/*
export RB_AGENT_RUNNER="bash $SCRATCH/runner.sh"

app="$SCRATCH/built"
mkdir -p "$app/locales"
: > "$app/rbrowser.exe"
: > "$app/locales/en-US.pak"
fixture="$ROOT/tests/fixtures/agent-project"
reset() { rm -rf "$RB_AGENT_DEV_DIR" "$FAKE/procs" "$FAKE"/*.log; }

run_status "$SCRIPT"
expect_status "no command is a usage error" 2
run_status "$SCRIPT" launch
expect_status "an unknown command" 2
expect_output "it names it" "unknown command launch"

run_status "$SCRIPT" start --app "$app" --project "$SCRATCH"
expect_status "a project outside tests/fixtures/ is refused" 2
expect_output "it says where it must lie" "must lie below $ROOT/tests/fixtures/"
run_status "$SCRIPT" start --app "$app" --project "$ROOT/tests/fixtures/../../crates"
expect_status "a path that climbs out of tests/fixtures/ is refused" 2
run_status "$SCRIPT" start --app "$app" --project "$ROOT/tests/fixtures/none-such"
expect_status "a missing project folder" 2
run_status "$SCRIPT" start --app "$SCRATCH/none"
expect_status "an app folder without rbrowser.exe" 2
expect_output "it names what is missing" "holds no rbrowser.exe"
run_status "$SCRIPT" start --app "$app" --release
expect_status "--release without --build" 2
RB_AGENT_DEV_DIR="$SCRATCH/AppData/Local/rbrowser" run_status "$SCRIPT" start --app "$app"
expect_status "a dev copy of another name is refused" 2
expect_output "it names the name" "must be named rbrowser-dev"
expect_true "nothing was started" '[[ ! -f "$FAKE/cmd.log" ]]'

reset
mkdir -p "$RB_AGENT_DEV_DIR/data/local/logs"
printf '{"workspaces": ["granted once"]}\n' > "$RB_AGENT_DEV_DIR/data/trust.json"
: > "$RB_AGENT_DEV_DIR/data/local/logs/rbrowser.log"
# A package of an earlier start left a plugin the new one no longer ships (RB-100-46: the older
# console-0.1.0 loaded beside console-0.2.0 and the acceptance measured the old plugin).
mkdir -p "$RB_AGENT_DEV_DIR/plugins"
: > "$RB_AGENT_DEV_DIR/plugins/console-0.1.0.rbplugin"
run_status "$SCRIPT" start --app "$app"
expect_status "a start from an app folder" 0
expect_true "nothing of an earlier package stays in the dev copy" '[[ ! -e "$RB_AGENT_DEV_DIR/plugins/console-0.1.0.rbplugin" ]]'
expect "the trust a person granted once stays" '{"workspaces": ["granted once"]}' "$(cat "$RB_AGENT_DEV_DIR/data/trust.json")"
expect_true "the rest of data is emptied" '[[ ! -e "$RB_AGENT_DEV_DIR/data/local/logs/rbrowser.log" ]]'
expect "the marker names the project" "$fixture" "$(cat "$RB_AGENT_DEV_DIR/.rbrowser-agent")"
expect_output "it names the instance's pid" "the agent instance runs (pid 4242)"
expect_true "the app is copied into the dev copy" '[[ -f "$RB_AGENT_DEV_DIR/locales/en-US.pak" ]]'
expect_true "the portable mode is on" '[[ -f "$RB_AGENT_DEV_DIR/portable" ]]'
expect_true "the dev copy carries the marker" '[[ -f "$RB_AGENT_DEV_DIR/.rbrowser-agent" ]]'
expect_true "the settings are seeded without the wizard and updates" \
    'grep -q "\"firstRunWizard\": false" "$RB_AGENT_DEV_DIR/data/settings.json" && grep -q "\"updates\": {\"enabled\": false}" "$RB_AGENT_DEV_DIR/data/settings.json"'
expect_true "MCP and trust are never seeded" \
    '! grep -qi "mcp\|trust" "$RB_AGENT_DEV_DIR/data/settings.json"'
fixture_win="C:${fixture//\//\\}"
expect_true "the app gets --dev-mcp on the fixture project, minimized and in the background" \
    'grep -qF -- "/min C:${RB_AGENT_DEV_DIR//\//\\}\\rbrowser.exe --dev-mcp --install-all-bundled-plugins --background --project $fixture_win" "$FAKE/cmd.log"'

: > "$RB_AGENT_DEV_DIR/sentinel"
run_status "$SCRIPT" start --app "$app"
expect_status "a second start over the running copy is refused" 1
expect_output "it says to stop first" "scripts/agent-instance.sh stop first"
expect_true "the dev copy's data stays" '[[ -f "$RB_AGENT_DEV_DIR/data/settings.json" && -f "$RB_AGENT_DEV_DIR/sentinel" ]]'

run_status "$SCRIPT" status
expect_status "status while it runs" 0
expect_output "it counts the processes" "the agent instance runs: 2 processes"
expect_true "the folder went to PowerShell over WSLENV" 'grep -qF "C:${RB_AGENT_DEV_DIR//\//\\}" "$FAKE/powershell.log"'

run_status "$SCRIPT" stop
expect_status "stop" 0
expect_output "nothing is left" "stopped: 0 processes from"
expect "the instance is asked to close, never forced" "/PID 4242 /T" "$(cat "$FAKE/taskkill.log")"

run_status "$SCRIPT" status
expect_status "status with none" 3
run_status "$SCRIPT" stop
expect_status "stop with none" 0
expect_output "it says so" "no process runs from"

# A stale instance file names a PID that runs elsewhere; one child of the dev copy is stuck.
printf '4243\n' > "$FAKE/procs"
printf '{"version": 1, "pid": 999, "port": 1, "token": "x", "project": "x"}\n' \
    > "$RB_AGENT_DEV_DIR/data/local/mcp/project.json"
: > "$FAKE/taskkill.log"
run_status "$SCRIPT" stop
expect_status "a stuck child is forced" 0
expect "only the dev copy's process is named" "/PID 4243 /T /F" "$(cat "$FAKE/taskkill.log")"

printf '4243\n' > "$FAKE/procs"
FAKE_STUCK=1 run_status "$SCRIPT" stop
expect_status "processes that do not end" 1
expect_output "they are named" "still running from"
: > "$FAKE/procs"

reset
FAKE_NO_START=1 RB_AGENT_START_TIMEOUT=1 run_status "$SCRIPT" start --app "$app"
expect_status "an app that never writes its instance file" 1
expect_output "it points at the log" "no MCP instance file"

python3 - "$SCRATCH/rbrowser-1.2.3-windows-x64.zip" << 'PY'
import sys, zipfile
with zipfile.ZipFile(sys.argv[1], "w") as package:
    package.writestr("rbrowser-1.2.3-windows-x64/rbrowser.exe", "")
    package.writestr("rbrowser-1.2.3-windows-x64/rbrowser.com", "")
PY
reset
run_status "$SCRIPT" start --package "$SCRATCH/rbrowser-1.2.3-windows-x64.zip"
expect_status "a start from a package" 0
expect_true "the package's folder is copied into the dev copy itself" \
    '[[ -f "$RB_AGENT_DEV_DIR/rbrowser.com" && ! -e "$RB_AGENT_DEV_DIR/rbrowser-1.2.3-windows-x64" ]]'
"$SCRIPT" stop > /dev/null
run_status "$SCRIPT" start --package "$SCRATCH/missing.zip"
expect_status "a missing package" 2
expect_output "it names how to make one" "scripts/package-windows.sh makes it"

reset
run_status "$SCRIPT" run
expect_status "run without scenarios" 2
run_status "$SCRIPT" run RB-099-28 --app "$app" --out "$SCRATCH/evidence"
expect_status "a run that passes" 0
expect_output "the runner gets the scenarios, the dev copy and the project" \
    "runner: --scenario RB-099-28 --app $RB_AGENT_DEV_DIR --project $fixture --out $SCRATCH/evidence"
expect_output "the instance is stopped after it" "stopped: 0 processes from"
FAKE_EXIT=1 run_status "$SCRIPT" run RB-099-28 --app "$app"
expect_status "a failed scenario is exit 1" 1
expect_true "and the instance is stopped all the same" '[[ ! -s "$FAKE/procs" ]]'
run_status "$SCRIPT" run RB-099-28 --app "$app" --keep
expect_status "--keep" 0
expect_output "it leaves the instance running" "--keep: the agent instance runs on"
"$SCRIPT" stop > /dev/null
FAKE_NO_START=1 RB_AGENT_START_TIMEOUT=1 run_status "$SCRIPT" run RB-099-28 --app "$app"
expect_status "a run whose start fails" 1
expect_true "the runner never ran" '! grep -q "runner: --scenario" <<< "$output"'

# --code-mode (RB-100-69): code mode seeded into the dev copy's own settings, trust still not.
reset
run_status "$SCRIPT" start --app "$app" --code-mode
expect_status "a start with --code-mode" 0
expect_true "code mode is seeded" \
    'python3 -I -c "import json,sys; d=json.load(open(sys.argv[1])); sys.exit(0 if d[\"mcp\"][\"scripts\"][\"enabled\"] is True and d[\"ui\"][\"firstRunWizard\"] is False else 1)" "$RB_AGENT_DEV_DIR/data/settings.json"'
expect_true "trust is still never seeded" '! grep -qi "trust" "$RB_AGENT_DEV_DIR/data/settings.json"'
"$SCRIPT" stop > /dev/null
run_status "$SCRIPT" run RB-100-69 --app "$app" --code-mode
expect_status "run passes --code-mode to its start" 0
expect_true "the run's instance has code mode" 'grep -q "\"scripts\": {\"enabled\": true}" "$RB_AGENT_DEV_DIR/data/settings.json"'
run_status "$SCRIPT" start --app "$app"
expect_status "a start without it after one with it" 0
expect_true "code mode is gone again" '! grep -qi "mcp" "$RB_AGENT_DEV_DIR/data/settings.json"'
"$SCRIPT" stop > /dev/null

# The dev copy runs already - a person's own run-windows.sh instance, say: run refuses to start
# and stops nothing.
printf '7000\n7001\n' > "$FAKE/procs"
rm -f "$FAKE/taskkill.log"
run_status "$SCRIPT" run RB-099-28 --app "$app"
expect_status "a run over a running dev copy is refused" 1
expect_output "it says to stop first" "scripts/agent-instance.sh stop first"
expect "its processes are left running" "7000 7001" "$(tr '\n' ' ' < "$FAKE/procs" | sed 's/ $//')"
expect_true "nothing was killed" '[[ ! -f "$FAKE/taskkill.log" ]]'
: > "$FAKE/procs"

reset
run_status "$SCRIPT" mcp
expect_status "mcp without a dev copy" 3
mkdir -p "$RB_AGENT_DEV_DIR"
printf '#!/usr/bin/env bash\necho "bridge: $*"\nline=""; read -r -t 1 line || true; echo "stdin: $line"\n' > "$RB_AGENT_DEV_DIR/rbrowser.com"
chmod +x "$RB_AGENT_DEV_DIR/rbrowser.com"
run_status "$SCRIPT" mcp
expect_status "mcp through the dev copy's bridge" 0
expect_output "on the agent project" "bridge: mcp --project $fixture_win"
# Reading %LOCALAPPDATA% runs cmd.exe from /mnt/c, which only WSL has.
if [[ -d /mnt/c ]]; then
    output="$(printf '%s\n' '{"first":"message"}' | env -u RB_AGENT_DEV_DIR FAKE_LOCALAPPDATA="$SCRATCH/AppData/Local" "$SCRIPT" mcp 2>&1)"
    expect_output "the client's first message reaches the bridge" 'stdin: {"first":"message"}'
else
    ok "no /mnt/c here: the first message through cmd.exe is WSL's to check"
fi

reset
other="$ROOT/tests/fixtures/lazy-images"
run_status "$SCRIPT" start --app "$app" --project "$other"
expect_status "a start on another fixture project" 0
printf '#!/usr/bin/env bash\necho "bridge: $*"\n' > "$RB_AGENT_DEV_DIR/rbrowser.com"
chmod +x "$RB_AGENT_DEV_DIR/rbrowser.com"
run_status "$SCRIPT" mcp
expect_output "mcp bridges to the project the instance opened" "bridge: mcp --project C:${other//\//\\}"
"$SCRIPT" stop > /dev/null

finish_tests agent-instance
