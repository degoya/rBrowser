#!/usr/bin/env bash
#
# The private memory of the Linux app's processes (RB-097-05), in the form scripts/perf.sh reads
# from its memory sample: "<processes> <bytes>". What PowerShell's PrivateMemorySize64 is for the
# Windows app: per process Private_Clean + Private_Dirty of /proc/<pid>/smaps_rollup. The app's
# processes are those named `rbrowser` - the browser and every CEF subprocess, the one program -
# but not `rbrowser mcp`, an MCP forwarder and no part of the app. A process whose memory cannot
# be read (gone in between, or another user's) counts with 0 bytes; how many is said on stderr.
#
#   RB_PERF_MEMORY_CMD="bash scripts/lib/proc-memory.sh" scripts/perf.sh ...   # scripts/e2e-linux.sh sets it
#
# RB_PROC_ROOT replaces /proc (scripts/tests/e2e-linux.sh).
set -euo pipefail

proc="${RB_PROC_ROOT:-/proc}"
count=0
kib=0
unread=0
for dir in "$proc"/[0-9]*; do
    [[ -d "$dir" ]] || continue
    comm="$(cat "$dir/comm" 2> /dev/null)" || continue
    [[ "$comm" == rbrowser ]] || continue
    second="$(tr '\0' '\n' < "$dir/cmdline" 2> /dev/null | sed -n 2p)" || second=""
    [[ "$second" != mcp ]] || continue
    count=$((count + 1))
    if ! rollup="$(cat "$dir/smaps_rollup" 2> /dev/null)"; then
        unread=$((unread + 1))
        continue
    fi
    private="$(awk '$1 == "Private_Clean:" || $1 == "Private_Dirty:" { sum += $2 } END { print sum + 0 }' <<< "$rollup")"
    kib=$((kib + private))
done
if ((unread > 0)); then
    echo "proc-memory.sh: the memory of $unread of $count rbrowser processes was not readable" >&2
fi
echo "$count $((kib * 1024))"
