# shellcheck shell=bash
# shellcheck disable=SC2034  # profile, prebuilt, allow_dirty, plugins: the calling script reads them
#
# The frame the three package scripts (scripts/package-windows.sh, package-linux.sh,
# package-macos.sh) share around what only one platform does (RB-100-54): their common options,
# the build time, the bundled plugins, the front ends, the texts beside the program, VERSION.txt
# and the reproducible tarball. scripts/lib/package.sh sources it, so a package script sources
# package.sh alone.
#
#   rb_package_defaults                          # profile=release prebuilt= allow_dirty=0
#   rb_package_option "$usage" "$@"; shift "$RB_PACKAGE_TAKEN"   # --profile, --plugins, --allow-dirty
#   rb_package_build_time "$commit"              # SOURCE_DATE_EPOCH, RB_BUILD_COMMIT, RB_BUILD_TIME
#   rb_package_bundled_plugins "$ROOT" "$prebuilt"   # the array plugins
#   rb_package_frontends "$ROOT"                 # ui/, agent/, sidecar/ built and checked
#   rb_package_texts "$ROOT" packaging/linux "$credits" "$STAGE" "${plugins[@]}"
#   rb_package_version_txt <file> "$version" "$TARGET" "$profile" <cef build> <node text>
#   rb_package_tar "$OUT" "<stage name>" "$TARBALL"   # reproducible under SOURCE_DATE_EPOCH
#
# The variables profile, prebuilt, allow_dirty and plugins are the calling script's: these
# functions set them, as the scripts' own loops did. Tests: scripts/tests/package-frame.sh.

# The options' defaults: the release profile, the plugins built here, a clean tree.
rb_package_defaults() {
    profile=release prebuilt="" allow_dirty=0
}

# One of the options every package script takes, at $2 (the line from there on, $1 the usage):
# --profile release|release-test, --plugins <dir> (an existing directory, made absolute against
# the current folder) and --allow-dirty. Sets RB_PACKAGE_TAKEN to the words it took; anything
# else prints the usage and exits 2.
rb_package_option() {
    local usage="$1"
    shift
    RB_PACKAGE_TAKEN=1
    case "$1" in
        --profile)
            [[ $# -ge 2 ]] || { echo "$usage" >&2; exit 2; }
            case "$2" in release | release-test) ;; *) echo "!! unknown profile '$2'" >&2; exit 2 ;; esac
                    profile="$2"
            RB_PACKAGE_TAKEN=2
            ;;
        --plugins)
            [[ $# -ge 2 && -d "$2" ]] || { echo "$usage (an existing directory)" >&2; exit 2; }
                    prebuilt="$(cd "$2" && pwd)"
            RB_PACKAGE_TAKEN=2
            ;;
            --allow-dirty) allow_dirty=1 ;;
        *) echo "$usage" >&2; exit 2 ;;
    esac
}

# The commit $1 (rb_package_commit) and its time, exported, so the binary (build.rs takes them
# verbatim), VERSION.txt and the archive's members name the same ones: SOURCE_DATE_EPOCH is the
# commit's time (rb_package_epoch), so two builds of one commit name the same time on every
# platform.
rb_package_build_time() {
    SOURCE_DATE_EPOCH="$(rb_package_epoch "$1")" || return $?
    RB_BUILD_COMMIT="$1"
    RB_BUILD_TIME="$(rb_package_iso_time "$SOURCE_DATE_EPOCH")" || return $?
    export SOURCE_DATE_EPOCH RB_BUILD_COMMIT RB_BUILD_TIME
}

# The bundled plugin packages into the array plugins: those of the directory $2 when given,
# else built here by scripts/build-plugins.sh of checkout $1 when it exists; none without either.
rb_package_bundled_plugins() {
    local root="$1" from="${2:-}" list package
    plugins=()
    [[ -n "$from" || -x "$root/scripts/build-plugins.sh" ]] || return 0
    list="$(rb_package_plugins "$root" "$from")" || return $?
    while IFS= read -r package; do [[ -z "$package" ]] || plugins+=("$package"); done <<< "$list"
}

