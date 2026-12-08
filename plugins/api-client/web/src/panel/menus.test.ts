import { describe, expect, it } from 'vitest';
import { TREE_COMMANDS, type TreeAction, commandAction, commandId, folderMenu, requestMenu } from './menus';

const t = (key: string): string => key;

function labels(groups: { label?: string }[][]): (string | undefined)[][] {
  return groups.map((group) => group.map((item) => item.label));
}

describe("the collections' context menus (RB-096-11)", () => {
  it('offers a request open, duplicate, rename, move and delete', () => {
    const done: TreeAction[] = [];
    const menu = requestMenu('users/me.http', t, (action) => done.push(action));
    expect(labels(menu)).toEqual([
      ['panel.menu.open', 'panel.menu.duplicate', 'panel.menu.rename', 'panel.menu.move'],
      ['panel.menu.delete'],
    ]);
    for (const item of menu.flat()) item.onSelect?.(new Event('select'));
    expect(done.map((action) => action.kind)).toEqual(['open', 'duplicate', 'rename', 'move', 'delete']);
    expect(done[0]).toEqual({ kind: 'open', id: 'users/me.http' });
    expect(menu[1]?.[0]?.color).toBe('error');
  });

  it('offers a collection a new request, a collection inside, rename, duplicate, export and delete', () => {
    const done: TreeAction[] = [];
    const menu = folderMenu('users', t, (action) => done.push(action));
    expect(labels(menu)).toEqual([
      ['panel.menu.newRequest', 'panel.menu.newFolder'],
      ['panel.menu.rename', 'panel.menu.duplicate', 'panel.menu.export'],
      ['panel.menu.delete'],
    ]);
    for (const item of menu.flat()) item.onSelect?.(new Event('select'));
    expect(done).toEqual([
      { kind: 'newRequest', folder: 'users' },
      { kind: 'newFolder', folder: 'users' },
      { kind: 'renameFolder', folder: 'users' },
      { kind: 'duplicateFolder', folder: 'users' },
      { kind: 'exportFolder', folder: 'users' },
      { kind: 'deleteFolder', folder: 'users' },
    ]);
  });

  it('offers the top a new request and a new collection only', () => {
    expect(labels(folderMenu('', t, () => undefined))).toEqual([['panel.menu.newRequest', 'panel.menu.newFolder']]);
  });
});

describe("the tree's actions as commands (RB-096-11)", () => {
  const request = { id: 'users/me.http' };
  const collection = { folder: 'users' };
  const top = { folder: '' };

  it('names one command per kind of action, each a command id of the plugin', () => {
    expect(TREE_COMMANDS).toEqual(['open', 'duplicate', 'rename', 'move', 'delete', 'newRequest', 'newFolder', 'export']);
    expect(TREE_COMMANDS.map(commandId)).toEqual([
      'tree_open',
      'tree_duplicate',
      'tree_rename',
      'tree_move',
      'tree_delete',
      'tree_new_request',
      'tree_new_folder',
      'tree_export',
    ]);
  });

  it("runs on a request the action its menu offers", () => {
    expect(commandAction('open', request)).toEqual({ kind: 'open', id: 'users/me.http' });
    expect(commandAction('duplicate', request)).toEqual({ kind: 'duplicate', id: 'users/me.http' });
    expect(commandAction('rename', request)).toEqual({ kind: 'rename', id: 'users/me.http' });
    expect(commandAction('move', request)).toEqual({ kind: 'move', id: 'users/me.http' });
    expect(commandAction('delete', request)).toEqual({ kind: 'delete', id: 'users/me.http' });
  });

  it("runs on a request what only a collection offers in the request's collection", () => {
    expect(commandAction('newRequest', request)).toEqual({ kind: 'newRequest', folder: 'users' });
    expect(commandAction('newFolder', request)).toEqual({ kind: 'newFolder', folder: 'users' });
    expect(commandAction('export', request)).toEqual({ kind: 'exportFolder', folder: 'users' });
    expect(commandAction('newRequest', { id: 'top.http' })).toEqual({ kind: 'newRequest', folder: '' });
    expect(commandAction('export', { id: 'top.http' })).toBeNull();
  });

  it("runs on a collection its own actions, nothing a request alone has", () => {
    expect(commandAction('duplicate', collection)).toEqual({ kind: 'duplicateFolder', folder: 'users' });
    expect(commandAction('rename', collection)).toEqual({ kind: 'renameFolder', folder: 'users' });
    expect(commandAction('delete', collection)).toEqual({ kind: 'deleteFolder', folder: 'users' });
    expect(commandAction('export', collection)).toEqual({ kind: 'exportFolder', folder: 'users' });
    expect(commandAction('newRequest', collection)).toEqual({ kind: 'newRequest', folder: 'users' });
    expect(commandAction('newFolder', collection)).toEqual({ kind: 'newFolder', folder: 'users' });
    expect(commandAction('open', collection)).toBeNull();
    expect(commandAction('move', collection)).toBeNull();
  });

  it('runs on the top a new request and a new collection only', () => {
    expect(commandAction('newRequest', top)).toEqual({ kind: 'newRequest', folder: '' });
    expect(commandAction('newFolder', top)).toEqual({ kind: 'newFolder', folder: '' });
    for (const command of ['open', 'duplicate', 'rename', 'move', 'delete', 'export'] as const) expect(commandAction(command, top), command).toBeNull();
  });

  it('offers in every menu only actions a command runs', () => {
    for (const row of [request, collection, top]) {
      const done: TreeAction[] = [];
      const menu = 'id' in row ? requestMenu(row.id, t, (action) => done.push(action)) : folderMenu(row.folder, t, (action) => done.push(action));
      for (const item of menu.flat()) item.onSelect?.(new Event('select'));
      for (const action of done) expect(TREE_COMMANDS.some((command) => JSON.stringify(commandAction(command, row)) === JSON.stringify(action)), action.kind).toBe(true);
    }
  });
});
