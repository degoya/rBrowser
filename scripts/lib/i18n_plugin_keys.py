"""Unused keys of the plugins' catalogues (RB-100-56), for check_i18n.py.

Every key of `plugins/<dir>/locales/en.json` (`plugin.<id>.<rest>`) must be used by that plugin.
A key counts as used when

* the plugin's own sources write it as a string - the whole key or `<rest>`, the form the
  plugin's `key()` and the panels' `t()` take: Rust, TypeScript and Vue, the page scripts, the
  panel's HTML, the manifest, data tables, and what the Rust embeds with `include_str!` (a rule
  table under `runner/dist/`); tests and their fixtures show nothing, other `dist/` is built;
* the host builds it for every plugin: `name` (the plugin's name in Settings and the status bar),
  `settings.<path>.label|description|help` and `settings.option.<path>.<value>` for a property
  `<path>` of the plugin's `settings.schema.json` (rb-settings' annotate, ui's optionNames), and
  `errors.bad_args` for a plugin that binds the skeleton (`plugin_skeleton!`, `bad_args`);
* a string of the plugin builds it from a pattern - `` `panel.align_${value}` ``,
  `format!("types.{id}.name")`, `'panel.blend_' + mode`: a pattern with fixed text beside its
  placeholder covers the keys it matches; a bare section (`panel.${x}`, `format!("errors.{c}")`,
  also after `plugin.<id>.`) covers a key only when the text its placeholder takes is itself a
  string of the plugin (an id's `-` read as `_`, capitals as lower case) or built in turn, so
  one generic lookup does not hide a whole section;
* the place an entry of the allow list `scripts/lib/i18n-plugin-keys-allow.txt` names builds
  it: an entry is a key prefix, the file or directory that builds those keys and the reason, for
  keys built outside the plugin (the host's half of a plugin); a key below the prefix counts
  when that place writes or builds it by the rules above. An entry whose place is missing, or
  that covers no key otherwise unused, fails - the list only shrinks.
"""

import json
import os
import re

from i18n_catalogue import flatten

ALLOW_LIST = os.path.join("scripts", "lib", "i18n-plugin-keys-allow.txt")
SKIPPED_DIRS = {"node_modules", "target", "dist", "locales"}
SOURCE_EXTENSIONS = (".rs", ".ts", ".tsx", ".vue", ".js", ".jsx", ".mjs", ".html", ".toml",
                     ".json")
# JSON that is no source of keys: the npm and TypeScript set-up, and the settings schema, whose
# properties _host_built reads.
NOT_SOURCES = {"package.json", "package-lock.json", "tsconfig.json", "settings.schema.json"}
TEST_FILE = re.compile(
    r"(^|/)(tests\.rs|testing\.rs|[^/]*_tests\.rs|[^/]*\.(test|spec)\.ts|fixtures\.ts|"
    r"test-setup\.ts)$|(^|/)tests?/")
IMPORTS_VITEST = re.compile(r"""^\s*import\b[^;]*?\bfrom\s+['"]vitest['"]""", re.M)
# A placeholder: `${...}` in a template literal, `{name}` / `{}` / `{0}` in a Rust format string.
PLACEHOLDER = r"(?:\$\{[^}\"'`\n]*\}|\{[\w:.?]*\})"
# A string of a source, read between quotes (a lookaround, so nested quotes are read too).
STRING = re.compile(r"(?<=[\"'`])([A-Za-z0-9_.@-]*(?:{0}[A-Za-z0-9_.@-]*)*)(?=[\"'`])".format(
    PLACEHOLDER))
SPLIT = re.compile(PLACEHOLDER)
SETTINGS_TEXTS = ("label", "description", "help")
SKELETON = re.compile(r"\bplugin_skeleton!|\bbad_args\(")
INCLUDE_STR = re.compile(r"\binclude_str!\(\s*\"([^\"]+)\"\s*\)")


