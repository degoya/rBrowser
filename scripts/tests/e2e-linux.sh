#!/usr/bin/env bash
#
# scripts/e2e-linux.sh (RB-097-05) without a Linux build: the usage errors, the staging of an app
# folder and of a package tarball into the staging folder (RB_E2E_STAGE_DIR) with the marker
# tests/e2e/lib/app.ts requires, the sandbox check against a fake /proc/sys (RB_E2E_PROC_SYS) and
# --setuid-sandbox's sudo (RB_E2E_SUDO, a fake), Xvfb without a display (RB_E2E_XVFB_RUN, a fake),
# the arguments the runner gets and its exit code passed on - the runner is a fake
# (RB_E2E_RUNNER). Then scripts/lib/proc-memory.sh on a fake /proc (RB_PROC_ROOT), and the plan
# of `--list` with the real runner when node is there.
#
#   scripts/tests/e2e-linux.sh
# shellcheck disable=SC2016  # single-quoted on purpose: expect_true evaluates them
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT

# shellcheck source=lib/expect.sh
source "$ROOT/scripts/tests/lib/expect.sh"

SCRIPT="$ROOT/scripts/e2e-linux.sh"

# The fake runner: prints its arguments, exits with FAKE_EXIT.
cat > "$SCRATCH/runner.sh" << 'EOF'
#!/usr/bin/env bash
echo "runner: $*"
exit "${FAKE_EXIT:-0}"
EOF
# The fake xvfb-run: says so, then runs the rest after its own options.
cat > "$SCRATCH/xvfb.sh" << 'EOF'
#!/usr/bin/env bash
echo "xvfb: $1 $2 $3"
shift 3
exec "$@"
EOF
# The fake sudo: records the command, does nothing.
cat > "$SCRATCH/sudo.sh" << 'EOF'
#!/usr/bin/env bash
echo "sudo: $*" >> "$SUDO_LOG"
exit "${FAKE_SUDO_EXIT:-0}"
EOF
export RB_E2E_RUNNER="bash $SCRATCH/runner.sh"
export RB_E2E_STAGE_DIR="$SCRATCH/rbrowser-e2e"
export RB_E2E_XVFB_RUN="bash $SCRATCH/xvfb.sh"
export RB_E2E_SUDO="bash $SCRATCH/sudo.sh"
export SUDO_LOG="$SCRATCH/sudo.log"
export DISPLAY=:99
unset WAYLAND_DISPLAY

# A kernel whose user namespaces Chromium may take, and one where AppArmor restricts them.
proc_sys() {
    local dir="$SCRATCH/sys-$1"
    mkdir -p "$dir/kernel" "$dir/user"
    echo "$2" > "$dir/kernel/apparmor_restrict_unprivileged_userns"
    echo 63000 > "$dir/user/max_user_namespaces"
    echo "$dir"
}
open_sys="$(proc_sys open 0)"
restricted_sys="$(proc_sys restricted 1)"
export RB_E2E_PROC_SYS="$open_sys"

app="$SCRATCH/built"
mkdir -p "$app/locales"
printf '#!/bin/sh\n' > "$app/rbrowser"
chmod 755 "$app/rbrowser"
: > "$app/chrome-sandbox"
: > "$app/locales/en-US.pak"

run_status "$SCRIPT" --fast
expect_status "an unknown argument is a usage error" 2
expect_output "it names the argument" "unknown argument --fast"

run_status "$SCRIPT" --only
expect_status "--only without its value" 2
expect_output "it says so" "--only needs a value"

run_status "$SCRIPT" --app "$app" --package "$SCRATCH/x.tar.gz"
expect_status "--app and --package together" 2

run_status "$SCRIPT" --list --only K4,K10
expect_status "--list runs the runner's plan" 0
expect_output "the plan gets --list, --linux and the options" "runner: --list --linux --only K4,K10"
expect_true "--list stages nothing" '[[ ! -e "$RB_E2E_STAGE_DIR" ]]'

run_status "$SCRIPT" --app "$SCRATCH/none"
expect_status "an app folder without rbrowser" 2
expect_output "it names what is missing" "holds no executable rbrowser"

