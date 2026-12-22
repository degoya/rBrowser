// What the tree's actions do (RB-096-11): each asks its question first where it needs one
// (`TreeDialog.vue`), then runs the core's op - `createFolder`, `renameFolder`,
// `duplicateFolder`, `deleteFolder`, `duplicate`, `move`, a title saved with `load` and `save` -,
// reads the collections again and says what happened. The editor follows: a request deleted or
// moved while open is closed or keeps its new id. A `tree_*` command (`command`) runs the action
// of the tree's current row the same way: the row last focused or right-clicked (`aim`) while it
// is still listed, else the request open in the editor, else the top.
import { ref } from 'vue';
import type { Tone } from '../../../../web-common/panel-ui/src/status';
import { type Dialog, countIn, foldersWith, moveTargets } from './collections';
import { type TreeAction, type TreeCommand, type TreeRow, commandAction } from './menus';
import type { ApiRequest, State } from './model';

export interface CollectionDeps {
  op: <T>(body: Record<string, unknown>) => Promise<T>;
  t: (key: string, params?: Record<string, unknown>) => string;
  state: () => State | null;
  refresh: () => Promise<void>;
  say: (tone: Tone, text: string) => void;
  fail: (error: unknown) => void;
  /** The id in the editor, or null. */
  opened: () => string | null;
  open: (id: string) => void;
  /** A new request in the editor, to be saved in `folder`. */
  freshIn: (folder: string) => void;
  /** The export tab, set to `folder`. */
  exportFolder: (folder: string) => void;
  /** The saved request `from` is gone (`null`) or has a new id: the editor follows if it holds it. */
  moved: (from: string, to: string | null) => void;
  /** The saved request `id` has a new title. */
  titled: (id: string, name: string) => void;
}

export function createCollections(deps: CollectionDeps) {
  const dialog = ref<Dialog | null>(null);
  let aimed: TreeRow | null = null;

  function folders(): string[] {
    return deps.state()?.folders ?? [];
  }

  async function run(work: () => Promise<string>): Promise<void> {
    try {
      const said = await work();
      await deps.refresh();
      deps.say('ok', said);
    } catch (error) {
      deps.fail(error);
    }
  }

  function act(action: TreeAction): void {
    const requests = deps.state()?.requests ?? [];
    switch (action.kind) {
      case 'open':
        deps.open(action.id);
        return;
      case 'duplicate':
        void run(async () => {
          const name = requests.find((request) => request.id === action.id)?.name ?? '';
          const copy = await deps.op<{ id: string }>({ op: 'duplicate', id: action.id, name: name ? deps.t('panel.copyName', { name }) : null });
          return deps.t('panel.duplicated', { id: copy.id });
        });
        return;
      case 'rename':
        dialog.value = { kind: 'rename', id: action.id, name: requests.find((request) => request.id === action.id)?.name ?? '' };
        return;
      case 'move':
        dialog.value = { kind: 'move', id: action.id, targets: moveTargets(folders(), action.id) };
        return;
      case 'delete':
        dialog.value = { kind: 'delete', id: action.id };
        return;
      case 'newRequest':
        deps.freshIn(action.folder);
        return;
      case 'newFolder':
        dialog.value = { kind: 'newFolder', parent: action.folder };
        return;
      case 'renameFolder':
        dialog.value = { kind: 'renameFolder', folder: action.folder };
        return;
      case 'duplicateFolder':
        void run(async () => {
          const copy = await deps.op<{ folder: string; count: number }>({ op: 'duplicateFolder', folder: action.folder });
          return deps.t('panel.folderDuplicated', { folder: copy.folder, count: copy.count });
        });
        return;
      case 'exportFolder':
        deps.exportFolder(action.folder);
        return;
      case 'deleteFolder':
        dialog.value = { kind: 'deleteFolder', folder: action.folder, count: countIn(requests, action.folder) };
        return;
    }
  }

  /** The person's answer to the open question. */
  function answer(value: string): void {
    const asked = dialog.value;
    dialog.value = null;
    if (!asked) return;
    const opened = deps.opened();
    switch (asked.kind) {
      case 'newFolder':
        void run(async () => {
          const made = await deps.op<{ folder: string }>({ op: 'createFolder', folder: value });
          return deps.t('panel.folderMade', { folder: made.folder });
        });
        return;
      case 'renameFolder':
        void run(async () => {
          const made = await deps.op<{ folder: string }>({ op: 'renameFolder', folder: asked.folder, to: value });
          if (opened?.startsWith(`${asked.folder}/`)) deps.moved(opened, made.folder + opened.slice(asked.folder.length));
          return deps.t('panel.folderRenamed', { folder: made.folder });
        });
        return;
      case 'rename':
        void run(async () => {
          const loaded = await deps.op<{ request: ApiRequest }>({ op: 'load', id: asked.id });
          await deps.op({ op: 'save', id: asked.id, request: { ...loaded.request, name: value } });
          deps.titled(asked.id, value);
          return deps.t('panel.saved', { id: asked.id });
        });
        return;
      case 'move':
        void run(async () => {
          const moved = await deps.op<{ id: string }>({ op: 'move', id: asked.id, folder: value });
          deps.moved(asked.id, moved.id);
          return deps.t('panel.moved', { id: moved.id });
        });
        return;
      case 'delete':
        void run(async () => {
          await deps.op({ op: 'delete', id: asked.id });
          deps.moved(asked.id, null);
          return deps.t('panel.deleted', { id: asked.id });
        });
        return;
      case 'deleteFolder':
        void run(async () => {
          const gone = await deps.op<{ count: number }>({ op: 'deleteFolder', folder: asked.folder });
          if (opened?.startsWith(`${asked.folder}/`)) deps.moved(opened, null);
          return deps.t('panel.folderDeleted', { folder: asked.folder, count: gone.count });
        });
        return;
    }
  }

  /** The row a command runs on. */
  function current(): TreeRow {
    const requests = deps.state()?.requests ?? [];
    const row = aimed;
    if (row && 'id' in row && requests.some((request) => request.id === row.id)) return row;
    if (row && 'folder' in row && (row.folder === '' || foldersWith(requests, folders()).includes(row.folder))) return row;
    const opened = deps.opened();
    return opened ? { id: opened } : { folder: '' };
  }

  /** A `tree_*` command: the action of the current row, or a word why there is none. */
  function command(name: TreeCommand): void {
    const action = commandAction(name, current());
    if (action) act(action);
    else deps.say('warn', deps.t('panel.menu.noTarget', { action: deps.t(`panel.menu.${name}`) }));
  }

  return { dialog, act, answer, cancel: () => (dialog.value = null), aim: (row: TreeRow) => (aimed = row), command };
}
