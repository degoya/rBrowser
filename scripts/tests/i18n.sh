#!/usr/bin/env bash
#
# scripts/lib/merge_locales.py and scripts/lib/check_i18n.py against small trees built in a temp
# directory. The merge: parts land in en.json nested and sorted, a second run is a no-op, --check
# tells a pending part, a conflict (with en.json or between parts), a malformed message and a key
# that is a text and a prefix at once write nothing, --prune removes the parts. The lint: a clean
# tree passes; an unknown key in Rust or Vue, an unused key, raw text in a template, a malformed
# plural and a non-canonical en.json fail; a key only a part holds and a family looked up by a
# computed key pass; three dots, a > path and a pseudo-plural (s) fail, and so does a command
# title with Toggle, on/off or in Title Case (RB-099-22); raw text in a plugin template and a
# visible TypeScript string fail unless the allow list names them, and a stale entry fails
# (RB-110-19). A key of a plugin's catalogue no source of that plugin names or builds fails,
# unless an allow entry names the place that builds it (RB-100-56). Last, the Python message parser agrees with the shared format vectors
# (locales/tests/format-cases.json) that rb-i18n's tests hold the Rust side to.
#
# Pure python3 and bash: it runs in a second. check.sh --preflight runs it.
#
#   scripts/tests/i18n.sh
# shellcheck disable=SC2016  # the conditions are single-quoted on purpose: expect_true evaluates them
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
MERGE="$ROOT/scripts/lib/merge_locales.py"
LINT="$ROOT/scripts/lib/check_i18n.py"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT
TREE="$SCRATCH/repo"

# shellcheck source=lib/expect.sh
source "$ROOT/scripts/tests/lib/expect.sh"
# shellcheck disable=SC2034  # `status` is read inside the eval of expect()
merge() { python3 "$MERGE" --root "$TREE" "$@" > "$SCRATCH/out" 2>&1 && status=0 || status=$?; }
# shellcheck disable=SC2034
lint() { python3 "$LINT" "$TREE" > "$SCRATCH/out" 2>&1 && status=0 || status=$?; }
has() { grep -qF -- "$1" "$SCRATCH/out"; }
fresh() {
    rm -rf "$TREE"
    mkdir -p "$TREE/locales/parts" "$TREE/crates/demo/src" "$TREE/ui/src"
    printf '{}\n' > "$TREE/locales/en.json"
    touch "$TREE/locales/parts/.gitkeep"
}

# --- merge ---------------------------------------------------------------------------------
fresh
printf '{"toolbar": {"reload": "Reload"}, "grid": {"views": "{count, plural, one {# view} other {# views}}"}}' \
    > "$TREE/locales/parts/RB-010-07.json"
printf '{"config": {"error": {"parse": "Cannot read {path}"}}, "toolbar": {"reload": "Reload"}}' \
    > "$TREE/locales/parts/RB-010-01.json"
merge --check
expect_true "check tells a pending part" '[[ $status -eq 1 ]]'
merge
expect_true "the parts are merged" '[[ $status -eq 0 ]]'
expected='{
  "config": {
    "error": {
      "parse": "Cannot read {path}"
    }
  },
  "grid": {
    "views": "{count, plural, one {# view} other {# views}}"
  },
  "toolbar": {
    "reload": "Reload"
  }
}'
expect "en.json is nested and sorted" "$expected" "$(cat "$TREE/locales/en.json")"
cp "$TREE/locales/en.json" "$SCRATCH/first"
merge
expect_true "a second run is a no-op" '[[ $status -eq 0 ]] && cmp -s "$SCRATCH/first" "$TREE/locales/en.json" && has "up to date"'
merge --check
expect_true "check passes once merged" '[[ $status -eq 0 ]]'

