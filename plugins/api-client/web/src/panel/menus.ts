// The context menus of the collections' tree (RB-096-11), as `UContextMenu` items: on a request
// open, duplicate, rename, move to a collection and delete; on a collection a new request, a new
// collection inside it, rename, duplicate, export and delete; on the top a new request and a new
// collection. Every item hands its action to the panel, which asks before a delete.
//
// The same actions are commands of the registry (`tree_*` in manifest.toml): the command posts
// `{tree: <TreeCommand>}`, the panel finds the action of the tree's current row with
// `commandAction` and hands it to the same place a menu item does.
import type { ContextMenuItem } from '@nuxt/ui';
import { folderOf } from './model';

export type RequestAction = 'open' | 'duplicate' | 'rename' | 'move' | 'delete';
export type FolderAction = 'newRequest' | 'newFolder' | 'renameFolder' | 'duplicateFolder' | 'exportFolder' | 'deleteFolder';
export type TreeAction = { kind: RequestAction; id: string } | { kind: FolderAction; folder: string };
/** A row of the tree: a request or a collection (`''` the top). */
export type TreeRow = { id: string } | { folder: string };

type T = (key: string) => string;
type Act = (action: TreeAction) => void;
type Entry<K> = { kind: K; label: string; icon: string; danger?: boolean };

const REQUEST_ENTRIES: Entry<RequestAction>[][] = [
  [
    { kind: 'open', label: 'open', icon: 'i-lucide-file-text' },
    { kind: 'duplicate', label: 'duplicate', icon: 'i-lucide-copy' },
    { kind: 'rename', label: 'rename', icon: 'i-lucide-pencil' },
    { kind: 'move', label: 'move', icon: 'i-lucide-folder-input' },
  ],
  [{ kind: 'delete', label: 'delete', icon: 'i-lucide-trash', danger: true }],
];

const MAKE_ENTRIES: Entry<FolderAction>[] = [
  { kind: 'newRequest', label: 'newRequest', icon: 'i-lucide-file-plus' },
  { kind: 'newFolder', label: 'newFolder', icon: 'i-lucide-folder-plus' },
];

const FOLDER_ENTRIES: Entry<FolderAction>[][] = [
  MAKE_ENTRIES,
  [
    { kind: 'renameFolder', label: 'rename', icon: 'i-lucide-pencil' },
    { kind: 'duplicateFolder', label: 'duplicate', icon: 'i-lucide-copy' },
    { kind: 'exportFolder', label: 'export', icon: 'i-lucide-download' },
  ],
  [{ kind: 'deleteFolder', label: 'delete', icon: 'i-lucide-trash', danger: true }],
];

function item<K>(t: T, entry: Entry<K>, onSelect: () => void): ContextMenuItem {
  return { label: t(`panel.menu.${entry.label}`), icon: entry.icon, onSelect, ...(entry.danger ? { color: 'error' as const } : {}) };
}

function folderEntries(folder: string): Entry<FolderAction>[][] {
  return folder === '' ? [MAKE_ENTRIES] : FOLDER_ENTRIES;
}

/** The menu of request `id`. */
export function requestMenu(id: string, t: T, act: Act): ContextMenuItem[][] {
  return REQUEST_ENTRIES.map((group) => group.map((entry) => item(t, entry, () => act({ kind: entry.kind, id }))));
}

/** The menu of collection `folder` (`''` the top). */
export function folderMenu(folder: string, t: T, act: Act): ContextMenuItem[][] {
  return folderEntries(folder).map((group) => group.map((entry) => item(t, entry, () => act({ kind: entry.kind, folder }))));
}

/** The tree's actions as commands, in the order of the manifest's `tree_*` commands. */
export const TREE_COMMANDS = ['open', 'duplicate', 'rename', 'move', 'delete', 'newRequest', 'newFolder', 'export'] as const;
export type TreeCommand = (typeof TREE_COMMANDS)[number];

/** The command each action of a menu is: a request's and a collection's rename are one command. */
const COMMAND_OF: Record<TreeAction['kind'], TreeCommand> = {
  open: 'open',
  duplicate: 'duplicate',
  rename: 'rename',
  move: 'move',
  delete: 'delete',
  newRequest: 'newRequest',
  newFolder: 'newFolder',
  renameFolder: 'rename',
  duplicateFolder: 'duplicate',
  exportFolder: 'export',
  deleteFolder: 'delete',
};

/** The plugin's command id of `command`: `tree_` and its name in snake case. */
export function commandId(command: TreeCommand): string {
  return `tree_${command.replace(/[A-Z]/g, (letter) => `_${letter.toLowerCase()}`)}`;
}

/** The tree command a posted message `{tree: <name>}` names, or null: it names no other. */
export function treeCommandOf(message: unknown): TreeCommand | null {
  const name = message && typeof message === 'object' ? (message as { tree?: unknown }).tree : undefined;
  return TREE_COMMANDS.find((command) => command === name) ?? null;
}

/** The actions the menu of `row` offers. */
function actionsOf(row: TreeRow): TreeAction[] {
  if ('id' in row) return REQUEST_ENTRIES.flat().map((entry) => ({ kind: entry.kind, id: row.id }));
  return folderEntries(row.folder)
    .flat()
    .map((entry) => ({ kind: entry.kind, folder: row.folder }));
}

/**
 * The action `command` runs on `row`: the one of the row's menu, for a request else the one of
 * its collection's menu (a new request next to it, its collection exported); null where neither
 * menu offers it (a collection opened or moved, the top renamed).
 */
export function commandAction(command: TreeCommand, row: TreeRow): TreeAction | null {
  const rows: TreeRow[] = 'id' in row ? [row, { folder: folderOf(row.id) }] : [row];
  for (const each of rows) {
    const found = actionsOf(each).find((action) => COMMAND_OF[action.kind] === command);
    if (found) return found;
  }
  return null;
}
