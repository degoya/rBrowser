# shellcheck shell=bash
#
# The stages of scripts/check.sh --preflight, the mode that compiles nothing (RB-100-49). Sourced
# by check.sh after its stage(), skip() and missing(), from the checkout root; it reads check.sh's
# LIMIT, ROOT and JOBS (scripts/lib/jobs.sh) and the pinned versions of scripts/lib/tool-versions.sh.
#
#   source "$ROOT/scripts/lib/preflight.sh"
#   preflight                 # every preflight stage, in the order of `summary`
#   script_tests              # scripts/tests/*.sh, JOBS at a time
#
# Tests: scripts/tests/check.sh (check.sh --preflight on a scratch repository).
# shellcheck disable=SC2317,SC2329  # the stage functions are called through stage(), not directly

syntax() {
    local file status=0
    while IFS= read -r -d '' file; do
        bash -n "$file" || status=1
    done < <(rb_shell_scripts)
    while IFS= read -r -d '' file; do
        python3 -c 'import ast, sys; ast.parse(open(sys.argv[1], encoding="utf-8").read(), sys.argv[1])' \
            "$file" || status=1
    done < <(find scripts .claude/hooks -type f -name '*.py' -print0 2> /dev/null)
    return "$status"
}

run_shellcheck() {
    local files=()
    while IFS= read -r -d '' file; do files+=("$file"); done < <(rb_shell_scripts)
    shellcheck -x -P SCRIPTDIR "${files[@]}"
}