printf '{"toolbar": {"reload": "Refresh"}}' > "$TREE/locales/parts/RB-010-09.json"
merge
expect_true "a conflict with en.json writes nothing" '[[ $status -eq 1 ]] && has "conflict: \`toolbar.reload\`" && cmp -s "$SCRATCH/first" "$TREE/locales/en.json"'
rm "$TREE/locales/parts/RB-010-09.json"
printf '{"grid": {"title": "Grid"}}' > "$TREE/locales/parts/RB-010-20.json"
printf '{"grid": {"title": "Layout"}}' > "$TREE/locales/parts/RB-010-21.json"
merge
expect_true "a conflict between two parts writes nothing" '[[ $status -eq 1 ]] && has "RB-010-21.json" && cmp -s "$SCRATCH/first" "$TREE/locales/en.json"'
rm "$TREE/locales/parts/RB-010-2"*.json
printf '{"grid": {"bad": "{count, plural, one {# view}}"}}' > "$TREE/locales/parts/RB-010-22.json"
merge
expect_true "a malformed plural is refused" '[[ $status -eq 1 ]] && has "needs an \`other\` branch"'
printf '{"grid": {"views": {"short": "Views"}}}' > "$TREE/locales/parts/RB-010-22.json"
merge
expect_true "a key that is a text and a prefix is refused" '[[ $status -eq 1 ]] && has "prefix"'
printf '{"grid": {"a": "A", "a": "B"}}' > "$TREE/locales/parts/RB-010-22.json"
merge
expect_true "a key given twice in one part is refused" '[[ $status -eq 1 ]] && has "given twice"'
rm "$TREE/locales/parts/RB-010-22.json"
merge --prune
expect_true "prune removes the parts and keeps .gitkeep" '[[ $status -eq 0 && -z "$(find "$TREE/locales/parts" -name "*.json")" && -e "$TREE/locales/parts/.gitkeep" ]]'
merge --check --prune
expect_true "check and prune exclude each other" '[[ $status -eq 2 ]]'

# --- lint ----------------------------------------------------------------------------------
fresh
printf '{\n  "grid": {\n    "views": "{count, plural, one {# view} other {# views}}"\n  },\n  "toolbar": {\n    "reload": "Reload",\n    "zoom": {\n      "in": "Zoom in"\n    }\n  }\n}\n' \
    > "$TREE/locales/en.json"
cat > "$TREE/crates/demo/src/lib.rs" <<'EOF'
/// `t!("toolbar.documented")` in a comment is no lookup.
pub fn label() -> String {
    rb_i18n::t!(
        "grid.views",
        count = 3
    )
}
EOF
cat > "$TREE/ui/src/Toolbar.vue" <<'EOF'
<script setup lang="ts">
const zoom = (dir: string) => t(`toolbar.zoom.${dir}`)
</script>
<template>
  <!-- A comment with Words is no text -->
  <button :title="t('toolbar.reload')">{{ t('toolbar.reload') }}</button>
  <span>{{ count > 1 ? '+' : '-' }} &times; 42</span>
</template>
EOF
lint
expect_true "a clean tree passes" '[[ $status -eq 0 ]] && has "3 key(s)"'

cp "$TREE/ui/src/Toolbar.vue" "$SCRATCH/Toolbar.vue"
printf '<template><b>{{ $t("toolbar.missing") }}</b></template>\n' > "$TREE/ui/src/Missing.vue"
lint
expect_true "an unknown key in a .vue file fails" '[[ $status -eq 1 ]] && has "ui/src/Missing.vue:1: \`toolbar.missing\`"'
rm "$TREE/ui/src/Missing.vue"
printf 'fn x() -> String { t("config.error.nope") }\n' > "$TREE/crates/demo/src/more.rs"
lint
expect_true "an unknown key in Rust fails" '[[ $status -eq 1 ]] && has "crates/demo/src/more.rs:1: \`config.error.nope\`"'
printf 'fn x() -> String { t(&format!("config.error.{}", 1)) }\n' > "$TREE/crates/demo/src/more.rs"
lint
expect_true "a computed key is no unknown key" '[[ $status -eq 0 ]]'
rm "$TREE/crates/demo/src/more.rs"

