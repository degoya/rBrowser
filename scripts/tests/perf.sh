#!/usr/bin/env bash
#
# scripts/perf.sh (RB-020-09, K3; RB-090-32, K1, K11, start-up) without Windows and without CDP:
# --fake hands it the runs, memory samples and click run a measurement would give and
# --counters an app_perf answer, so the JSON it writes, its summary and its exit code are checked
# here; --dry-run, the usage errors, the baseline comparison of scripts/lib/perf_report.py, the
# frame statistics of scripts/lib/perf-measure.mjs and the click latency of
# scripts/lib/perf-k1.mjs and the document loads of scripts/lib/perf-doc-load.mjs (RB-090-37; when a
# node is on PATH) too.
#
#   scripts/tests/perf.sh
# shellcheck disable=SC2016  # single-quoted on purpose: expect_true evaluates them
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT

# shellcheck source=lib/expect.sh
source "$ROOT/scripts/tests/lib/expect.sh"

GIB=$((1024 * 1024 * 1024))

# A run in folder $1 as number $2 with fps $3 and $4 views (the first $5 of them at DPR 3).
fake_run() {
    python3 - "$@" << 'PY'
import json, sys
folder, number, fps, count, dpr3 = sys.argv[1], sys.argv[2], float(sys.argv[3]), int(sys.argv[4]), int(sys.argv[5])
views = [
    {"index": i, "url": "http://127.0.0.1:18766/scroll.html", "width": 400, "dpr": 3 if i < dpr3 else 1,
     "cpuSeconds": 0.5, "cpuShare": 0.05}
    for i in range(count)
]
run = {"seconds": 10, "measuredView": 0, "fps": fps, "p95FrameMs": 18.2, "frames": int(fps * 10), "views": views}
with open(f"{folder}/run-{number}.json", "w", encoding="utf-8") as handle:
    json.dump(run, handle)
PY
}

# Folder $1 with three runs at fps $2 $3 $4, 8 views (2 at DPR 3) and memory $5 bytes each.
fake_dir() {
    mkdir -p "$1"
    local n=1
    for fps in "$2" "$3" "$4"; do
        fake_run "$1" "$n" "$fps" 8 2
        echo "17 $5" > "$1/memory-$n"
        n=$((n + 1))
    done
}

json_field() {
    python3 -c 'import json,sys; d=json.load(open(sys.argv[1]))
for key in sys.argv[2].split("."): d = d[int(key)] if isinstance(d, list) else d[key]
print(json.dumps(d))' "$1" "$2"
}

only_json() {
    find "$1" -maxdepth 1 -name '*.json' | head -n 1
}

# The budget met: exit 0, the JSON in --out, the summary.
fake_dir "$SCRATCH/good" 58 60 59 $((2 * GIB))
run_status "$ROOT/scripts/perf.sh" --fake "$SCRATCH/good" --out "$SCRATCH/out-good"
expect_status "a run within the budget exits 0" 0
expect_output "the summary says K3 is met" "K3 met"
result="$(only_json "$SCRATCH/out-good")"
expect_true "the result is written under --out" '[[ -f "$result" ]]'
expect "the result names the job" '"RB-020-09"' "$(json_field "$result" job)"
expect "three runs are kept" "3" "$(python3 -c 'import json,sys; print(len(json.load(open(sys.argv[1]))["runs"]))' "$result")"
expect "the mean fps" "59.0" "$(json_field "$result" fps.mean)"
expect "the memory in MB" "2048" "$(json_field "$result" memoryMb.max)"
expect "the views seen" '{"views": 8, "dpr3": 2}' "$(json_field "$result" seen)"
expect "every check passes" "true" "$(json_field "$result" ok)"
expect "the processes of a run" "17" "$(json_field "$result" runs.0.processes)"

# Too slow.
fake_dir "$SCRATCH/slow" 45 46 45 $((2 * GIB))
run_status "$ROOT/scripts/perf.sh" --fake "$SCRATCH/slow" --out "$SCRATCH/out-slow"
expect_status "fps below 50 exits 1" 1
expect_output "the summary names the fps" "K3 missed: fps"

# Too much memory.
fake_dir "$SCRATCH/heavy" 58 60 59 $((3 * GIB + 1))
run_status "$ROOT/scripts/perf.sh" --fake "$SCRATCH/heavy" --out "$SCRATCH/out-heavy"
expect_status "3 GB or more exits 1" 1
expect_output "the summary names the memory" "K3 missed: memory"

