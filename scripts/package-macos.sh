#!/usr/bin/env bash
#
# Builds rBrowser for macOS on a Mac - the macos-15 (Apple Silicon) and macos-15-intel runners
# of ci.yml (the test build, RB-090-15) and of release.yml (the release's packages, RB-090-80);
# nothing builds it locally - and packs it:
#   artifacts/macos/rbrowser-<version>-macos-<aarch64|x86_64>.zip   (ditto, the app at the top)
#   artifacts/macos/rbrowser-<version>-macos-<aarch64|x86_64>.dmg   (hdiutil, with /Applications)
# holding rBrowser.app (scripts/lib/macos-bundle.sh):
#   Contents/MacOS/rbrowser and rbrowser-mcp (the MCP bridge without CEF, RB-099-40),
#   Contents/Frameworks/Chromium Embedded Framework.framework and the
#   five helper apps, rbrowser Helper (GPU|Renderer|Plugin|Alerts).app (the crate's
#   rbrowser-helper), each with its Info.plist;
#   Contents/Resources/ ui/ (the shell, built here), rbrowser.icns, plugins/ (the bundled
#   plugins), node/ (bin/node and LICENSE: the Node runtime of .nvmrc, the official darwin-arm64
#   or darwin-x64 tarball held to its SHA-256 pin, RB-097-01), sidecar/ (dist/main.js and
#   dist/flow-worker.js built from sidecar/, its package.json and the production node_modules, as
#   the Windows package has them: scripts/lib/package-stage.sh), README.txt (start, Gatekeeper),
#   LICENSE, NOTICE (packaging/NOTICE.in), THIRD-PARTY-LICENSES.txt (the licence texts of every
#   crate and npm package, scripts/licenses.sh), CHANGELOG.md, VERSION.txt and licenses/
#   (Chromium's credits, CEF's licence);
# signed ad hoc (`codesign --sign -`, inside out: the framework's libraries, the framework, the
# helpers, the Node runtime, the app), not notarised: Gatekeeper asks once (README.txt, the wiki's
# installation page); Developer ID signing and notarisation are RB-110-06. The structure test
# (rb_macos_check), `codesign --verify --deep --strict` and the sidecar smoke (the signed runtime
# starts the bundled sidecar, which answers `sidecar.versions`) run before anything is packed; a
# size report per part closes the run. The build time is the commit's (SOURCE_DATE_EPOCH,
# rb_package_build_time), as in the Windows and Linux packages; the ZIP and the DMG are not held to
# the same bytes - the signature, ditto and hdiutil write their own.
#
# Not in the test build yet: the CEF sandbox of the helpers. One bundle per architecture: CEF
# ships one distribution per architecture, so a universal app would be twice the size
# (docs/adr/0001-cef-and-engines.md).
#
# Usage:
#   scripts/package-macos.sh                          # the release profile, this Mac's architecture
#   scripts/package-macos.sh --arch x86_64            # for Intel Macs (arm64 = aarch64)
#   scripts/package-macos.sh --profile release-test   # a test package, built much faster
#   scripts/package-macos.sh --plugins <dir>          # the packages in <dir> (relative to the
#                                                     # checkout), not built here
#   scripts/package-macos.sh --allow-dirty            # a dirty tree, for a local test only
#
# The version is held by scripts/set-version.sh --check first; a dirty tree, or a package of the
# same version from another commit, stops the run before anything is built (scripts/lib/package.sh;
# RB_REPACK=1 replaces it, --allow-dirty takes a dirty tree).
#
# Takes the build lock (scripts/lib/lock.sh) - never wrap it in flock. Parallelism:
# scripts/lib/jobs.sh (RB_JOBS).
set -euo pipefail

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
# shellcheck source=lib/package-stage.sh
source "$ROOT/scripts/lib/package-stage.sh"
# shellcheck source=lib/macos-bundle.sh
source "$ROOT/scripts/lib/macos-bundle.sh"
cd "$ROOT"