printf '<template>\n  <button>Save</button>\n</template>\n' > "$TREE/ui/src/Raw.vue"
lint
expect_true "raw text in a template fails" '[[ $status -eq 1 ]] && has "ui/src/Raw.vue:2: raw text \`Save\`"'
printf '<template>\n  <input placeholder="Search" :title="t(%s)">\n</template>\n' "'toolbar.reload'" > "$TREE/ui/src/Raw.vue"
lint
expect_true "a raw visible attribute fails" '[[ $status -eq 1 ]] && has "placeholder=\"Search\""'
rm "$TREE/ui/src/Raw.vue"

# --- raw text in the plugins and in TypeScript (RB-110-19) -----------------------------------
mkdir -p "$TREE/plugins/demo/web/src/panel" "$TREE/plugins/web-common/panel-ui/src" "$TREE/scripts/lib"
printf '<template>\n  <p>Nothing found</p>\n</template>\n' > "$TREE/plugins/demo/web/src/panel/Empty.vue"
lint
expect_true "raw text in a plugin template fails" '[[ $status -eq 1 ]] && has "plugins/demo/web/src/panel/Empty.vue:2: raw text \`Nothing found\`"'
rm "$TREE/plugins/demo/web/src/panel/Empty.vue"
printf "export const item = { label: 'Open the file', icon: 'i-lucide-file' };\n" > "$TREE/plugins/web-common/panel-ui/src/menu.ts"
lint
expect_true "a visible TS string in web-common fails" '[[ $status -eq 1 ]] && has "plugins/web-common/panel-ui/src/menu.ts:1: raw text \`label: '"'"'Open the file'"'"'\`"'
printf "export const item = { label: 'Saved' };\n" > "$TREE/ui/src/toast.ts"
lint
expect_true "a capitalised TS string in ui/src fails" 'has "ui/src/toast.ts:1: raw text \`label: '"'"'Saved'"'"'\`"'
rm "$TREE/ui/src/toast.ts"
printf "const ui = { title: 'text-sm font-normal', header: 'flex items-center gap-2 px-3' };\nconst kind = { label: 'GET', text: 'primary' };\nconst key = { label: t('panel.open') };\n// label: 'In a comment'\n" \
    > "$TREE/plugins/web-common/panel-ui/src/menu.ts"
lint
expect_true "class lists, lone words, keys and comments are no text" '! has "menu.ts"'
printf "import { it } from 'vitest';\nexport const fixture = { label: 'Desktop view' };\n" > "$TREE/plugins/demo/web/src/panel/spec.ts"
printf "export const sample = { label: 'Desktop view' };\n" > "$TREE/plugins/demo/web/src/panel/model.test.ts"
lint
expect_true "a file importing vitest and a test file show nothing" '! has "spec.ts" && ! has "model.test.ts"'
rm "$TREE/plugins/demo/web/src/panel/spec.ts" "$TREE/plugins/demo/web/src/panel/model.test.ts"
printf '<template>\n  <code>abc</code>\n</template>\n' > "$TREE/plugins/demo/web/src/panel/Legend.vue"
printf "export const sample = { label: 'Desktop view' };\n" > "$TREE/plugins/demo/web/src/panel/fixtures.ts"
printf '# why\nplugins/demo/web/src/panel/Legend.vue  abc\nplugins/demo/web/src/panel/fixtures.ts  *\n' > "$TREE/scripts/lib/i18n-raw-allow.txt"
lint
expect_true "the allow list lets a text and a whole file pass" '! has "Legend.vue" && ! has "fixtures.ts"'
printf '<template>\n  <code>xyz</code>\n</template>\n' > "$TREE/plugins/demo/web/src/panel/Legend.vue"
lint
expect_true "an allow entry that matches nothing fails" '[[ $status -eq 1 ]] && has "\`plugins/demo/web/src/panel/Legend.vue  abc\` is found nowhere" && has "raw text \`xyz\`"'
rm -rf "$TREE/plugins" "$TREE/scripts"