run_status "$SCRIPT" --app "$app" --only K6,K7 --keep --allow-missing webkit --dev-plugins --install-webkit
expect_status "a run that passes" 0
expect_output "the runner gets the staged folder, --linux and the options" \
    "runner: --app $RB_E2E_STAGE_DIR/app --linux --only K6,K7 --keep --allow-missing webkit --dev-plugins --install-webkit"
expect_output "the user namespaces are the sandbox" "the Chromium sandbox: namespaces"
expect_true "the app is copied" '[[ -f "$RB_E2E_STAGE_DIR/app/locales/en-US.pak" ]]'
expect_true "the staged folder carries the marker" '[[ -f "$RB_E2E_STAGE_DIR/app/.rbrowser-e2e" ]]'
if grep -q "xvfb:" <<< "$output"; then fail "with a display there is no Xvfb" "$output"; else ok "with a display there is no Xvfb"; fi

FAKE_EXIT=1 run_status "$SCRIPT" --app "$app"
expect_status "a failed criterion is exit 1" 1

DISPLAY="" run_status "$SCRIPT" --app "$app" --only K1
expect_status "without a display the run goes under Xvfb" 0
expect_output "on the first free display with a wide screen" "xvfb: -a -s -screen 0 2560x1440x24"
expect_output "the runner still gets its arguments" "runner: --app $RB_E2E_STAGE_DIR/app --linux --only K1"

DISPLAY="" RB_E2E_XVFB_RUN="$SCRATCH/no-such-xvfb-run" run_status "$SCRIPT" --app "$app"
expect_status "no display and no xvfb-run" 2
expect_output "it names the package" "apt install xvfb"

run_status "$SCRIPT" --app "$app" --xvfb
expect_output "--xvfb takes Xvfb even with a display" "xvfb: -a -s"

run_status "$SCRIPT" --app "$app" --xvfb --keep
expect_status "--keep under Xvfb is refused" 2
expect_output "it says why" "nothing to keep under Xvfb"

cat > "$SCRATCH/env-runner.sh" << 'EOF'
#!/usr/bin/env bash
echo "memory: $RB_PERF_MEMORY_CMD"
EOF
RB_E2E_RUNNER="bash $SCRATCH/env-runner.sh" run_status "$SCRIPT" --app "$app"
expect_output "K3's memory comes from /proc" "memory: bash '$ROOT/scripts/lib/proc-memory.sh'"

# The sandbox where AppArmor restricts the namespaces and the helper is the user's.
: > "$SUDO_LOG"
RB_E2E_PROC_SYS="$restricted_sys" run_status "$SCRIPT" --app "$app"
expect_status "no usable sandbox stops the run" 2
expect_output "it names the state" "cannot start here (apparmor-restricted)"
expect_output "it names --setuid-sandbox" "--setuid-sandbox"
expect_output "and the sysctl" "kernel.apparmor_restrict_unprivileged_userns=0"
expect "nothing ran as root without the flag" "" "$(cat "$SUDO_LOG")"

RB_E2E_PROC_SYS="$restricted_sys" run_status "$SCRIPT" --app "$app" --setuid-sandbox
expect_status "--setuid-sandbox with a helper sudo did not make setuid still stops" 2
expect "sudo made the staged helper root's and setuid" \
    "sudo: chown root:root $RB_E2E_STAGE_DIR/app/chrome-sandbox
sudo: chmod 4755 $RB_E2E_STAGE_DIR/app/chrome-sandbox" "$(cat "$SUDO_LOG")"

: > "$SUDO_LOG"
FAKE_SUDO_EXIT=1 RB_E2E_PROC_SYS="$restricted_sys" run_status "$SCRIPT" --app "$app" --setuid-sandbox
expect_status "a failed sudo" 2
expect_output "it says so" "sudo could not make chrome-sandbox setuid"

off_sys="$(proc_sys off 0)"
echo 0 > "$off_sys/user/max_user_namespaces"
RB_E2E_PROC_SYS="$off_sys" run_status "$SCRIPT" --app "$app"
expect_status "no namespaces at all and no setuid helper" 2
expect_output "it names the state" "cannot start here (unavailable)"

