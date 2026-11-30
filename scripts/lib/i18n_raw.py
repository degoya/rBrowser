"""Visible text written raw outside ui/src's templates (RB-110-19), for check_i18n.py:

* the `.vue` templates of the plugins' panels (`plugins/*/web/src`, `plugins/web-common`), held to
  the same rule as ui/src's (`i18n_sources.raw_texts`);
* TypeScript strings a person reads: a string literal given to a property that names a visible
  text (`label: 'Save'`, `title: "Open the file"`, `description: ...`) in a `.ts` file or a
  `.vue` file of ui/src and of the plugins. A string of Tailwind classes (`title: 'text-sm
  font-normal'` in `:ui`) and a lone lower-case or upper-case word (`'primary'`, `'GET'`) are
  no text.

Tests and the files they import as their fixtures show nothing: a test file, and a file that
imports vitest. What is written raw on purpose - a sample of code, a unit after a number, a mock
the dev server shows - is in the allow list `scripts/lib/i18n-raw-allow.txt`, by file and text
(`*` for a whole file of fixtures), never by line; an entry that no longer matches fails, so the
list only shrinks.
"""

import os
import re

from i18n_sources import code_only, raw_texts

ALLOW_LIST = os.path.join("scripts", "lib", "i18n-raw-allow.txt")
SKIPPED_DIRS = {"node_modules", "target", "dist"}
TEST_FILE = re.compile(r"(^|/)[^/]*\.(test|spec)\.ts$|(^|/)tests?/|(^|/)test-setup\.ts$")
IMPORTS_VITEST = re.compile(r"""^\s*import\b[^;]*?\bfrom\s+['"]vitest['"]""", re.M)

# Properties whose string value a person reads.
VISIBLE_PROPERTIES = ("label", "title", "description", "placeholder", "tooltip", "ariaLabel",
                      "aria-label", "message", "header", "text", "hint", "summary", "detail")
PROPERTY = re.compile(
    r"(?<![\w$.-])(['\"]?)({})\1\s*:\s*(['\"])((?:(?!\3)[^\\\n])*)\3".format(
        "|".join(re.escape(p) for p in VISIBLE_PROPERTIES)))
CLASS_TOKEN = re.compile(r"^[!a-z0-9:\[\]()/.%_#-]+$")
WORDS = re.compile(r"[A-Za-z]{2,}\s+[A-Za-z]{2,}")
CAPITALISED = re.compile(r"^[A-Z][a-z]")


def is_visible(value):
    """Whether a property's string reads as text: words, or a capitalised word; no class list."""
    tokens = value.split()
    if tokens and all(CLASS_TOKEN.match(t) for t in tokens) and any(
            "-" in t or ":" in t for t in tokens):
        return False
    return bool(WORDS.search(value) or CAPITALISED.search(value))


def ts_raw_strings(text):
    """(line, `name: 'value'`) of every visible string given to a visible property in `text`."""
    code = code_only(text)
    return [(code.count("\n", 0, m.start()) + 1, f"{m.group(2)}: '{m.group(4)}'")
            for m in PROPERTY.finditer(code) if is_visible(m.group(4))]


def roots(root):
    """ui/src, each plugin's web/src and web-common, as paths relative to `root`."""
    found = [os.path.join("ui", "src")]
    plugins = os.path.join(root, "plugins")
    if os.path.isdir(plugins):
        for name in sorted(os.listdir(plugins)):
            web = os.path.join("plugins", name, "web", "src")
            if os.path.isdir(os.path.join(root, web)):
                found.append(web)
        if os.path.isdir(os.path.join(plugins, "web-common")):
            found.append(os.path.join("plugins", "web-common"))
    return found


def files_under(root, relative):
    out = []
    for directory, subdirectories, names in os.walk(os.path.join(root, relative)):
        subdirectories[:] = sorted(d for d in subdirectories
                                   if d not in SKIPPED_DIRS and not d.startswith("."))
        out += [os.path.relpath(os.path.join(directory, n), root) for n in names
                if n.endswith((".ts", ".vue")) and not n.endswith(".d.ts")]
    return sorted(out)


def read_allow_list(root):
    """{(path, text)}: `path<two or more spaces or a tab>text` per line (`*`: the whole file),
    `#` comments."""
    path = os.path.join(root, ALLOW_LIST)
    if not os.path.exists(path):
        return set(), []
    entries, problems = set(), []
    with open(path, encoding="utf-8") as handle:
        for number, line in enumerate(handle, 1):
            line = line.rstrip("\n")
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            parts = re.split(r"\t+| {2,}", line.strip(), maxsplit=1)
            if len(parts) != 2:
                problems.append(f"{ALLOW_LIST}:{number}: not `path  text`")
                continue
            entries.add((parts[0], parts[1]))
    return entries, problems


def check(root, problems):
    """Adds a problem per raw text found and not allowed, and per allow entry found nowhere."""
    allowed, found = read_allow_list(root)
    problems += found
    used = set()
    for base in roots(root):
        in_ui = base == os.path.join("ui", "src")
        for path in files_under(root, base):
            slashed = path.replace(os.sep, "/")
            if TEST_FILE.search(slashed):
                continue
            with open(os.path.join(root, path), encoding="utf-8") as handle:
                text = handle.read()
            if IMPORTS_VITEST.search(text):
                continue
            hits = ts_raw_strings(text)
            # ui/src's templates are checked by check_i18n.py itself.
            if path.endswith(".vue") and not in_ui:
                hits += raw_texts(text)
            for line, raw in hits:
                if (slashed, "*") in allowed:
                    used.add((slashed, "*"))
                elif (slashed, raw) in allowed:
                    used.add((slashed, raw))
                else:
                    problems.append(f"{path}:{line}: raw text `{raw}` - use a key")
    problems += [f"{ALLOW_LIST}: `{path}  {raw}` is found nowhere - remove it"
                 for path, raw in sorted(allowed - used)]