python3 - "$TREE/locales/en.json" <<'EOF'
import json, sys
path = sys.argv[1]
data = json.load(open(path))
data["toolbar"]["forgotten"] = "Forgotten"
open(path, "w").write(json.dumps(data, indent=2, sort_keys=True) + "\n")
EOF
lint
expect_true "an unused key fails" '[[ $status -eq 1 ]] && has "\`toolbar.forgotten\` is used nowhere"'
printf 'const KEY: &str = "toolbar.forgotten";\n' > "$TREE/crates/demo/src/keys.rs"
lint
expect_true "a key written as a literal counts as used" '[[ $status -eq 0 ]]'
mkdir -p "$TREE/crates/demo/src/x"
printf 'fn y() { t("toolbar.forgotten"); }\n' > "$TREE/crates/demo/src/x/keys_tests.rs"
rm "$TREE/crates/demo/src/keys.rs"
lint
expect_true "a key only a test names is unused" '[[ $status -eq 1 ]] && has "\`toolbar.forgotten\` is used nowhere"'
rm -r "$TREE/crates/demo/src/x"
printf '<template><i>{{ t("toolbar.parted") }}</i></template>\n' > "$TREE/ui/src/Part.vue"
printf '{"toolbar": {"parted": "From a part"}}' > "$TREE/locales/parts/RB-010-07.json"
python3 - "$TREE/locales/en.json" <<'EOF'
import json, sys
path = sys.argv[1]
data = json.load(open(path))
del data["toolbar"]["forgotten"]
open(path, "w").write(json.dumps(data, indent=2, sort_keys=True) + "\n")
EOF
lint
expect_true "a key only a part holds passes" '[[ $status -eq 0 ]]'
rm "$TREE/ui/src/Part.vue" "$TREE/locales/parts/RB-010-07.json"

printf '{"toolbar": {"reload": "Reload", "zoom": {"in": "Zoom in"}}, "grid": {"views": "{count, plural, one {# view} other {# views}}"}}\n' \
    > "$TREE/locales/en.json"
lint
expect_true "a non-canonical en.json fails" '[[ $status -eq 1 ]] && has "not canonical"'
printf '{\n  "grid": {\n    "views": "{count, plural, one {# view}}"\n  },\n  "toolbar": {\n    "reload": "Reload",\n    "zoom": {\n      "in": "Zoom in"\n    }\n  }\n}\n' \
    > "$TREE/locales/en.json"
lint
expect_true "a malformed plural in en.json fails" '[[ $status -eq 1 ]] && has "grid.views"'

# RB-080-90: no error code set into a text, no count without its plural form - a plugin's too.
printf '{\n  "grid": {\n    "views": "{count, plural, one {# view} other {# views}}"\n  },\n  "toolbar": {\n    "reload": "Reload",\n    "zoom": {\n      "in": "Zoom in"\n    }\n  }\n}\n' \
    > "$TREE/locales/en.json"
mkdir -p "$TREE/plugins/demo/locales"
printf '{"plugin": {"demo": {"panel": {"failed": "Failed: {code}", "marked": "Marked {count} elements in {views, plural, one {# view} other {# views}}.", "size": "{width} pixels wide; it {count} is"}}}}' \
    > "$TREE/plugins/demo/locales/en.json"
mkdir -p "$TREE/plugins/demo/src"
printf 'const KEYS: [&str; 3] = ["panel.failed", "panel.marked", "panel.size"];\n' > "$TREE/plugins/demo/src/lib.rs"
lint
expect_true "a {code} text fails" '[[ $status -eq 1 ]] && has "plugin.demo.panel.failed\` sets an error code"'
expect_true "a count without its plural form fails" '[[ $status -eq 1 ]] && has "\`{count} elements\` has no plural form"'
expect_true "a plural, a size and a verb pass" '! has "{views} views" && ! has "plugin.demo.panel.size"'
printf '{"plugin": {"demo": {"panel": {"marked": "Marked {count, plural, one {# element} other {# elements}}."}}}}' \
    > "$TREE/plugins/demo/locales/en.json"