# A package tarball: one top folder, unpacked into its own folder.
mkdir -p "$SCRATCH/pack/rbrowser-1.2.3-linux-x64"
printf '#!/bin/sh\n' > "$SCRATCH/pack/rbrowser-1.2.3-linux-x64/rbrowser"
chmod 755 "$SCRATCH/pack/rbrowser-1.2.3-linux-x64/rbrowser"
tar -C "$SCRATCH/pack" -czf "$SCRATCH/rbrowser-1.2.3-linux-x64.tar.gz" rbrowser-1.2.3-linux-x64
run_status "$SCRIPT" --package "$SCRATCH/rbrowser-1.2.3-linux-x64.tar.gz"
expect_status "a package is unpacked and run" 0
expect_output "into its own folder" "runner: --app $RB_E2E_STAGE_DIR/rbrowser-1.2.3-linux-x64 --linux"
expect_true "the unpacked folder carries the marker" \
    '[[ -f "$RB_E2E_STAGE_DIR/rbrowser-1.2.3-linux-x64/.rbrowser-e2e" ]]'
expect_true "the program stays executable" '[[ -x "$RB_E2E_STAGE_DIR/rbrowser-1.2.3-linux-x64/rbrowser" ]]'

mkdir -p "$SCRATCH/two/a" "$SCRATCH/two/b"
tar -C "$SCRATCH/two" -czf "$SCRATCH/two.tar.gz" a b
run_status "$SCRIPT" --package "$SCRATCH/two.tar.gz"
expect_status "a tarball with two top folders is refused" 2
expect_output "it says why" "is no package: one top folder"

run_status "$SCRIPT" --package "$SCRATCH/missing.tar.gz"
expect_status "a missing package" 2
expect_output "it names how to make one" "scripts/package-linux.sh makes it"

RB_E2E_STAGE_DIR="$SCRATCH/elsewhere" run_status "$SCRIPT" --app "$app"
expect_status "a staging folder of another name is refused" 2
expect_true "nothing is copied there" '[[ ! -e "$SCRATCH/elsewhere/app" ]]'

# scripts/lib/proc-memory.sh on a fake /proc: the app's processes, not `rbrowser mcp` or others.
fake_proc() {
    local dir="$SCRATCH/proc/$1"
    mkdir -p "$dir"
    printf '%s\n' "$2" > "$dir/comm"
    printf '%s\0' "${@:4}" > "$dir/cmdline"
    if [[ -n "$3" ]]; then
        printf 'Rss:              9000 kB\nPrivate_Clean:    %s kB\nPrivate_Dirty:    %s kB\n' "${3% *}" "${3#* }" \
            > "$dir/smaps_rollup"
    fi
}
fake_proc 100 rbrowser "100 200" /opt/rbrowser --project /p
fake_proc 101 rbrowser "10 20" /opt/rbrowser --type=renderer
fake_proc 102 rbrowser "" /opt/rbrowser --type=zygote
fake_proc 103 rbrowser "5000 5000" /opt/rbrowser mcp --project /p
fake_proc 104 node "7000 7000" node main.js
mkdir -p "$SCRATCH/proc/self"
run_status env RB_PROC_ROOT="$SCRATCH/proc" bash "$ROOT/scripts/lib/proc-memory.sh"
expect_status "the memory sample" 0
expect "three app processes, 330 KiB private" "3 $((330 * 1024))" "$(tail -n 1 <<< "$output")"
expect_output "the unreadable one is named" "the memory of 1 of 3 rbrowser processes was not readable"

if command -v node > /dev/null 2>&1; then
    RB_E2E_RUNNER="node $ROOT/tests/e2e/run.ts" run_status "$SCRIPT" --list --only K6
    expect_status "the real plan" 0
    expect_output "it is the Linux mode" "mode linux"
    expect_output "it lists the criterion" "K6  Hot reload from the project"
else
    ok "the real plan (skipped: no node)"
fi

finish_tests e2e-linux