rb_package_defaults
arch=""
usage="usage: scripts/package-macos.sh [--profile release|release-test] [--arch aarch64|arm64|x86_64] [--plugins <dir>] [--allow-dirty]"
while [[ $# -gt 0 ]]; do
    case "$1" in
        --arch)
            [[ $# -ge 2 ]] || { echo "$usage" >&2; exit 2; }
            arch="$2"
            shift 2
            ;;
        *) rb_package_option "$usage" "$@"; shift "$RB_PACKAGE_TAKEN" ;;
    esac
done
[[ -n "$arch" ]] || arch="$(uname -m)"
case "$arch" in
    arm64 | aarch64) arch=aarch64 ;;
    x86_64) ;;
    *) echo "!! unknown arch '$arch' (aarch64, arm64 or x86_64)" >&2; exit 2 ;;
esac
TARGET="$arch-apple-darwin"
for tool in codesign ditto hdiutil; do
    command -v "$tool" > /dev/null || { echo "!! $tool is missing: this script runs on macOS" >&2; exit 1; }
done

version="$(rb_package_version "$ROOT")"
OUT="$ROOT/artifacts/macos"
NAME="rbrowser-$version-macos-$arch"
STAGE="$OUT/$NAME"
APP="$STAGE/rBrowser.app"
ZIP="$OUT/$NAME.zip"
DMG="$OUT/$NAME.dmg"
echo "==> packaging rBrowser $version for $TARGET (profile: $profile, jobs: $JOBS) into $ZIP"

# The commit and its time, exported so the binary and VERSION.txt name the same ones (build.rs
# takes them verbatim; rb_package_build_time). An existing package of this version from another
# build stops the run.
commit="$(rb_package_commit)"
rb_package_clean "$commit" "$allow_dirty"
rb_package_guard "$ZIP" "rBrowser.app/Contents/Resources/VERSION.txt" "$commit"
rb_package_build_time "$commit"

# The bundled plugins, as the Windows package has them.
rb_package_bundled_plugins "$ROOT" "$prebuilt"

# The shell, the sync agent (embedded by build.rs) and the sidecar, with the node .nvmrc pins.
rb_use_pinned_node "$ROOT"
# The pinned Node runtime first, so a missing network or a changed file stops the run before the
# long build; it moves into the bundle later.
CACHE="$(rb_package_cache)"
NODE_STAGE="$OUT/node-stage-$arch"
rm -rf "$NODE_STAGE"
rb_stage_node_macos "$ROOT" "$CACHE" "$arch" "$NODE_STAGE"
rb_package_frontends "$ROOT"

CEF_PATH="$(rb_cef_path)"
export CEF_PATH
rb_cef_verify_macos "$CEF_PATH" "$arch" --if-present
# CEF's own deployment target, so the app, the helpers and CEF's wrapper agree.
export MACOSX_DEPLOYMENT_TARGET="$RB_MACOS_MINIMUM_SYSTEM"
echo "==> building rBrowser (CEF in $CEF_PATH)"
CARGO_BUILD_JOBS="$JOBS" cargo build --locked --profile "$profile" --target "$TARGET" \
    -j "$JOBS" -p rbrowser --bin rbrowser-nosandbox --bin rbrowser-helper \
    -p rb-mcp-bridge --bin rbrowser-mcp
rb_cef_verify_macos "$CEF_PATH" "$arch"
cef_dir="$(rb_cef_macos_dir "$CEF_PATH" "$arch")"

echo "==> assembling $APP"
rm -rf "$STAGE" "$ZIP" "$DMG"
mkdir -p "$STAGE"
rb_macos_stage "$cef_dir" "${CARGO_TARGET_DIR:-$ROOT/target}/$TARGET/$profile" "$APP" "$version" \
    "$ROOT/ui/dist"
resources="$APP/Contents/Resources"
# The MCP bridge without CEF beside the program (RB-099-40): the MCP setup registers it there.
rb_stage_mcp_bridge "${CARGO_TARGET_DIR:-$ROOT/target}/$TARGET/$profile" "$APP/Contents/MacOS"
python3 -I scripts/lib/icns.py "$resources/rbrowser.icns" crates/rbrowser/resources/rbrowser.ico
rb_package_texts "$ROOT" packaging/macos "$cef_dir/CREDITS.html" "$resources" "${plugins[@]}"
# The cef crate extracts no LICENSE.txt; CEF's own licence comes from the archive, checked
# against its pin above.
cef_pin="$(rb_cef_macos_pin "$arch")"
cef_archive="${cef_pin% *}"
if [[ -f "$cef_dir/LICENSE.txt" ]]; then
    install -m 644 "$cef_dir/LICENSE.txt" "$resources/licenses/cef-license.txt"
