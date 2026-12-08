// The tree's actions as commands (RB-096-11) in the panel's frame (`harness.ts`): a `tree_*`
// command posts `{tree: <name>}`, and the panel runs the action of the tree's current row - the
// row last focused or right-clicked, else the request open in the editor, else the top - by the
// same way its context menu does. The manifest declares every one of them.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { $, calls, fromHost, posted, reply, SAVED, settle, start, stop } from './harness';
import { TREE_COMMANDS, commandId } from './menus';

const STRINGS = {
  'plugin.api-client.panels.api-client': 'API client',
  'plugin.api-client.panel.dialog.deleteFolder': 'Delete the collection {folder} with {count, plural, one {# request} other {# requests}} in it?',
  'plugin.api-client.panel.menu.open': 'Open',
  'plugin.api-client.panel.menu.move': 'Move to a collection',
  'plugin.api-client.panel.menu.noTarget': '"{action}" does not apply to the row chosen in the collections.',
  'plugin.api-client.panel.side.export': 'Export',
};

const plugin = join(dirname(fileURLToPath(import.meta.url)), '..', '..', '..');
const command = (tree: string): Promise<void> => fromHost({ type: 'event', message: { tree } });

beforeEach(async () => {
  await start(STRINGS);
});
afterEach(stop);

describe('the tree commands', () => {
  it("duplicate the focused request row as the menu's Duplicate does", async () => {
    $('[data-id="users/me.http"]')?.focus();
    await command('duplicate');
    expect(calls('duplicate')[0]?.args?.op).toMatchObject({ op: 'duplicate', id: 'users/me.http' });
  });

  it('ask before deleting the focused collection, with its count', async () => {
    $('[data-folder-row="users"]')?.focus();
    await command('delete');
    expect($('#tree-dialog')?.textContent).toContain('Delete the collection users with 1 request in it?');
    expect(calls('deleteFolder')).toHaveLength(0);
  });

  it('take the row a context menu was asked on', async () => {
    $('[data-folder-row="users"]')?.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
    await settle();
    document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
    await settle();
    await command('duplicate');
    expect(calls('duplicateFolder')[0]?.args?.op).toEqual({ op: 'duplicateFolder', folder: 'users' });
  });

  it('run on the request open in the editor when no row was chosen', async () => {
    $('[data-id="users/me.http"]')?.click();
    await reply('load', { id: 'users/me.http', request: SAVED('Me', '{{baseUrl}}/me') });
    ($(':focus') as HTMLElement | null)?.blur();
    await command('export');
    expect(document.querySelector('#side-tabs [role="tab"][aria-selected="true"]')?.textContent).toContain('Export');
  });

  it('say so where the action does not apply and run nothing', async () => {
    $('[data-folder-row="users"]')?.focus();
    await command('move');
    expect(document.body.textContent).toContain('"Move to a collection" does not apply to the row chosen in the collections.');
    expect($('#tree-dialog')).toBeNull();
  });

  it('ignore a name that is no tree command', async () => {
    const before = posted.length;
    await command('format');
    expect(posted.slice(before).filter((message) => message.type === 'call')).toEqual([]);
  });
});

describe('the manifest', () => {
  const manifest = readFileSync(join(plugin, 'manifest.toml'), 'utf8');
  const locale = JSON.parse(readFileSync(join(plugin, 'locales', 'en.json'), 'utf8')) as {
    plugin: { 'api-client': { commands: Record<string, string> } };
  };

  it('declares every tree command with a title, a shortcut and its MCP omission', () => {
    const blocks = manifest.split('[[commands]]').slice(1);
    for (const name of TREE_COMMANDS) {
      const id = commandId(name);
      const block = blocks.find((each) => each.includes(`id = "${id}"`));
      expect(block, id).toBeDefined();
      expect(block).toContain(`title = "plugin.api-client.commands.${id}"`);
      expect(block).toMatch(/shortcut = "Ctrl\+Shift\+Space X [^"]+"/);
      expect(block).toMatch(/mcp_omitted = "ui-only: [^"]+"/);
      expect(locale.plugin['api-client'].commands[id], id).toBeTruthy();
    }
  });
});