# The front ends of checkout $1, built from their tracked sources and lock files: never a stale
# dist/. The sync agent and the page API are embedded by build.rs (RB-020-01, RB-020-08), so they
# are built before the app; a package without them would not sync and give the pages no
# window.__rbrowser.
rb_package_frontends() {
    local root="$1" dir built
    for dir in ui agent sidecar; do rb_build_frontend "$root/$dir" || return $?; done
    for built in ui/dist/index.html agent/dist/rb-agent.js agent/dist/rb-page-api.js sidecar/dist/main.js; do
        [[ -s "$root/$built" ]] || { echo "!! $built is missing after the build" >&2; return 1; }
    done
}

# The texts beside the program in folder $4: Chromium's credits $3 as licenses/chromium-credits.html,
# README.txt and NOTICE of the platform's packaging folder $2 (relative to checkout $1),
# THIRD-PARTY-LICENSES.txt, LICENSE and CHANGELOG.md; then the plugin packages $5... in plugins/.
rb_package_texts() {
    local root="$1" packaging="$2" credits="$3" dest="$4"
    shift 4
    [[ -f "$credits" ]] || { echo "!! no $credits: the Chromium licences cannot be shipped" >&2; return 1; }
    mkdir -p "$dest/licenses"
    install -m 644 "$credits" "$dest/licenses/chromium-credits.html"
    install -m 644 "$root/$packaging/README.txt" "$root/$packaging/NOTICE" \
        "$root/packaging/THIRD-PARTY-LICENSES.txt" "$root/LICENSE" "$root/CHANGELOG.md" "$dest/"
    if (($#)); then
        mkdir -p "$dest/plugins"
        install -m 644 "$@" "$dest/plugins/"
    fi
}

# VERSION.txt at $1: the version $2, the commit and the build time (rb_package_build_time), the
# target $3 and profile $4, the CEF build $5 and the Node runtime $6 (its version and checksum).
rb_package_version_txt() {
    printf '%s\n' "rBrowser $2" "commit $RB_BUILD_COMMIT" "built $RB_BUILD_TIME" \
        "target $3, profile $4" "cef $5" "node $6" > "$1"
}

# Packs the folder $2 of directory $1 into the gzip tarball $3, the folder at the top, with
# Python's tarfile - reproducible as rb_package_zip is: the members sorted by name, owned by 0:0
# without names, the modes only 0755 (a folder, or a file with any execute bit), 0644 or a link's
# 0777, and under SOURCE_DATE_EPOCH every member dated to it; the gzip header carries no name and
# no time. Without SOURCE_DATE_EPOCH a member keeps its file's time. A folder that carries the
# portable mode's marker or data is refused first (rb_package_unportable).
rb_package_tar() {
    local dir="$1" name="$2" tarball="$3"
    rb_package_unportable "$dir/$name" || return 1
    if ! python3 -I - "$dir" "$name" "$tarball" "${SOURCE_DATE_EPOCH:-}" << 'PY'; then
import gzip
import os
import sys
import tarfile

base, name, target, epoch = sys.argv[1:5]
paths = []
for folder, dirs, files in os.walk(os.path.join(base, name)):
    paths.append(folder)
    paths.extend(os.path.join(folder, entry) for entry in files)
    # A link to a folder is packed as the link; os.walk does not follow it.
    paths.extend(os.path.join(folder, entry) for entry in dirs if os.path.islink(os.path.join(folder, entry)))
members = sorted((os.path.relpath(path, base).replace(os.sep, "/"), path) for path in paths)
with open(target, "wb") as raw, \
        gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0, compresslevel=6) as packed, \
        tarfile.open(fileobj=packed, mode="w", format=tarfile.GNU_FORMAT) as package:
    for member, path in members:
        info = package.gettarinfo(path, member)
        info.uid = info.gid = 0
        info.uname = info.gname = ""
        info.mtime = int(epoch) if epoch else int(info.mtime)
        if info.isdir():
            info.mode = 0o755
        elif info.issym():
            info.mode = 0o777
        else:
            info.mode = 0o755 if info.mode & 0o111 else 0o644
        if info.isreg():
            with open(path, "rb") as source:
                package.addfile(info, source)
        else:
            package.addfile(info)
PY
        rm -f "$tarball"
        echo "!! $tarball could not be written" >&2
        return 1
    fi
}