elif ! tar -xjOf "$CEF_PATH/$RB_CEF_VERSION/$cef_archive" "${cef_archive%.tar.bz2}/LICENSE.txt" \
    > "$resources/licenses/cef-license.txt" || [[ ! -s "$resources/licenses/cef-license.txt" ]]; then
    echo "!! no LICENSE.txt in $cef_dir or $cef_archive: the licences cannot be shipped" >&2
    exit 1
fi
# The Node runtime and the sidecar (RB-097-01), where rb-sidecar finds them in the bundle.
mv "$NODE_STAGE/node" "$resources/node"
rm -rf "$NODE_STAGE"
rb_stage_sidecar "$ROOT/sidecar" "$resources/sidecar"
node_version="$(rb_node_version "$ROOT")"
node_pin="$RB_NODE_DARWIN_ARM64_SHA256"
[[ "$arch" == aarch64 ]] || node_pin="$RB_NODE_DARWIN_X64_SHA256"
cef_build="${cef_archive#cef_binary_}"
rb_package_version_txt "$resources/VERSION.txt" "$version" "$TARGET" "$profile" "${cef_build%_macos*}" \
    "$node_version (tar.gz SHA-256 $node_pin)"

echo "==> checking the bundle"
rb_macos_check "$APP"
rb_package_unportable "$APP"
while IFS= read -r -d '' plist; do
    plutil -lint "$plist"
done < <(find "$APP" -path '*/Contents/Info.plist' -print0)

# Inside out, as codesign wants nested code signed before what contains it.
echo "==> signing ad hoc"
framework="$APP/Contents/Frameworks/$RB_MACOS_FRAMEWORK"
while IFS= read -r -d '' library; do
    codesign --force --sign - "$library"
done < <(find "$framework/Libraries" -name '*.dylib' -print0)
codesign --force --sign - "$framework"
for suffix in "${RB_MACOS_HELPERS[@]}"; do
    codesign --force --sign - "$APP/Contents/Frameworks/$RB_MACOS_EXECUTABLE Helper$suffix.app"
done
# Node's own Developer ID signature gives way to the bundle's ad hoc one, so the app's seal
# covers the binary it starts (RB-097-01).
codesign --force --sign - "$resources/node/bin/node"
codesign --force --sign - "$APP/Contents/MacOS/rbrowser-mcp"
codesign --force --sign - "$APP"
codesign --verify --deep --strict --verbose=2 "$APP"
codesign --verify --strict --verbose=2 "$resources/node/bin/node"

echo "==> starting the bundled sidecar"
rb_macos_sidecar_smoke "$APP" "$node_version"

echo "==> writing $ZIP and $DMG"
(cd "$STAGE" && ditto -c -k --keepParent rBrowser.app "$ZIP")
ln -s /Applications "$STAGE/Applications"
# hdiutil sizes the image from -srcfolder itself and can get it too small: "No space left on
# device" with 143 GiB free (GitHub's Intel runner). The size is given: the folder and a half
# again. Three tries, each one saying why it failed.
dmg_mb="$(du -sm "$STAGE" | cut -f 1)"
dmg_mb=$((dmg_mb * 3 / 2 + 64))
for try in 1 2 3; do
    hdiutil create -volname "rBrowser $version" -srcfolder "$STAGE" -size "${dmg_mb}m" -ov \
        -format UDZO "$DMG" && break
    if [[ "$try" -eq 3 ]]; then
        echo "!! hdiutil could not write $DMG" >&2
        exit 1
    fi
    echo "==> hdiutil failed (try $try of 3); again in 10 s"
    sleep 10
done
rb_macos_sizes "$APP" "$ZIP" "$DMG"
rm -rf "$STAGE"
echo "==> done"
