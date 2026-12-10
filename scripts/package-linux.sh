#!/usr/bin/env bash
#
# Builds the Linux x64 release natively (RB-097-05) and packs it as the portable archive
#   artifacts/linux/rbrowser-<version>-linux-x64.tar.gz
# and, with --deb and --rpm, as the distribution packages beside it (scripts/package-deb-rpm.sh),
# with
#   - rbrowser, the app (crates/rbrowser's rbrowser-nosandbox, which on Linux runs with the
#     sandbox), CEF's runtime beside it - libcef.so without its symbols, chrome-sandbox (mode 0755
#     here; the deb and rpm make it root's and setuid), *.pak, *.dat, *.bin, SwiftShader, locales/ -
#     and the shell, built here from ui/, as ui/ (scripts/lib/cef.sh; the CEF archive held to its
#     SHA-256 pin);
#   - rbrowser-mcp (crates/rb-mcp-bridge, RB-099-40): the stdio MCP bridge without CEF that the
#     MCP setup registers;
#   - crash_reporter.cfg (Crashpad keeps dumps local, no upload; rb_diag::crash_reporter_cfg);
#   - node/bin/node and node/LICENSE: the Node runtime of .nvmrc, its tarball held to its SHA-256
#     pin (scripts/lib/package-linux.sh);
#   - sidecar/ (RB-040-03): dist/main.js and dist/flow-worker.js built from sidecar/, its
#     package.json and the production node_modules (scripts/lib/package-stage.sh);
#   - plugins/ - the bundled plugins, built, signed and checked by scripts/build-plugins.sh;
#   - README.txt (start, the sandbox, the system's libraries), NOTICE (CEF, Chromium, Node,
#     playwright-core and their licences; packaging/NOTICE.in), THIRD-PARTY-LICENSES.txt (the
#     licence texts of every crate and npm package, scripts/licenses.sh),
#     licenses/chromium-credits.html, LICENSE, CHANGELOG.md
#     and VERSION.txt (version, commit, the bundled CEF and Node);
# and prints a size report. The tarball is reproducible: its members sorted, owned by 0:0, their
# times the commit's (SOURCE_DATE_EPOCH, rb_package_build_time; the build time build.rs and
# VERSION.txt name too), so two runs on one commit write the same bytes (rb_package_tar); the deb
# and the rpm are nfpm's and not held to that. artifacts/linux/SHA256SUMS lists what the run
# wrote. No rbrowser-wsl (native Linux watches with inotify itself), no
# rbrowser.com (the program is a console program already), no updater (apt, dnf or the release
# page update it). Downloads land in the build cache (~/.cache/rbrowser/package).
#
# Usage:
#   scripts/package-linux.sh                          # the release profile
#   scripts/package-linux.sh --profile release-test   # a test package, built much faster
#   scripts/package-linux.sh --plugins <dir>          # the signed packages in <dir>, not built here
#   scripts/package-linux.sh --allow-dirty            # a dirty tree, for a local test only
#   scripts/package-linux.sh --deb --rpm              # also the deb and the rpm (needs nfpm)
#
# Runs on Linux x64 only (a native build: CEF's libcef.so is linked). The version is held by
# scripts/set-version.sh --check first; a dirty tree, or a package of the same version from
# another commit or a dirty tree, stops the run before anything is built (scripts/lib/package.sh;
# RB_REPACK=1 replaces the package, --allow-dirty takes a dirty tree).
#
# Takes the build lock (scripts/lib/lock.sh) - never wrap it in flock. Parallelism:
# scripts/lib/jobs.sh (RB_JOBS).
set -euo pipefail

TARGET="x86_64-unknown-linux-gnu"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=lib/jobs.sh
source "$ROOT/scripts/lib/jobs.sh"
# Sourced before the `cd`, because the lock library resolves this script's own path from $0.
# shellcheck source=lib/lock.sh
source "$ROOT/scripts/lib/lock.sh"
rb_take_lock "$@"
# shellcheck source=lib/package.sh
source "$ROOT/scripts/lib/package.sh"
# shellcheck source=lib/cef.sh
source "$ROOT/scripts/lib/cef.sh"
# shellcheck source=lib/package-linux.sh
source "$ROOT/scripts/lib/package-linux.sh"
cd "$ROOT"

rb_package_defaults
distribution=()
usage="usage: scripts/package-linux.sh [--profile release|release-test] [--plugins <dir>] [--allow-dirty] [--deb] [--rpm]"
while [[ $# -gt 0 ]]; do
    case "$1" in
        --deb) distribution+=(--deb); shift ;;
        --rpm) distribution+=(--rpm); shift ;;
        *) rb_package_option "$usage" "$@"; shift "$RB_PACKAGE_TAKEN" ;;
    esac