lint
expect_true "the plural form passes" '[[ $status -eq 0 ]]'
rm -r "$TREE/plugins"

# --- no key walks into a prototype (security review c20) ----------------------------------
fresh
printf '{"plugin": {"demo": {"constructor": {"prototype": {"x": "Polluted"}}}}}' > "$TREE/locales/en.json"
lint
expect_true "a constructor or prototype segment is no key" '[[ $status -eq 1 ]] && has "plugin.demo.constructor.prototype.x"'

# --- every plugin command has its title (RB-080-82) ---------------------------------------
fresh
mkdir -p "$TREE/plugins/demo/locales"
printf 'id = "demo"\n[locales]\nen = "locales/en.json"\n[[commands]]\nid = "run"\ntitle = "plugin.demo.commands.run"\n' \
    > "$TREE/plugins/demo/manifest.toml"
printf '{"plugin": {"demo": {"commands": {"run": "Demo: run"}}}}' > "$TREE/plugins/demo/locales/en.json"
lint
expect_true "a plugin command with its title passes" '[[ $status -eq 0 ]]'
printf '{"plugin": {"demo": {"commands": {}}}}' > "$TREE/plugins/demo/locales/en.json"
lint
expect_true "a plugin command without its text fails" '[[ $status -eq 1 ]] && has "plugin.demo.commands.run"'
printf 'id = "demo"\n[locales]\nen = "locales/en.json"\n[[commands]]\nid = "run"\ntitle = "plugin.other.commands.run"\n' \
    > "$TREE/plugins/demo/manifest.toml"
lint
expect_true "a title below another plugin fails" '[[ $status -eq 1 ]] && has "not below plugin.demo."'
printf 'id = "demo"\n[[commands]]\nid = "run"\n' > "$TREE/plugins/demo/manifest.toml"
lint
expect_true "a plugin command without a title key fails" '[[ $status -eq 1 ]] && has "has no title key"'

# --- every key of a plugin's catalogue is used by that plugin (RB-100-56) -------------------
fresh
P="$TREE/plugins/demo"
mkdir -p "$P/locales" "$P/src" "$P/web/src/panel" "$P/runner/dist" "$TREE/crates/host/src" "$TREE/scripts/lib"
printf 'id = "demo"\n[locales]\nen = "locales/en.json"\n[[commands]]\nid = "run"\ntitle = "plugin.demo.commands.run"\n' \
    > "$P/manifest.toml"
printf '{"properties": {"width": {"type": "integer", "x-order": 1}, "mode": {"enum": ["dark"], "x-order": 2}}}\n' \
    > "$P/settings.schema.json"
cat > "$P/src/lib.rs" <<'EOF2'
plugin_skeleton!(PLUGIN_ID);
const RULES: &str = include_str!("../runner/dist/rules.json");
const SCROLLBAR: &str = "unneeded-scrollbar";
fn rule(id: &str) -> String { key(&format!("rules.{}", id)) }
fn finding(rule: &str) -> String { format!("plugin.demo.findings.{}", rule.replace('-', "_")) }
fn kind(id: &str) -> String { key(&format!("types.{id}.name")) }
EOF2
printf '[{"id": "accesskeys"}]\n' > "$P/runner/dist/rules.json"
cat > "$P/web/src/panel/App.ts" <<'EOF2'
export const title = t('panel.title');
export const align = (side: string) => t(`panel.align_${side}`);
export const any = (name: string) => t(`panel.${name}`);
EOF2
printf 'fn fail() -> Failure { error(Kind::Bad, "host_only") }\n' > "$TREE/crates/host/src/lib.rs"
printf '# the host half\nplugin.demo.errors.  crates/host/src  # error(): plugin.demo.errors.<name>\n' \
    > "$TREE/scripts/lib/i18n-plugin-keys-allow.txt"