# Every scripts/tests/*.sh, JOBS (RB_JOBS) at a time: each works in a mktemp -d of its own and
# none writes into the checkout, so none shares a path with another. Each one's output is kept
# apart and printed in the order of the files, under its name and with its time; the red ones are
# named again on the last line, where the stage's tail shows them.
script_tests() {
    local out test i running=0 code took red=() tests=()
    for test in scripts/tests/*.sh; do
        [[ -e "$test" ]] && tests+=("$test")
    done
    out="$(mktemp -d)"
    for i in "${!tests[@]}"; do
        if [[ "$running" -ge "$JOBS" ]]; then
            wait -n || true
            running=$((running - 1))
        fi
        (
            started="$SECONDS" code=0
            bash "${tests[$i]}" > "$out/$i.log" 2>&1 < /dev/null || code=$?
            echo "$code $((SECONDS - started))" > "$out/$i.status"
        ) &
        running=$((running + 1))
    done
    wait
    for i in "${!tests[@]}"; do
        echo "==> ${tests[$i]}"
        cat "$out/$i.log" 2> /dev/null || true
        read -r code took 2> /dev/null < "$out/$i.status" || code="no status" took="?"
        echo "    (${tests[$i]}: exit $code, ${took}s)"
        [[ "$code" == 0 ]] || red+=("${tests[$i]}")
    done
    rm -rf "$out"
    if [[ ${#red[@]} -eq 0 ]]; then
        echo "==> ${#tests[@]} of ${#tests[@]} script tests passed"
        return 0
    fi
    echo "!! ${#red[@]} of ${#tests[@]} script tests failed: ${red[*]}"
    return 1
}

# gitleaks over the tracked and the new (not ignored) files of the working tree, copied out and
# scanned from inside so that .gitleaks.toml applies and target/ is never read.
secret_scan() {
    local scanner="$1" copy status=0
    copy="$(mktemp -d)"
    git ls-files -z --cached --others --exclude-standard \
        | tar --null --ignore-failed-read -T - -cf - 2> /dev/null | tar -xf - -C "$copy" || status=$?
    if [[ "$status" -ne 0 || -z "$(find "$copy" -type f -print -quit)" ]]; then
        echo "!! copying the working tree for the scan failed (exit $status); nothing was scanned"
        rm -rf "$copy"
        return 1
    fi
    (cd "$copy" && "$scanner" dir . --no-banner --redact --exit-code 1) || status=$?
    rm -rf "$copy"
    [[ "$status" -eq 0 ]] || echo "!! a real secret is removed at the source; a fixture gets an entry in .gitleaks.toml"
    return "$status"
}

# Whitespace errors in the working tree against HEAD, or against the empty tree before the first
# commit, new files included. The new files are marked intent-to-add in a copy of the index, so
# the real one is never touched.
diff_check() {
    local base index status=0
    base="$(git rev-parse -q --verify HEAD || git hash-object -t tree /dev/null)"
    index="$(mktemp -u)"
    cp "$(git rev-parse --git-path index)" "$index" 2> /dev/null || true
    GIT_INDEX_FILE="$index" git add -A -N . || status=$?
    [[ "$status" -ne 0 ]] || GIT_INDEX_FILE="$index" git diff --check "$base" || status=$?
    rm -f "$index"
    return "$status"
}

# The front ends that exist (ui/, agent/, sidecar/, and the plugins' npm workspace plugins/ -
# the page-script, panel and runner projects under plugins/<id>/, one lock file and one install;
# RB-080-25), and the end-to-end harness tests/e2e/ (its helpers' type check and Vitest tests;
# RB-099-02), one per line: those with a package.json.
npm_packages() {
    local dir
    for dir in ui agent sidecar plugins tests/e2e; do
        [[ -f "$dir/package.json" ]] && echo "$dir"
    done
    return 0
}

# `npm ci` when node_modules/ is missing or older than package-lock.json (scripts/lib/npm.sh),
# then `npm run build && npm test` in front end $1, with the node .nvmrc pins
# (rb_use_pinned_node: fnm or nvm activate it for the rest of the run; without it this stage
# fails with the install command, and the run goes on). In plugins/ the build runs every
# workspace member, the tests are one Vitest run over all of them (plugins/vitest.config.ts; a
# failure names the member's package; RB-100-60). The preflight takes no lock, so each npm stage first waits for RB_MIN_FREE_MB of free
# memory (rb_wait_for_memory): several agents' preflights at once, each with its own Vite builds
# and Vitest workers, took WSL down on 2026-11-15.
npm_check() {
    local dir="$1"
    rb_wait_for_memory
    rb_use_pinned_node "$ROOT" || return 1
    rb_npm_install_if_stale "$dir" || return 1
    (cd "$dir" && npm run build && npm test)
}

# The installed ShellCheck's version; scripts/lib/tool-versions.sh pins one, since another
# version reads the scripts differently.
shellcheck_version() {
    shellcheck --version | sed -n 's/^version: //p'
}

# The workflows actionlint reads: the repository's own and the SDK's (RB-090-04). shellcheck, when
# installed, lints their `run:` blocks too.
run_actionlint() {
    local files=()
    while IFS= read -r -d '' file; do files+=("$file"); done < <(find .github/workflows sdk/ci \
        -type f \( -name '*.yml' -o -name '*.yaml' \) -print0 2> /dev/null | sort -z)
    if [[ ${#files[@]} -eq 0 ]]; then
        echo "no workflows"
        return 0
    fi
    actionlint "${files[@]}"
}

preflight() {
    echo "==> preflight"
    stage fmt cargo fmt --all --check
    stage syntax syntax
    if command -v shellcheck > /dev/null 2>&1; then
        stage shellcheck run_shellcheck
        local found
        found="$(shellcheck_version)"
        [[ "$found" == "$RB_SHELLCHECK_VERSION" ]] || missing shellcheck-version \
            "$found installed, $RB_SHELLCHECK_VERSION pinned (AGENTS.md, Toolchain)"
    else
        missing shellcheck "not installed (AGENTS.md, Toolchain)"
    fi
    stage script-tests script_tests
    local scanner
    scanner="${GITLEAKS:-$(command -v gitleaks || true)}"
    if [[ -n "$scanner" ]]; then
        stage gitleaks secret_scan "$scanner"
    else
        missing gitleaks "not installed (AGENTS.md, Toolchain)"
    fi
    stage diff-check diff_check
    if [[ -x scripts/archive-jobs.sh ]]; then
        stage archive-jobs scripts/archive-jobs.sh --check
    else
        skip archive-jobs "scripts/archive-jobs.sh is missing"
    fi
    # The 500-line rule without compiling (scripts/lib/lint-files.sh).
    stage file-length rb_file_length "$LIMIT"
    stage links python3 -I scripts/lib/check_links.py .
    # The settings lint and the wiki's settings reference (RB-010-02, docs/settings.md).
    stage settings scripts/check-settings.sh
    # Every core settings key is read by some code (RB-094-30).
    stage settings-read scripts/check-settings-read.sh
    stage settings-ref scripts/settings-reference.sh --check
    # The wiki's keyboard reference from schema/commands.v1.json (RB-010-17).
    stage keyboard-ref scripts/keyboard-reference.sh --check
    # The wiki's MCP tool reference from schema/mcp-tools.v1.json (RB-030-08).
    stage mcp-ref scripts/mcp-reference.sh --check
    # The GitHub workflows (RB-090-04): every action pinned to a commit, and actionlint.
    stage actions-pinned scripts/check-actions-pinned.sh
    if command -v actionlint > /dev/null 2>&1; then
        stage actionlint run_actionlint
        local linted
        linted="$(actionlint --version | head -n 1)"
        [[ "$linted" == "$RB_ACTIONLINT_VERSION" ]] || missing actionlint-version \
            "$linted installed, $RB_ACTIONLINT_VERSION pinned (AGENTS.md, Toolchain)"
    else
        missing actionlint "not installed (AGENTS.md, Toolchain; scripts/ci-tools.sh linters)"
    fi
    stage i18n scripts/check-i18n.sh
    if cargo deny --version > /dev/null 2>&1; then
        stage deny cargo deny --offline check
    else
        missing deny "cargo-deny is not installed (AGENTS.md, Toolchain)"
    fi
    stage version scripts/set-version.sh --check
    stage tool-versions scripts/tool-versions.sh --check
    local dir
    while IFS= read -r dir; do
        if command -v npm > /dev/null 2>&1; then
            stage "npm-${dir//\//-}" npm_check "$dir"
            # The bytes each shell page loads at once, read from the build just made (RB-099-20).
            if [[ "$dir" == ui ]]; then
                stage bundle-budget scripts/bundle-budget.sh
            fi
        else
            missing "npm-${dir//\//-}" "npm is not installed (.nvmrc pins Node)"
        fi
    done < <(npm_packages)
}