def _texts_under(root, relative):
    """The text of every non-test source at `relative` (a file or a directory), with what its
    Rust embeds from inside it."""
    texts = []
    base = os.path.normpath(os.path.join(root, relative))
    if os.path.isfile(base):
        walked = [(os.path.dirname(base), [], [os.path.basename(base)])]
    else:
        walked = os.walk(base)
    for directory, subdirectories, names in walked:
        subdirectories[:] = sorted(d for d in subdirectories
                                   if d not in SKIPPED_DIRS and not d.startswith("."))
        for name in sorted(names):
            path = os.path.join(directory, name)
            slashed = os.path.relpath(path, root).replace(os.sep, "/")
            if not name.endswith(SOURCE_EXTENSIONS) or name.endswith(".d.ts") \
                    or name in NOT_SOURCES or TEST_FILE.search(slashed):
                continue
            text = _read(path)
            if IMPORTS_VITEST.search(text):
                continue
            texts.append(text)
            if name.endswith(".rs"):
                # A table built elsewhere and embedded (`runner/dist/rules.json`) is the plugin's.
                for embedded in INCLUDE_STR.findall(text):
                    target = os.path.normpath(os.path.join(directory, embedded))
                    if target.startswith(base + os.sep) and os.path.isfile(target):
                        texts.append(_read(target))
    return texts


def _read(path):
    with open(path, encoding="utf-8", errors="replace") as handle:
        return handle.read()


def _schema_paths(root, plugin_dir):
    """Every dotted property path of the plugin's settings schema."""
    path = os.path.join(root, "plugins", plugin_dir, "settings.schema.json")
    if not os.path.isfile(path):
        return set()
    try:
        with open(path, encoding="utf-8") as handle:
            schema = json.load(handle)
    except (OSError, ValueError):
        return set()  # check-settings.sh reports a schema that does not read

    def walk(node, base):
        found = set()
        if not isinstance(node, dict):
            return found
        properties = node.get("properties")
        if isinstance(properties, dict):
            for name, child in properties.items():
                found.add(base + name)
                found |= walk(child, f"{base}{name}.")
        for nested in ("items", "additionalProperties"):
            found |= walk(node.get(nested), base)
        return found

    return walk(schema, "")


def _relative(text, plugin_id):
    """`text` without a leading `plugin.<id>.` (or `plugin.<placeholder>.`), else None."""
    prefix = f"plugin.{plugin_id}."
    if text.startswith(prefix):
        return text[len(prefix):]
    match = re.match(r"plugin\.{}\.".format(PLACEHOLDER), text)
    if match:
        return text[match.end():]
    return None


def _scan(texts, plugin_id):
    """(literals, fills, narrow patterns, broad prefixes) of the strings of `texts`, relative to
    `plugin.<id>.`: a literal is a string without a placeholder, a pattern one with; the fills
    are the literals a placeholder may take."""
    literals, narrow, broad = set(), [], set()
    for text in texts:
        for string in STRING.findall(text):
            if not string:
                continue
            relative = _relative(string, plugin_id)
            forms = [string] if relative is None else [string, relative]
            for form in forms:
                pieces = SPLIT.split(form)
                if len(pieces) == 1:
                    literals.add(form)
                    if form.endswith((".", "_")) and "." in form:
                        pieces = [form, ""]  # `'panel.blend_' + mode`
                    else:
                        continue
                if not pieces[0] or pieces[0] == "plugin.":
                    continue  # `${id}.x`, `plugin.${id}`: no family of this plugin
                head = pieces[0]
                if len(pieces) == 2 and pieces[1] == "" and re.fullmatch(r"[\w-]+\.", head):
                    broad.add(head)
                    continue
                regex = "".join(re.escape(piece) if index % 2 == 0 else r"[\w.-]+"
                                for index, piece in enumerate(_interleave(pieces)))
                narrow.append(re.compile(regex + r"\Z"))
    # An id written with `-` becomes a key segment with `_` (`rule.replace('-', "_")`), a constant
    # in capitals one in lower case (`type.toLowerCase()`).
    fills = literals | {literal.replace("-", "_") for literal in literals} \
        | {literal.lower() for literal in literals}
    return literals, fills, narrow, broad


def _interleave(pieces):
    """[fixed, None, fixed, None, ...]: the fixed pieces with a placeholder between each two."""
    out = []
    for index, piece in enumerate(pieces):
        if index:
            out.append(None)
        out.append(piece)
    return out


def _host_built(rest, schema_paths, skeleton):
    if rest == "name" or (rest == "errors.bad_args" and skeleton):
        return True
    if rest.startswith("settings.option."):
        option = rest[len("settings.option."):]
        return any(option.startswith(path + ".") for path in schema_paths)
    if rest.startswith("settings."):
        path, _, what = rest[len("settings."):].rpartition(".")
        return path in schema_paths and what in SETTINGS_TEXTS
    return False