done
if [[ "$(uname -s)" != Linux || "$(uname -m)" != x86_64 ]]; then
    echo "!! scripts/package-linux.sh builds on Linux x86_64 only (this is $(uname -s) $(uname -m))" >&2
    exit 2
fi
if [[ "${#distribution[@]}" -gt 0 ]] && ! command -v nfpm > /dev/null; then
    echo "!! --deb and --rpm need nfpm; see docs/development.md (Linux packages)" >&2
    exit 1
fi

version="$(rb_package_version "$ROOT")"
OUT="$ROOT/artifacts/linux"
STAGE="$OUT/rbrowser-$version-linux-x64"
TARBALL="$OUT/rbrowser-$version-linux-x64.tar.gz"
echo "==> packaging rBrowser $version for $TARGET (profile: $profile, jobs: $JOBS) into $TARBALL"

# The commit and its time, exported so the binary, VERSION.txt and the tarball's members name the
# same ones (rb_package_build_time). An existing package of this version from another build stops
# the run.
commit="$(rb_package_commit)"
rb_package_clean "$commit" "$allow_dirty"
rb_package_guard "$TARBALL" "$(basename "$STAGE")/VERSION.txt" "$commit"
rb_package_build_time "$commit"

# The bundled plugins.
rb_package_bundled_plugins "$ROOT" "$prebuilt"

# The front ends and the sidecar's install run with the node .nvmrc pins.
rb_use_pinned_node "$ROOT"

# The pinned download first, so a missing network or a changed file stops the run before the
# long build.
CACHE="$(rb_package_cache)"
NODE_STAGE="$OUT/node-stage"
rm -rf "$NODE_STAGE"
rb_stage_node_linux "$ROOT" "$CACHE" "$NODE_STAGE"

# The front ends, built from the tracked sources: never a stale dist/ (the sync agent and the
# page API are embedded by build.rs).
rb_package_frontends "$ROOT"

CEF_PATH="$(rb_cef_path)"
export CEF_PATH
rb_cef_verify_linux "$CEF_PATH" --if-present
echo "==> building rBrowser (CEF in $CEF_PATH)"
CARGO_BUILD_JOBS="$JOBS" cargo build --locked --profile "$profile" --target "$TARGET" \
    -j "$JOBS" -p rbrowser --bin rbrowser-nosandbox -p rb-mcp-bridge --bin rbrowser-mcp
rb_cef_verify_linux "$CEF_PATH"

echo "==> assembling $STAGE"
rm -rf "$STAGE" "$TARBALL"
build="${CARGO_TARGET_DIR:-$ROOT/target}/$TARGET/$profile"
rb_stage_app_linux "$build" "$STAGE" "$ROOT/ui/dist"
# The MCP bridge without CEF beside the program (RB-099-40); Linux locks no running program, so
# the app registers it there and copies nothing.
rb_stage_mcp_bridge "$build" "$STAGE"
# Built with the feature `self-update` (the default): the positive control of
# scripts/check-update-code.sh, before the symbols go.
echo "==> the app carries the self-update (scripts/check-update-code.sh --expect-present)"
scripts/check-update-code.sh --expect-present "$STAGE/rbrowser"
rb_strip_linux "$STAGE"
rb_write_crash_reporter_cfg packaging/windows/crash_reporter.cfg.in "$STAGE" "$version"
mv "$NODE_STAGE/node" "$STAGE/node"
rm -rf "$NODE_STAGE"
rb_stage_sidecar "$ROOT/sidecar" "$STAGE/sidecar"
rb_package_texts "$ROOT" packaging/linux "$(rb_cef_linux_dir "$CEF_PATH")/CREDITS.html" "$STAGE" \
    "${plugins[@]}"
cef_build="${RB_CEF_ARCHIVE_LINUX_X64#cef_binary_}"
rb_package_version_txt "$STAGE/VERSION.txt" "$version" "$TARGET" "$profile" "${cef_build%_linux64*}" \
    "$(rb_node_version "$ROOT") (node SHA-256 $(sha256sum "$STAGE/node/bin/node" | cut -d ' ' -f 1))"
rb_check_linux_stage "$STAGE"

echo "==> writing $TARBALL"
rb_package_tar "$OUT" "$(basename "$STAGE")" "$TARBALL"
rb_package_sizes "$STAGE" "$TARBALL"
rm -rf "$STAGE"
packed=("$(basename "$TARBALL")")
if [[ "${#distribution[@]}" -gt 0 ]]; then
    echo "==> the distribution packages of $TARBALL"
    "$ROOT/scripts/package-deb-rpm.sh" "$TARBALL" "$OUT" "${distribution[@]}"
    for kind in "${distribution[@]}"; do packed+=("rbrowser-$version-linux-x64.${kind#--}"); done
fi
rb_package_sums "$OUT" "${packed[@]}"
echo "==> done"
(cd "$OUT" && ls -la "${packed[@]}" SHA256SUMS)