base='"name": "Demo", "commands": {"run": "Demo: run"}, "types": {"dimmed": {"name": "Dimmed"}}, "findings": {"unneeded_scrollbar": "Scrollbar"}, "rules": {"accesskeys": "Access keys"}'
settings='"width": {"label": "Width", "help": "How wide"}, "option": {"mode": {"dark": "Dark"}}'
errors='"bad_args": "Bad: {reason}", "host_only": "Host"'
panel='"title": "Demo", "align_left": "Left"'
catalogue() {
    printf '{"plugin": {"demo": {%s, "settings": {%s}, "errors": {%s}, "panel": {%s}}}}\n' \
        "$base" "${1:-$settings}" "${2:-$errors}" "${3:-$panel}" > "$P/locales/en.json"
}
catalogue
lint
expect_true "keys named, built from a pattern, by the host, embedded or allowed pass" '[[ $status -eq 0 ]]'
catalogue "" "" "$panel, \"orphan\": \"Orphan\""
lint
expect_true "an unused panel key fails" '[[ $status -eq 1 ]] && has "plugins/demo/locales/en.json: \`plugin.demo.panel.orphan\` is used nowhere in its plugin"'
expect_true "a bare section looked up by a computed key covers no key" 'has "panel.orphan"'
printf 'fn orphan() -> String { key("panel.orphan") }\n' > "$P/src/lib_tests.rs"
mkdir -p "$TREE/plugins/other/src"
printf 'fn orphan() -> String { key("panel.orphan") }\n' > "$TREE/plugins/other/src/lib.rs"
lint
expect_true "a test or another plugin naming it does not count" '[[ $status -eq 1 ]] && has "plugin.demo.panel.orphan"'
printf 'export const orphan = t("panel.orphan");\n' > "$P/web/src/panel/orphan.ts"
lint
expect_true "the plugin naming it passes" '[[ $status -eq 0 ]]'
catalogue "$settings, \"gone\": {\"label\": \"Gone\"}"
lint
expect_true "the label of a setting the schema lacks fails" '[[ $status -eq 1 ]] && has "plugin.demo.settings.gone.label"'
catalogue "" "$errors, \"host_gone\": \"Gone\""
lint
expect_true "a key below an allow entry that its place does not build fails" '[[ $status -eq 1 ]] && has "plugin.demo.errors.host_gone"'
catalogue
printf 'plugin.demo.errors.  crates/host/src  # the host half\nplugin.demo.old.  crates/host/src  # gone\nplugin.demo.panel.  crates/nowhere  # moved\nplugin.demo.types.  crates/host/src\n' \
    > "$TREE/scripts/lib/i18n-plugin-keys-allow.txt"
lint
expect_true "an allow entry that covers nothing fails" '[[ $status -eq 1 ]] && has "\`plugin.demo.old.\` covers no key otherwise unused"'
expect_true "an allow entry whose place is gone fails" 'has "\`crates/nowhere\` does not exist"'
expect_true "an allow entry without a reason fails" 'has "i18n-plugin-keys-allow.txt:4: not"'
rm "$TREE/scripts/lib/i18n-plugin-keys-allow.txt"
lint
expect_true "without its allow entry a key the host builds fails" '[[ $status -eq 1 ]] && has "plugin.demo.errors.host_only"'

# --- typography and command titles (RB-099-22) ---------------------------------------------
fresh
printf '{\n  "settings": {\n    "chevron": "Open Settings › Capture › Video.",\n    "code": "A CSS path, [data-testid=\\"...\\"], forEach(...) or https://...",\n    "dots": "Loading...",\n    "ellipsis": "Loading…",\n    "palette": "Type > commands, @ views.",\n    "path": "Open Settings > Capture > Video.",\n    "plural": "{count} screenshot(s) saved.",\n    "unit": "Duration (s)"\n  }\n}\n' \
    > "$TREE/locales/en.json"
