#!/usr/bin/env bash
#
# scripts/check-settings.sh's settings mentions (scripts/lib/settings_links.py) against small
# repositories in a temp directory: a text that names a settings path is a link (RB-094-21) - in
# crates/rbrowser/data/settings-links.json, mapped to a place that opens, or unlinked with why;
# a secret key's link opens the panel that edits it (RB-094-27); a path that starts with a
# category's title, without "Settings" in front, and a text that only says "in the settings"
# count as well (RB-100-67).
#
# Python only, compiles nothing: check.sh --preflight runs it.
#
#   scripts/tests/settings-links-lint.sh
# shellcheck disable=SC2016  # the Python edits are single-quoted on purpose
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRATCH="$(mktemp -d)"
trap 'rm -rf "$SCRATCH"' EXIT
LINT="$ROOT/scripts/check-settings.sh"

# shellcheck source=lib/expect.sh
source "$ROOT/scripts/tests/lib/expect.sh"
# shellcheck source=lib/settings-fixture.sh
source "$ROOT/scripts/tests/lib/settings-fixture.sh"

# RB-094-21: a text that names a settings path ("Settings > ...", "Settings › ...") is a link -
# its key is in crates/rbrowser/data/settings-links.json, mapped to a place that opens, or listed
# as unlinked with why; the settings window's own texts and MCP tool descriptions need none. A
# panel's `openSettings('<key>')` and a page's `setting-key="<key>"` are settings targets too.
MENTIONS='doc["sync"] = {"notice": {"off": "Scrolling is off. Switch it on in Settings > Sync > Scroll."}}
doc["phone"] = {"hint": "Turn off the phone'"'"'s blocker (Settings › Security)."}
doc["settings"]["key"]["sync"]["scroll"]["help"] = "Off by default; see Settings > Sync."'
PLUGIN_MENTION='doc["plugin"]["seo"]["panel"] = {"off": "Titles are not checked (Settings > Checks > SEO)."}
doc["plugin"]["seo"]["tools"] = {"check": "Checks titles (default: Settings > Checks > SEO)."}'
LINKS_TABLE='{"links": {"sync.notice.off": "sync.scroll", "plugin.seo.panel.off": "seo.titleLength"},
 "unlinked": {"phone.hint": "the phone'"'"'s own Settings app"}}'

fixture="$(settings_fixture "$SCRATCH/mentions-missing")"
edit_json "$fixture/locales/en.json" "$MENTIONS"
edit_json "$fixture/plugins/seo/locales/en.json" "$PLUGIN_MENTION"
run_status "$LINT" "$fixture"
expect_status "a settings mention without a link fails" 1
expect_output "the core text is named" \
    "locales/en.json: \`sync.notice.off\` names a settings path but links nowhere"
expect_output "the other arrow counts too" \
    "locales/en.json: \`phone.hint\` names a settings path but links nowhere"
expect_output "the plugin's text is named" \
    "plugins/seo/locales/en.json: \`plugin.seo.panel.off\` names a settings path but links nowhere"
expect_true "the settings window's help needs no link" '[[ "$output" != *"sync.scroll.help"* ]]'
expect_true "an MCP tool description needs no link" '[[ "$output" != *"plugin.seo.tools.check"* ]]'

fixture="$(settings_fixture "$SCRATCH/mentions-linked")"
edit_json "$fixture/locales/en.json" "$MENTIONS"
edit_json "$fixture/plugins/seo/locales/en.json" "$PLUGIN_MENTION"
mkdir -p "$fixture/crates/rbrowser/data" "$fixture/plugins/seo/web/src/panel" "$fixture/ui/src/x"
printf '%s\n' "$LINKS_TABLE" > "$fixture/crates/rbrowser/data/settings-links.json"
printf "panel.openSettings('seo.titleLength');\n" > "$fixture/plugins/seo/web/src/panel/off.ts"
printf '<SettingLink setting-key="sync.scroll" @open="send" />\n<SettingLink :setting-key="AREA" />\n' \
    > "$fixture/ui/src/x/Off.vue"
printf "const line = { tone: 'error', text, setting: { key: 'seo', label } };\n" \
    > "$fixture/plugins/seo/web/src/panel/line.ts"
run_status "$LINT" "$fixture"
expect_status "every mention linked or unlinked with a reason passes" 0
expect_output "the mentions are counted" "3 settings mentions"
expect_output "a panel's, its status line's and a page's link are targets" "3 notice targets"

fixture="$(settings_fixture "$SCRATCH/mentions-bad")"
edit_json "$fixture/locales/en.json" "$MENTIONS"
mkdir -p "$fixture/crates/rbrowser/data" "$fixture/plugins/seo/web/src/panel"
printf '%s\n' '{"links": {"sync.notice.off": "sync.nothing", "sync.gone": "sync.scroll"},
 "unlinked": {"phone.hint": " "}}' > "$fixture/crates/rbrowser/data/settings-links.json"
printf "panel.openSettings('seo.nothing');\n" > "$fixture/plugins/seo/web/src/panel/off.ts"
run_status "$LINT" "$fixture"
expect_status "a link that opens nothing, a stale row and an unlinked text without why fail" 1
expect_output "the target is named" \
    "settings-links.json: \`sync.notice.off\` links to \`sync.nothing\`, which is no key, category, section or key prefix"
expect_output "a row whose text names no settings path is named" \
    "settings-links.json: \`sync.gone\` is no text that names a settings path"
expect_output "an unlinked text needs its reason" \
    "settings-links.json: unlinked \`phone.hint\` says not why"
expect_output "a panel's target is checked" \
    "plugins/seo/web/src/panel/off.ts:1: settings target \`seo.nothing\` is no key"

printf '{ "links": ' > "$fixture/crates/rbrowser/data/settings-links.json"
run_status "$LINT" "$fixture"
expect_status "a table that is not JSON fails" 1
expect_output "the table is named" "crates/rbrowser/data/settings-links.json: not JSON"

# RB-094-27: a secret key is no setting of the window. Its `x-panel` names the panel of its plugin
# that edits it; a link to it - in the table (its text names no settings path) or a notice's
# target - opens that panel. A link to a secret key without one, an x-panel on another key, one
# of no panel of the plugin or of another shape, and a panel link whose text names a settings
# path fail.
VAULT='doc["properties"]["vault"] = {"type": "object", "default": {},
  "x-category": "checks", "x-section": "seo", "x-order": 2, "x-scope": ["local"],
  "x-local-only": True, "x-protected": True, "x-secret": True,
  "x-panel": {"panel": "seo", "tab": "vault"}}'
