"""Every settings mention is a link (RB-094-21): a UI text that names a settings path
("Settings > Engines > Android", also with `›`, or without "Settings" in front, starting with a
category's title as the catalogue has it: "Engines › iOS › Run iOS views on", RB-100-67) is a
key of the table crates/rbrowser/data/settings-links.json -

* in `links`, mapped to the place it opens: a key, a category, a section or a key prefix, the
  core's resolution (settings_targets.resolve). The core links a notice of that text, or one
  whose arguments carry it, by the table (crates/rbrowser/src/status/settings_links.rs); a page
  or a panel shows the link beside the text (`<SettingLink setting-key="...">`,
  `panel.openSettings('...')`);
* or in `unlinked`, with why: a path in another program's settings (the phone's, Xcode's), a
  text shown where no settings window opens.

A text that only says "in the settings" names a setting without its path (RB-100-67): it needs
a row as well, and a row in `links` only once the text names the path. Another program's menu
("Xcode › Window") and a panel's place ("API client › Variables") start with no category's
title and are no mention.

A secret key is no setting of the window (RB-094-27): a row linked to one opens the panel that
edits it, so its text names that panel's place ("API client › Variables"), never a settings path,
and a link to a secret key without a panel opens nothing.

The texts are the core catalogue (locales/en.json with the wave parts) and every plugin's
plugins/<id>/locales/en.json. The settings window's own texts (`settings.*`,
`plugin.<id>.settings.*`) and the MCP tool descriptions (`plugin.<id>.tools.*`), read by a
model, need no entry. A row whose text names no settings path any more is a problem too. Used
by scripts/lib/settings_lint.py.
"""

import json
import re
from pathlib import Path

import settings_schema
import settings_targets

TABLE = Path("crates/rbrowser/data/settings-links.json")
ARROW = r" ?(?:>|›|&gt;)"
VAGUE = re.compile(r"\bin (?:the settings|Settings)\b")
CATEGORY_TITLE = "settings.category."
EXEMPT = (re.compile(r"^settings\."), re.compile(r"^plugin\.[^.]+\.(?:settings|tools)\."))


def texts(root: Path) -> dict:
    """Every text of the catalogues, the core's and the plugins', as key -> (file, text)."""
    found = {}
    catalogues = [("locales/en.json", settings_schema.catalogue(root))]
    for path in sorted((root / "plugins").glob("*/locales/en.json")):
        catalogues.append((settings_schema.relative(path, root),
                           settings_schema.flatten(settings_schema.load_json(path, root))))
    for where, catalogue in catalogues:
        for key, text in catalogue.items():
            if isinstance(text, str):
                found[key] = (where, text)
    return found


def path_pattern(every: dict) -> re.Pattern:
    """A settings path: "Settings" or a category's title (`settings.category.*` of `every`)
    followed by an arrow."""
    titles = {text.strip() for key, (_, text) in every.items()
              if key.startswith(CATEGORY_TITLE) and text.strip()}
    titles.add("Settings")
    names = "|".join(re.escape(title) for title in sorted(titles, key=len, reverse=True))
    return re.compile(r"(?<!\w)(?:" + names + ")" + ARROW)


def _exempt(key: str) -> bool:
    return any(p.match(key) for p in EXEMPT)


def mentions(every: dict) -> dict:
    """Every text key of `every` that names a settings path, or only "the settings", with the
    file it is in."""
    path = path_pattern(every)
    return {
        key: where for key, (where, text) in every.items()
        if (path.search(text) or VAGUE.search(text)) and not _exempt(key)
    }


def pathless(every: dict, found: dict) -> set:
    """The keys of `found` whose text says "in the settings" but names no settings path."""
    path = path_pattern(every)
    return {key for key in found if not path.search(every[key][1])}


def table(root: Path) -> tuple[dict, dict]:
    """The table's `links` and `unlinked`; both empty without the file."""
    path = root / TABLE
    if not path.is_file():
        return {}, {}
    data = settings_schema.load_json(path, root)
    links = data.get("links", {}) if isinstance(data, dict) else {}
    unlinked = data.get("unlinked", {}) if isinstance(data, dict) else {}
    if not isinstance(links, dict) or not isinstance(unlinked, dict):
        raise settings_schema.DataError(f"{TABLE}: `links` and `unlinked` are objects")
    return links, unlinked


def problems(root: Path, settings: list, cats: list) -> tuple[list[str], int]:
    """The problems, one line each, and the number of settings mentions."""
    try:
        links, unlinked = table(root)
        every = texts(root)
        found = mentions(every)
    except settings_schema.DataError as error:
        return [str(error)], 0
    vague = pathless(every, found)
    out = []
    for key, where in sorted(found.items()):
        if key in links or key in unlinked:
            continue
        if key in vague:
            out.append(f"{where}: `{key}` says \"in the settings\" but names no path: name it "
                       f"(Settings › ...) and map it to its setting in {TABLE} (`links`), or say "
                       "in `unlinked` why it cannot link")
        else:
            out.append(f"{where}: `{key}` names a settings path but links nowhere: map it to its "
                       f"setting in {TABLE} (`links`), or say in `unlinked` why it cannot link")
    name = TABLE.name
    for key, target in sorted(links.items()):
        place = settings_targets.resolve(target, settings, cats) if isinstance(target, str) else None
        if place is not None and place.startswith("panel "):
            # A secret key's panel (RB-094-27): the text names the panel, no settings path.
            if key not in every:
                out.append(f"{name}: `{key}` is no text of the catalogues")
            elif key in found:
                out.append(f"{name}: `{key}` opens the {place} but its text names a settings path")
        elif isinstance(target, str) and settings_targets.why_not(target, settings) == settings_targets.SECRET:
            out.append(f"{name}: `{key}` links to `{target}`, {settings_targets.SECRET}")
        elif key not in found:
            out.append(f"{name}: `{key}` is no text that names a settings path")
        elif key in vague:
            out.append(f"{name}: `{key}` links to `{target}` but its text names no settings path: "
                       "name it (Settings › ...)")
        elif place is None:
            out.append(f"{name}: `{key}` links to `{target}`, which is no key, category, section "
                       "or key prefix")
    for key, why in sorted(unlinked.items()):
        if key not in found:
            out.append(f"{name}: `{key}` is no text that names a settings path")
        elif not isinstance(why, str) or not why.strip():
            out.append(f"{name}: unlinked `{key}` says not why")
    return out, len(found)
