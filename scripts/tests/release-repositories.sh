#!/usr/bin/env bash
#
# The `download` step of scripts/release-repositories.sh (RB-100-34) against a fake gh: a release
# without a .deb or .rpm is a notice and `found=false` (exit 0); a gh that cannot list the
# release's assets or cannot download them (network, token, rate limit) ends the step red and
# writes no `found=`. gh ends with 1 both for "no assets match the file pattern" and for those, so
# the step lists the assets first. Nothing here reaches GitHub.
#
# Pure bash, a second.
#
#   scripts/tests/release-repositories.sh
# shellcheck disable=SC2016  # single-quoted on purpose: expect_true evaluates them
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT
# shellcheck source=lib/expect.sh
source "$ROOT/scripts/tests/lib/expect.sh"

# The fake gh: RB_FAKE_GH_ASSETS are the release's asset names (one per line), RB_FAKE_GH_FAIL
# names the subcommand (`view` or `download`) that fails as gh does without a network. Every call
# goes to RB_FAKE_GH_LOG; `download` writes the assets ending in .deb or .rpm into --dir.
BIN="$SCRATCH/bin"
mkdir -p "$BIN"
cat > "$BIN/gh" << 'SH'
#!/usr/bin/env bash
echo "gh $*" >> "$RB_FAKE_GH_LOG"
[[ "$1" == release ]] || exit 1
if [[ "$2" == "${RB_FAKE_GH_FAIL:-}" ]]; then
    echo "error connecting to api.github.com" >&2
    exit 1
fi
case "$2" in
    view) printf '%s\n' "$RB_FAKE_GH_ASSETS" ;;
    download)
        dir=.
        while [[ $# -gt 0 ]]; do
            if [[ "$1" == --dir ]]; then dir="$2"; fi
            shift
        done
        mkdir -p "$dir"
        while IFS= read -r name; do
            case "$name" in *.deb | *.rpm) : > "$dir/$name" ;; esac
        done <<< "$RB_FAKE_GH_ASSETS"
        ;;
    *) exit 1 ;;
esac
SH
chmod +x "$BIN/gh"

# Runs the step in a fresh working directory with GITHUB_OUTPUT in a fresh file; $output gets the
# run's output and the file's lines after it.
download() {
    local work="$SCRATCH/work"
    rm -rf "$work" "$SCRATCH/gh.log"
    mkdir -p "$work"
    : > "$SCRATCH/output"
    set +e
    output="$(cd "$work" && env PATH="$BIN:$PATH" GITHUB_OUTPUT="$SCRATCH/output" \
        RB_FAKE_GH_LOG="$SCRATCH/gh.log" REF_NAME=v1.2.0 GITHUB_REPOSITORY=degoya/rBrowser \
        "$@" "$ROOT/scripts/release-repositories.sh" download 2>&1)"
    status=$?
    set -e
    output+=$'\n'"$(cat "$SCRATCH/output")"
}
downloaded() { grep -c 'release download' "$SCRATCH/gh.log" || true; }

download RB_FAKE_GH_ASSETS=$'rbrowser-1.2.0-windows-x64.zip\nSHA256SUMS'
expect_status "a release without .deb or .rpm is no failure" 0
expect_output "but a notice" "carries no .deb or .rpm"
expect_output "and found=false" "found=false"
expect "nothing is downloaded" 0 "$(downloaded)"

download RB_FAKE_GH_ASSETS=$'rbrowser_1.2.0_amd64.deb\nrbrowser-1.2.0.x86_64.rpm\nSHA256SUMS'
expect_status "a release with its packages downloads them" 0
expect_output "found=true" "found=true"
expect_true "into incoming/" '[[ -f "$SCRATCH/work/incoming/rbrowser_1.2.0_amd64.deb" && -f "$SCRATCH/work/incoming/rbrowser-1.2.0.x86_64.rpm" ]]'

download RB_FAKE_GH_ASSETS=$'rbrowser_1.2.0_amd64.deb' RB_FAKE_GH_FAIL=view
expect_true "a gh that cannot list the assets ends the step red" '[[ $status -ne 0 ]]'
expect_output "with an error" "::error::"
expect_true "and writes no found=" '[[ $(cat "$SCRATCH/output") != *found=* ]]'
expect "nor tries to download" 0 "$(downloaded)"

download RB_FAKE_GH_ASSETS=$'rbrowser_1.2.0_amd64.deb' RB_FAKE_GH_FAIL=download
expect_true "a failed download ends the step red" '[[ $status -ne 0 ]]'
expect_output "with an error" "::error::"
expect_true "and writes no found=" '[[ $(cat "$SCRATCH/output") != *found=* ]]'

finish_tests "release-repositories.sh"