VAULT_TEXTS='doc["plugin"]["seo"]["settings"]["vault"] = {"label": "Vault", "description": "Kept here.", "help": "Kept on this machine."}
doc["plugin"]["seo"]["panel"] = {"vaultGone": "The vault (SEO › Vault) does not read."}'
vault_fixture() {
    local fixture
    fixture="$(settings_fixture "$1")"
    edit_json "$fixture/plugins/seo/settings.schema.json" "$VAULT"
    edit_json "$fixture/plugins/seo/locales/en.json" "$VAULT_TEXTS"
    printf '\n[[panels]]\nid = "seo"\ntitle = "plugin.seo.panel.title"\nentry = "panel/index.html"\n' \
        >> "$fixture/plugins/seo/manifest.toml"
    mkdir -p "$fixture/crates/rbrowser/data" "$fixture/plugins/seo/web/src/panel"
    printf '%s\n' '{"links": {"plugin.seo.panel.vaultGone": "seo.vault"}, "unlinked": {}}' \
        > "$fixture/crates/rbrowser/data/settings-links.json"
    printf "const line = { tone: 'error', text, setting: { key: 'seo.vault', label } };\n" \
        > "$fixture/plugins/seo/web/src/panel/line.ts"
    printf '%s\n' "$fixture"
}

fixture="$(vault_fixture "$SCRATCH/vault-ok")"
run_status "$LINT" "$fixture"
expect_status "a secret key linked to the panel that edits it passes" 0
expect_output "its status line's link is a target" "1 notice targets"

fixture="$(vault_fixture "$SCRATCH/vault-no-panel")"
edit_json "$fixture/plugins/seo/settings.schema.json" 'del doc["properties"]["vault"]["x-panel"]'
run_status "$LINT" "$fixture"
expect_status "a link to a secret key without its panel fails" 1
expect_output "the table's link is refused" \
    "settings-links.json: \`plugin.seo.panel.vaultGone\` links to \`seo.vault\`, a secret key: it is not in the settings window and names no panel (x-panel)"