lint
expect_true "three dots fail" '[[ $status -eq 1 ]] && has "\`settings.dots\` writes ..."'
expect_true "the ellipsis passes" '! has "\`settings.ellipsis\`"'
expect_true "a > path fails" 'has "\`settings.path\` separates a path with >"'
expect_true "the › path and the palette prefix pass" '! has "\`settings.chevron\`" && ! has "\`settings.palette\`"'
expect_true "a pseudo-plural fails" 'has "\`settings.plural\` writes (s)"'
expect_true "and so does a unit in (s)" 'has "\`settings.unit\` writes (s)"'
expect_true "three dots in code pass" '! has "\`settings.code\`"'

fresh
mkdir -p "$TREE/schema" "$TREE/plugins/demo/locales"
printf '{"groups": [{"id": "view", "titleKey": "commands.group.view"}], "commands": [%s, %s, %s, %s, %s, %s, %s]}\n' \
    '{"id": "a", "titleKey": "commands.a"}' '{"id": "b", "titleKey": "commands.b"}' \
    '{"id": "c", "titleKey": "commands.c"}' '{"id": "d", "titleKey": "commands.d"}' \
    '{"id": "e", "titleKey": "commands.e"}' '{"id": "f", "titleKey": "commands.f"}' \
    '{"id": "g", "titleKey": "commands.g"}' > "$TREE/schema/commands.v1.json"
printf '{\n  "commands": {\n    "a": "Toggle the minimap",\n    "b": "Sync on/off",\n    "c": "Show or hide DevTools for the active view",\n    "d": "Switch the MCP server on or off",\n    "e": "Rulers: Show or Hide the Baseline Grid",\n    "f": "Measure the Web Vitals in the Chrome Web Store",\n    "g": "Open the Web Store with Basic Tools",\n    "group": {\n      "view": "View & Window"\n    }\n  }\n}\n' \
    > "$TREE/locales/en.json"
printf 'id = "demo"\n[locales]\nen = "locales/en.json"\n[[commands]]\nid = "run"\ntitle = "plugin.demo.commands.run"\n' \
    > "$TREE/plugins/demo/manifest.toml"
printf '{"plugin": {"demo": {"commands": {"run": "Image Overlay: Add Design"}}}}' > "$TREE/plugins/demo/locales/en.json"
lint
expect_true "a Toggle title fails" '[[ $status -eq 1 ]] && has "\`commands.a\`: \"Toggle the minimap\" says toggle"'
expect_true "an on/off title fails" 'has "\`commands.b\`: \"Sync on/off\" says on/off"'
expect_true "Show or hide and Switch ... on or off pass, names kept" '! has "\`commands.c\`" && ! has "\`commands.d\`"'
expect_true "a title in Title Case fails" 'has "\`commands.e\`: \"Rulers: Show or Hide the Baseline Grid\" is not in sentence case (Show, Hide, Baseline, Grid)"'
expect_true "a name of several words passes" '! has "\`commands.f\`"'
expect_true "its words alone are no names" 'has "\`commands.g\`: \"Open the Web Store with Basic Tools\" is not in sentence case (Web, Store, Basic, Tools)"'
expect_true "a plugin title too" 'has "\`plugin.demo.commands.run\`: \"Image Overlay: Add Design\" is not in sentence case (Overlay, Add, Design)"'
expect_true "a group title is a name and passes" '! has "commands.group.view"'

# --- the shared format vectors -------------------------------------------------------------
if python3 - "$ROOT/locales/tests/format-cases.json" "$ROOT/scripts/lib" > "$SCRATCH/out" 2>&1 <<'EOF'
import json, sys
sys.dont_write_bytecode = True
sys.path.insert(0, sys.argv[2])
from i18n_catalogue import message_error
doc = json.load(open(sys.argv[1]))
wrong = [c["message"] for c in doc["cases"] if message_error(c["message"])]
wrong += [m for m in doc["invalid"] if not message_error(m)]
print("\n".join(wrong))
sys.exit(1 if wrong else 0)
EOF
then
    ok "the Python parser agrees with the shared format vectors"
else
    fail "the Python parser agrees with the shared format vectors" "$(cat "$SCRATCH/out")"
fi

finish_tests i18n