def _built(rest, strings):
    """Whether `strings` (of _scan) write or build `rest`: a literal, a narrow pattern, or a bare
    section whose remainder is a string or built in turn
    (`format!("plugin.seo.findings.{message}")` of `format!("meta.{kind}_long")`)."""
    literals, fills, narrow, broad = strings
    if rest in literals or any(regex.match(rest) for regex in narrow):
        return True
    return any(rest.startswith(head) and len(rest) > len(head)
               and (rest[len(head):] in fills or _built(rest[len(head):], strings))
               for head in broad)


def read_allow_list(root):
    """[(line, key prefix, path)] of `prefix  path  # reason` lines (the path a file or a
    directory), and the problems."""
    path = os.path.join(root, ALLOW_LIST)
    if not os.path.exists(path):
        return [], []
    entries, problems = [], []
    with open(path, encoding="utf-8") as handle:
        for number, line in enumerate(handle, 1):
            line = line.rstrip("\n")
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            body, _, reason = line.partition("#")
            parts = body.split()
            if len(parts) != 2 or not reason.strip():
                problems.append(f"{ALLOW_LIST}:{number}: not `plugin.<id>.<prefix>  <path that "
                                "builds the keys>  # <reason>`")
                continue
            if not re.fullmatch(r"plugin\.[a-z0-9_-]+\.[\w.-]*", parts[0]):
                problems.append(f"{ALLOW_LIST}:{number}: `{parts[0]}` is no key prefix "
                                "below plugin.<id>.")
                continue
            if not os.path.exists(os.path.join(root, parts[1])):
                problems.append(f"{ALLOW_LIST}:{number}: `{parts[1]}` does not exist")
                continue
            entries.append((number, parts[0], parts[1]))
    return entries, problems


def unused_keys(root):
    """{catalogue path: [(plugin id, key) no source of its plugin uses]} of every plugin
    catalogue."""
    found = {}
    plugins = os.path.join(root, "plugins")
    if not os.path.isdir(plugins):
        return found
    for plugin_dir in sorted(os.listdir(plugins)):
        catalogue = os.path.join("plugins", plugin_dir, "locales", "en.json")
        if not os.path.isfile(os.path.join(root, catalogue)):
            continue
        with open(os.path.join(root, catalogue), encoding="utf-8") as handle:
            flat, errors = flatten(handle.read(), catalogue)
        if errors:
            continue  # check_i18n.py reports a malformed catalogue
        texts = _texts_under(root, os.path.join("plugins", plugin_dir))
        skeleton = any(SKELETON.search(text) for text in texts)
        schema_paths = _schema_paths(root, plugin_dir)
        by_id = {}
        for key in flat:
            by_id.setdefault(key.split(".")[1] if key.count(".") >= 2 else "", []).append(key)
        for plugin_id, keys in sorted(by_id.items()):
            strings = _scan(texts, plugin_id)
            for key in sorted(keys):
                rest = key[len(f"plugin.{plugin_id}."):]
                if key in strings[0] or _host_built(rest, schema_paths, skeleton) \
                        or _built(rest, strings):
                    continue
                found.setdefault(catalogue, []).append((plugin_id, key))
    return found


def check(root, problems):
    """Adds a problem per plugin key used nowhere, neither in its plugin nor where an allow entry
    says it is built, and per allow entry that covers nothing."""
    entries, found = read_allow_list(root)
    problems += found
    covered, scanned = set(), {}
    for catalogue, keys in unused_keys(root).items():
        for plugin_id, key in keys:
            rest = key[len(f"plugin.{plugin_id}."):]
            hits = []
            for entry in entries:
                number, prefix, path = entry
                if not key.startswith(prefix):
                    continue
                if (path, plugin_id) not in scanned:
                    scanned[(path, plugin_id)] = _scan(_texts_under(root, path), plugin_id)
                strings = scanned[(path, plugin_id)]
                if key in strings[0] or _built(rest, strings) \
                        or _built(key[len(prefix):], strings):
                    hits.append(entry)
            if hits:
                covered.update(hits)
            else:
                problems.append(f"{catalogue}: `{key}` is used nowhere in its plugin")
    problems += [f"{ALLOW_LIST}:{number}: `{prefix}` covers no key otherwise unused - remove it"
                 for number, prefix, path in entries if (number, prefix, path) not in covered]