expect_output "the notice's target is refused" \
    "plugins/seo/web/src/panel/line.ts:1: settings target \`seo.vault\` is a secret key: it is not in the settings window and names no panel (x-panel)"

fixture="$(vault_fixture "$SCRATCH/vault-unknown-panel")"
edit_json "$fixture/plugins/seo/settings.schema.json" 'doc["properties"]["vault"]["x-panel"]["panel"] = "keys"'
run_status "$LINT" "$fixture"
expect_status "an x-panel of no panel of the plugin fails" 1
expect_output "the panel is named" "seo.vault: x-panel names \`keys\`, no panel of plugin seo"

fixture="$(vault_fixture "$SCRATCH/vault-shape")"
edit_json "$fixture/plugins/seo/settings.schema.json" 'doc["properties"]["vault"]["x-panel"] = "seo"'
run_status "$LINT" "$fixture"
expect_status "an x-panel of another shape fails" 1
expect_output "the shape is named" 'seo.vault: x-panel is not {"panel": <id>, "tab": <id>}'

fixture="$(vault_fixture "$SCRATCH/vault-not-secret")"
edit_json "$fixture/plugins/seo/settings.schema.json" \
    'doc["properties"]["titleLength"]["x-panel"] = {"panel": "seo"}'
run_status "$LINT" "$fixture"
expect_status "an x-panel on a key that is no secret fails" 1
expect_output "the rule is named" "seo.titleLength: x-panel is only on an x-secret key"

fixture="$(vault_fixture "$SCRATCH/vault-settings-text")"
edit_json "$fixture/plugins/seo/locales/en.json" \
    'doc["plugin"]["seo"]["panel"]["vaultGone"] = "The vault (Settings > Checks > SEO) does not read."'
run_status "$LINT" "$fixture"
expect_status "a panel link whose text names a settings path fails" 1
expect_output "the text is named" \
    "settings-links.json: \`plugin.seo.panel.vaultGone\` opens the panel seo.seo#vault but its text names a settings path"
# RB-100-67: a path that starts with a settings category's title ("Engines › iOS › ...", the
# titles of the catalogue, not a list) names a setting as well as one after "Settings", and a
# text that only says "in the settings" names one without its path. Another program's menu
# ("Xcode › Window") and a panel's place ("API client › Variables") are no settings path.
PATHS='doc["ios"] = {
  "bootTimeout": "The simulator did not boot (Engines › iOS › Simulator boot timeout)",
  "vague": "Choose another runtime in the settings.",
  "xcode": "Open Xcode › Window › Devices and Simulators.",
  "vars": "Set them in API client › Variables."}'

fixture="$(settings_fixture "$SCRATCH/paths-missing")"
edit_json "$fixture/locales/en.json" "$PATHS"
run_status "$LINT" "$fixture"
expect_status "a category path and a text that only says the settings fail without a row" 1
expect_output "a path after a category's title is a mention" \
    "locales/en.json: \`ios.bootTimeout\` names a settings path but links nowhere"
expect_output "a text that only says the settings is a mention" \
    "locales/en.json: \`ios.vague\` says \"in the settings\" but names no path"
expect_true "another program's menu is no mention" '[[ "$output" != *"ios.xcode"* ]]'
expect_true "a panel's place is no mention" '[[ "$output" != *"ios.vars"* ]]'

fixture="$(settings_fixture "$SCRATCH/paths-linked")"
edit_json "$fixture/locales/en.json" "$PATHS"
mkdir -p "$fixture/crates/rbrowser/data"
printf '%s\n' '{"links": {"ios.bootTimeout": "sync.scroll"},
 "unlinked": {"ios.vague": "the setting is only known at run time"}}' \
    > "$fixture/crates/rbrowser/data/settings-links.json"
run_status "$LINT" "$fixture"
expect_status "a category path linked and a vague text unlinked with why pass" 0
expect_output "both are counted" "2 settings mentions"

printf '%s\n' '{"links": {"ios.bootTimeout": "sync.scroll", "ios.vague": "sync.scroll"}, "unlinked": {}}' \
    > "$fixture/crates/rbrowser/data/settings-links.json"
run_status "$LINT" "$fixture"
expect_status "a link whose text names no path fails" 1
expect_output "the text is to name the path" \
    "settings-links.json: \`ios.vague\` links to \`sync.scroll\` but its text names no settings path: name it (Settings › ...)"

finish_tests settings-links-lint