# Not reproducible: the runs 15 % apart.
fake_dir "$SCRATCH/shaky" 52 60 60 $((2 * GIB))
run_status "$ROOT/scripts/perf.sh" --fake "$SCRATCH/shaky" --out "$SCRATCH/out-shaky"
expect_status "runs more than 10 % apart exit 1" 1
expect_output "the summary names the spread" "reproducible"

# Other views than asked for.
run_status "$ROOT/scripts/perf.sh" --fake "$SCRATCH/good" --views 6 --out "$SCRATCH/out-six"
expect_status "a grid other than asked exits 1" 1
expect_output "the summary names the views" "K3 missed: views"

# A memory sample that does not read is a failed run.
fake_dir "$SCRATCH/broken" 58 60 59 $((2 * GIB))
echo "no numbers" > "$SCRATCH/broken/memory-2"
run_status "$ROOT/scripts/perf.sh" --fake "$SCRATCH/broken" --out "$SCRATCH/out-broken"
expect_status "a broken memory sample exits 2" 2

# Fewer runs than asked for in the fake folder.
run_status "$ROOT/scripts/perf.sh" --fake "$SCRATCH/good" --runs 4 --out "$SCRATCH/out-four"
expect_status "a missing run exits 2" 2

# The dry run runs nothing.
run_status "$ROOT/scripts/perf.sh" --dry-run --start --runs 2 --out "$SCRATCH/out-dry"
expect_status "the dry run exits 0" 0
expect_output "the dry run names the measuring script" "perf-measure.mjs --seconds 10 --view 0"
expect_output "the dry run names the fixture" "--project tests/fixtures/project-perf"
expect_true "the dry run writes nothing" '[[ ! -d "$SCRATCH/out-dry" ]]'

# Usage errors.
run_status "$ROOT/scripts/perf.sh" --runs many
expect_status "a word for a number exits 2" 2
run_status "$ROOT/scripts/perf.sh" --frobnicate
expect_status "an unknown argument exits 2" 2
run_status env -u RBROWSER_CDP_URL -u RBROWSER_CDP_ENDPOINT "$ROOT/scripts/perf.sh" --out "$SCRATCH/out-none"
expect_status "no endpoint exits 2" 2
expect_output "no endpoint names the variables" "RBROWSER_CDP_ENDPOINT"

# The comparison with the baseline is a hint, never a failure.
cat > "$SCRATCH/budget.md" << 'MD'
# Budget

```json perf-baseline
{ "fps": 70, "memoryMb": 1500 }
```
MD
run_status python3 "$ROOT/scripts/lib/perf_report.py" compare "$result" "$SCRATCH/budget.md"
expect_status "a regression is no failure" 0
expect_output "an fps regression is named" "below the baseline 70"
expect_output "a memory regression is named" "above the baseline 1500 MB"
printf '```json perf-baseline\n{ "fps": 59, "memoryMb": 2048 }\n```\n' > "$SCRATCH/same.md"
run_status python3 "$ROOT/scripts/lib/perf_report.py" compare "$result" "$SCRATCH/same.md"
expect "no regression, no hint" "" "$output"
run_status "$ROOT/scripts/perf.sh" --compare --out "$SCRATCH/empty"
expect_status "nothing to compare is no failure" 0
expect_output "nothing to compare says so" "no measurement"
run_status "$ROOT/scripts/perf.sh" --compare "$result"
expect_status "the checked-in baseline compares" 0

# K1, K11 and the start-up time (RB-090-32): the click run's result and the app_perf answer.
fake_dir "$SCRATCH/k" 58 60 59 $((2 * GIB))
k1_file() {
    printf '{"clicks": 100, "overall": {"pairs": 700, "p50Ms": %s, "p95Ms": %s, "maxMs": 200, "missed": 0}, "views": []}\n' "$2" "$3" > "$1"
}
counters_file() {
    printf '{"enabled": true, "counters": [
  {"name": "sync.replay.chromium", "count": 700, "p95Ms": 40},
  {"name": "sync.replay.firefox", "count": 90, "p95Ms": %s},
  {"name": "sync.replay.webkit", "count": 90, "p95Ms": 120},
  {"name": "sync.navigation", "count": 5, "p95Ms": 410},
  {"name": "startup.firstView", "count": 1, "p95Ms": 2350.5}]}\n' "$2" > "$1"
}
k1_file "$SCRATCH/k/k1.json" 35 90
counters_file "$SCRATCH/counters.json" 180
run_status "$ROOT/scripts/perf.sh" --fake "$SCRATCH/k" --counters "$SCRATCH/counters.json" --out "$SCRATCH/out-k"
expect_status "K1, K11 and K3 within budget exit 0" 0
expect_output "the summary says K1 is met" "K1 met"
expect_output "the summary says K11 is met" "K11 met"
expect_output "the summary names the start-up time" "2350.5 ms"
result_k="$(only_json "$SCRATCH/out-k")"
expect "the K1 p95 is kept" "90" "$(json_field "$result_k" k1.p95Ms)"
expect "the K11 p95 is the slower engine" "180" "$(json_field "$result_k" k11.p95Ms)"
expect "the navigation p95 is kept" "410" "$(json_field "$result_k" k11.navigationP95Ms)"
expect "the start-up time is kept" "2350.5" "$(json_field "$result_k" coldStartMs)"
expect "the hub's K1 is kept" "40" "$(json_field "$result_k" k1.hubP95Ms)"

