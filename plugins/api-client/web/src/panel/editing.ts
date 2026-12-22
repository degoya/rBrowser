// The request in the API client's editor (RB-100-73): what is open, whether it holds unsaved
// edits, and everything that puts another request in its place - opening one, a new one, one of
// the network panel (RB-096-08), a line of the recent sends. Over unsaved edits each of them waits
// for the person's word (`question`). An answer that comes late changes nothing the person chose
// or typed meanwhile: a `load` overtaken by a later choice is dropped, one overtaken by typing
// asks, and a `save` settles only what it sent, in the editor it was sent from.
import { computed, ref } from 'vue';
import { type CapturedDraft, editedSince, snapshotOf } from './captured';
import { type ApiRequest, type HistoryEntry, emptyRequest, folderOf } from './model';

/** What waits over unsaved edits: a request of the network panel, another request, a new one. */
type Kind = 'capture' | 'open' | 'new';

export interface EditingDeps {
  op: <T>(body: Record<string, unknown>) => Promise<T>;
  t: (key: string, params?: Record<string, unknown>) => string;
  fail: (error: unknown) => void;
  /** The title of the saved request `id`, as the tree shows it. */
  nameOf: (id: string) => string;
  /** Another saved request is in the editor. */
  opened: () => void;
  /** The editor was emptied: an answer shown belongs to nothing any more. */
  emptied: () => void;
  /** A request of the network panel is in the editor. */
  taken: (draft: CapturedDraft) => void;
  /** A request was saved as `id`. */
  saved: (id: string) => Promise<void>;
}

const nameOf = (request: Pick<ApiRequest, 'method' | 'url'> & { name?: string }): string => request.name || `${request.method} ${request.url}`;

export function createEditing(deps: EditingDeps) {
  const request = ref<ApiRequest>(emptyRequest());
  const id = ref<string | null>(null);
  const folder = ref('');
  /** The editor content as last loaded, saved or emptied: what unsaved edits are measured against. */
  const baseline = ref(snapshotOf(request.value));
  /** The editor holds a request of the network panel that was not saved yet. */
  const captured = ref(false);
  const waiting = ref<{ kind: Kind; name: string; go: () => void } | null>(null);
  /** Counts the person's choices of what to edit: a `load` answers only the latest. */
  let choice = 0;
  /** Counts the requests put into the editor: a `save` settles only the one it was sent from. */
  let held = 0;

  const edited = computed(() => editedSince(request.value, baseline.value));
  /** Work a closed frame would lose: edits, or a captured request nobody saved. */
  const dirty = computed(() => edited.value || captured.value);

  const question = computed(() => {
    const asked = waiting.value;
    if (!asked) return null;
    const { t } = deps;
    const { kind, name } = asked;
    if (kind === 'capture') return { kind, title: t('panel.capture.replace.title', { name }), description: t('panel.capture.replace.description') };
    const title = kind === 'open' ? t('panel.replace.open', { name }) : t('panel.replace.new');
    return { kind, title, description: t('panel.replace.description') };
  });

  function put(next: ApiRequest, nextId: string | null, inFolder: string): void {
    choice += 1;
    held += 1;
    waiting.value = null;
    captured.value = false;
    request.value = next;
    baseline.value = snapshotOf(next);
    id.value = nextId;
    folder.value = inFolder;
  }

  function ask(kind: Kind, name: string, go: () => void): void {
    choice += 1;
    waiting.value = { kind, name, go };
  }

  /** Runs `go` at once, or over unsaved edits once the person said so. */
  function replace(kind: Kind, name: string, go: () => void): void {
    if (edited.value) ask(kind, name, go);
    else go();
  }

  /** The person's answer to the question. */
  function answer(yes: boolean): void {
    const asked = waiting.value;
    waiting.value = null;
    if (yes) asked?.go();
  }

  async function load(which: string): Promise<void> {
    const mine = ++choice;
    const before = snapshotOf(request.value);
    waiting.value = null;
    try {
      const loaded = await deps.op<{ id: string; request: ApiRequest }>({ op: 'load', id: which });
      if (mine !== choice) return;
      const show = (): void => {
        put(loaded.request, loaded.id, folderOf(loaded.id));
        deps.opened();
      };
      // Typed on while it loaded: those edits were not part of the person's word.
      if (editedSince(request.value, before)) replace('open', deps.nameOf(which), show);
      else show();
    } catch (error) {
      if (mine === choice) deps.fail(error);
    }
  }

  function open(which: string): void {
    replace('open', deps.nameOf(which), () => void load(which));
  }

  function empty(inFolder = ''): void {
    put(emptyRequest(), null, inFolder);
    deps.emptied();
  }

  function fresh(inFolder = ''): void {
    replace('new', '', () => empty(inFolder));
  }

  function fromHistory(entry: HistoryEntry): void {
    if (entry.id) {
      open(entry.id);
      return;
    }
    replace('open', nameOf(entry), () => {
      put({ ...emptyRequest(), method: entry.method, url: entry.url }, null, '');
      deps.emptied();
    });
  }

  /** A request from the network panel: in the editor, not saved, in its host's folder. */
  function offerDraft(draft: CapturedDraft): void {
    replace('capture', nameOf(draft.request), () => {
      put(draft.request, null, draft.folder);
      captured.value = true;
      deps.emptied();
      deps.taken(draft);
    });
  }

  async function save(asNew: boolean): Promise<void> {
    const from = held;
    const sent = snapshotOf(request.value);
    try {
      const saved = await deps.op<{ id: string }>({
        op: 'save',
        id: asNew ? null : id.value,
        folder: asNew && id.value ? folderOf(id.value) || null : folder.value.trim() || null,
        request: request.value,
      });
      if (from === held) {
        id.value = saved.id;
        baseline.value = sent;
        captured.value = false;
      }
      await deps.saved(saved.id);
    } catch (error) {
      deps.fail(error);
    }
  }

  /** The saved request `from` has the new id `to`, or is gone (`null`): the editor follows if it
   * still holds it. */
  function moved(from: string, to: string | null): void {
    if (id.value !== from) return;
    if (to === null) empty();
    else {
      id.value = to;
      folder.value = folderOf(to);
    }
  }

  /** The saved request `which` got the title `name`; other unsaved edits of it stay. */
  function titled(which: string, name: string): void {
    if (id.value !== which) return;
    request.value = { ...request.value, name };
    baseline.value = snapshotOf({ ...(JSON.parse(baseline.value) as ApiRequest), name });
  }

  return { request, id, folder, dirty, question, answer, open, fresh, fromHistory, offerDraft, save, moved, titled };
}
