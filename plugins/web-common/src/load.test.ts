import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';

import { bodyOf, loadPage, pluginFiles, type PluginFiles } from './load';

// A plugin folder of its own, named to the loader by its path: the loader never reads the cwd, so
// the tests run alike from the package and from the plugins' one Vitest run (RB-100-60).
let plugin: string;
let files: PluginFiles;

beforeAll(() => {
  plugin = mkdtempSync(join(tmpdir(), 'rb-web-common-'));
  mkdirSync(join(plugin, 'panel'));
  writeFileSync(join(plugin, 'panel', 'index.html'), '<!doctype html><title>x</title><style>b{color:red}</style><body><b id="t">T</b><script>bad()</script></body>');
  writeFileSync(join(plugin, 'model.js'), 'var TestModel = { answer: 42 };');
  writeFileSync(join(plugin, 'collect.js'), '(function (options) { return { got: options.x * 2 }; })');
  files = pluginFiles(plugin);
});

afterAll(() => {
  rmSync(plugin, { recursive: true, force: true });
});

describe('the loader', () => {
  it('reads files of the plugin it was given and writes them back', () => {
    expect(files.pluginFile('model.js')).toContain('TestModel');
    files.writePluginFile('written.txt', 'hi');
    expect(files.pluginFile('written.txt')).toBe('hi');
  });

  it('resolves the folder against the caller file, not the cwd', () => {
    // This file is plugins/web-common/src/load.test.ts: `..` is web-common, whatever the cwd.
    const own = pluginFiles(`${import.meta.dirname}/..`);
    expect(JSON.parse(own.pluginFile('package.json'))).toMatchObject({ name: 'rbrowser-plugin-web-common' });
  });

  it('takes a body without its scripts and puts a page into the document', () => {
    const html = files.panelFile('index.html');
    expect(bodyOf(html)).toBe('<b id="t">T</b>');
    loadPage(html);
    expect(document.head.innerHTML).toContain('b{color:red}');
    expect(document.getElementById('t')?.textContent).toBe('T');
  });

  it('runs a classic script in the global scope and answers its model', () => {
    files.runScript('model.js');
    expect((globalThis as Record<string, unknown>).TestModel).toEqual({ answer: 42 });
    const model = files.loadModel(() => (globalThis as unknown as { TestModel: { answer: number } }).TestModel, 'model.js');
    expect(model.answer).toBe(42);
  });

  it('runs a one-function script with its options and loads a panel with its scripts', () => {
    // Taken apart, as a plugin's support file re-exports them.
    const { collect, loadPanel } = files;
    expect(collect('collect.js', { x: 21 })).toEqual({ got: 42 });
    loadPanel(['model.js']);
    expect(document.body.innerHTML).toBe('<b id="t">T</b>');
  });

  it('names the panel folder and the fixture site', () => {
    expect(() => files.panelFile('missing.js')).toThrow(/panel/);
    expect(() => files.fixturePage('missing/index.html')).toThrow(/fixtures/);
  });
});