k1_file "$SCRATCH/k/k1.json" 80 170
counters_file "$SCRATCH/counters-slow.json" 320
run_status "$ROOT/scripts/perf.sh" --fake "$SCRATCH/k" --counters "$SCRATCH/counters-slow.json" --out "$SCRATCH/out-kslow"
expect_status "K1 or K11 missed exits 1" 1
expect_output "the summary names K1" "K1 missed: p95 170 ms"
expect_output "the summary names K11" "K11 missed: p95 320 ms"
expect_output "K3 still met on its own" "K3 met"

# A click run that measured nothing, or missed clicks, is no K1 met (RB-100-25: 0 pairs,
# 200 missed, p95 0 ms said "K1 met").
printf '{"clicks": 100, "overall": {"pairs": 0, "p50Ms": 0, "p95Ms": 0, "maxMs": 0, "missed": 200}, "views": []}\n' > "$SCRATCH/k/k1.json"
run_status "$ROOT/scripts/perf.sh" --fake "$SCRATCH/k" --runs 0 --out "$SCRATCH/out-knone"
expect_status "a click run without a pair exits 1" 1
expect_output "the summary names the missed clicks" "K1 missed: 0 view click(s), 200 missed"
printf '{"clicks": 100, "overall": {"pairs": 690, "p50Ms": 30, "p95Ms": 60, "maxMs": 90, "missed": 10}, "views": []}\n' > "$SCRATCH/k/k1.json"
run_status "$ROOT/scripts/perf.sh" --fake "$SCRATCH/k" --runs 0 --out "$SCRATCH/out-kmissed"
expect_status "missed clicks within the p95 exit 1" 1
expect_output "the summary names them" "K1 missed: 690 view click(s), 10 missed"
k1_file "$SCRATCH/k/k1.json" 35 90

echo "not json" > "$SCRATCH/counters-bad.json"
run_status "$ROOT/scripts/perf.sh" --fake "$SCRATCH/k" --counters "$SCRATCH/counters-bad.json" --out "$SCRATCH/out-kbad"
expect_status "an app_perf answer that does not read exits 2" 2
run_status "$ROOT/scripts/perf.sh" --fake "$SCRATCH/good" --counters "$SCRATCH/missing.json" --out "$SCRATCH/out-kmissing"
expect_status "a missing app_perf answer exits 2" 2
# The counters alone: no scroll run, no click run (the Firefox and WebKit windows are no CDP
# views, so a K3 run would see fewer views than the grid has).
run_status "$ROOT/scripts/perf.sh" --fake "$SCRATCH/k" --runs 0 --clicks 0 --counters "$SCRATCH/counters.json" --out "$SCRATCH/out-konly"
expect_status "the counters alone exit 0" 0
expect_output "K3 is not measured then" "K3 not measured"
expect_output "K11 still is" "K11 met"
run_status "$ROOT/scripts/perf.sh" --fake "$SCRATCH/k" --runs 0 --clicks 0 --out "$SCRATCH/out-nothing"
expect_status "nothing to measure exits 2" 2
run_status "$ROOT/scripts/perf.sh" --clicks lots
expect_status "a word for the clicks exits 2" 2
run_status "$ROOT/scripts/perf.sh" --dry-run --clicks 50 --out "$SCRATCH/out-dry2"
expect_output "the dry run names the click run" "perf-k1.mjs --clicks 50 --view 0"
run_status "$ROOT/scripts/perf.sh" --dry-run --clicks 0 --out "$SCRATCH/out-dry3"
expect_true "no clicks, no click run" '[[ "$output" != *perf-k1.mjs* ]]'

# The frame statistics of the measuring script.
if command -v node > /dev/null; then
    stats="$(cd "$ROOT" && node --input-type=module -e '
import { frameStats } from "./scripts/lib/perf-measure.mjs";
const frames = Array.from({ length: 61 }, (_, i) => i * 1000 / 60);
console.log(JSON.stringify(frameStats(frames)), JSON.stringify(frameStats([5])));')"
    expect "60 frames in a second are 60 fps" '{"fps":60,"p95FrameMs":16.7,"frames":61} {"fps":0,"p95FrameMs":0,"frames":1}' "$stats"
    k1="$(cd "$ROOT" && node --input-type=module -e '
import { clickLatency } from "./scripts/lib/perf-k1.mjs";
const leader = [{ target: "t1", at: 1000 }, { target: "t2", at: 2000 }, { target: "t1", at: 3000 }];
const views = [
  [{ target: "t1", at: 1010 }, { target: "t2", at: 2030 }, { target: "t1", at: 3020 }],
  [{ target: "t1", at: 1100 }, { target: null, at: 2050 }],
];
console.log(JSON.stringify(clickLatency(leader, views)));')"
    expect "the click latency per view and overall" '{"views":[{"pairs":3,"missed":0,"p50Ms":20,"p95Ms":30,"maxMs":30},{"pairs":1,"missed":2,"p50Ms":100,"p95Ms":100,"maxMs":100}],"overall":{"pairs":4,"missed":2,"p50Ms":20,"p95Ms":100,"maxMs":100}}' "$k1"
    # The proxy lists the views in the browser's order, not the grid's: --view N is the grid's
    # view N by the page API's index, the target order only without it (RB-100-25).
    position="$(cd "$ROOT" && node --input-type=module -e '
import { viewPosition } from "./scripts/lib/perf-measure.mjs";
let missing = "";
try { viewPosition([1, 2], 0); } catch (error) { missing = error.message; }
console.log(viewPosition([2, 0, 1], 0), viewPosition([2, 0, 1], 2), viewPosition([null, null], 1), missing);')"
    expect "the grid's view by its page API index" "1 0 1 --view 0: the grid's view 0 is no Chromium view of the proxy" "$position"
    # The document loads of RB-090-37: p50 and p95 per view, a load that never finished missed.
    loads="$(cd "$ROOT" && node --input-type=module -e '
import { loadStats } from "./scripts/lib/perf-doc-load.mjs";
const samples = [{ dcl: 40, load: 90 }, { dcl: 20, load: 70 }, null, { dcl: 30, load: 80.04 }];
console.log(JSON.stringify(loadStats(samples)), JSON.stringify(loadStats([])));')"
    expect "the document load times per view" '{"loads":3,"missed":1,"dclP50Ms":30,"dclP95Ms":40,"loadP50Ms":80,"loadP95Ms":90} {"loads":0,"missed":0,"dclP50Ms":0,"dclP95Ms":0,"loadP50Ms":0,"loadP95Ms":0}' "$loads"
    # Run as a program, each script reaches its own code from any path: a Windows path
    # (C:\...) or one with a space never equals `file://<argv[1]>` - perf-k1.mjs and
    # perf-measure.mjs then exited 0 without measuring (RB-100-22, K1 on the GitHub runner).
    spaced="$SCRATCH/with space"
    mkdir -p "$spaced"
    cp "$ROOT/scripts/lib/perf-k1.mjs" "$ROOT/scripts/lib/perf-measure.mjs" "$spaced/"
    run_status node "$spaced/perf-k1.mjs" --clicks 0
    expect_status "perf-k1.mjs runs from a path with a space" 1
    expect_output "and checks its arguments" "--clicks is 1 to 1000"
    cp "$ROOT/scripts/lib/perf-doc-load.mjs" "$spaced/"
    run_status node "$spaced/perf-doc-load.mjs" --loads 0
    expect_status "perf-doc-load.mjs runs from a path with a space" 1
    expect_output "and checks its arguments" "--loads is 1 to 500"
    run_status node "$spaced/perf-measure.mjs" --bogus 1
    expect_status "perf-measure.mjs runs from a path with a space" 1
    expect_output "and checks its arguments" "unknown argument --bogus"
else
    ok "node is not on PATH: the frame statistics are checked where it is"
fi

finish_tests "perf"
