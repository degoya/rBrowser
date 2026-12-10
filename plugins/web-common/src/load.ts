// Loads a plugin's classic scripts and pages into the test's window, as the panel frame, a
// view's isolated world and `evaluate` would. The plugin's folder is named by the caller's own
// folder (`pluginFiles(`${import.meta.dirname}/../..`)` from `plugins/<id>/web/src/`), never by
// the cwd: the plugins' tests run from their package and from the one Vitest run over the
// workspace alike (RB-100-60). A path, not a URL: under happy-dom and jsdom the global `URL` is the
// page's, which resolves a `file:` base to `http://localhost:3000/@fs/...`.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

/** The files of one plugin, read and run relative to its folder. */
export interface PluginFiles {
  /** A file of the plugin, as text (`panel/index.html`, `src/ops.js`, `tests/fixtures/...`). */
  pluginFile(path: string): string;
  /** Writes a file of the plugin (the committed fixtures, on request). */
  writePluginFile(path: string, text: string): void;
  /** A file of the plugin's `panel/` folder, as text. */
  panelFile(name: string): string;
  /** A page of the repository's fixture site (`tests/fixtures/site/<path>`). */
  fixturePage(path: string): string;
  /** Runs a classic script of the plugin in the global scope, as a `<script>` element would. */
  runScript(path: string): void;
  /** A script of one function, run as the component runs it: `(<function>)(<options>)`. */
  // eslint-disable-next-line @typescript-eslint/no-explicit-any -- what the page script answers is the test's to check
  collect(path: string, options: unknown): any;
  /** The panel page's body, then its classic scripts in order (`panel/model.js`, ...). */
  loadPanel(scripts: string[], page?: string): void;
  /** The model script, freshly run; `model` answers the global it defined. */
  loadModel<T>(model: () => T, script?: string): T;
}

/** The files of the plugin in folder `root` (a path, `plugins/<id>/`). The functions are
 *  closures, so a support file may take them apart and re-export them. */
export function pluginFiles(root: string): PluginFiles {
  const pluginFile = (path: string): string => readFileSync(join(root, path), 'utf8');
  // An indirect eval runs the script as the page's own <script> would: in the global scope.
  const runScript = (path: string): void => (0, eval)(pluginFile(path));
  return {
    pluginFile,
    writePluginFile: (path, text) => writeFileSync(join(root, path), text),
    panelFile: (name) => pluginFile(join('panel', name)),
    fixturePage: (path) => readFileSync(join(root, '..', '..', 'tests', 'fixtures', 'site', path), 'utf8'),
    runScript,
    collect: (path, options) => (0, eval)(`(${pluginFile(path).trim()})(${JSON.stringify(options)})`),
    loadPanel: (scripts, page = 'panel/index.html') => {
      document.body.innerHTML = bodyOf(pluginFile(page));
      for (const script of scripts) runScript(script);
    },
    loadModel: (model, script = 'panel/model.js') => {
      runScript(script);
      return model();
    },
  };
}

/** The `<body>` of `html`, without its `<script>` elements. */
export function bodyOf(html: string): string {
  const body = /<body>([\s\S]*)<\/body>/.exec(html)?.[1] ?? '';
  return body.replace(/<script[\s\S]*?<\/script>/g, '');
}

/** Puts a page's `<style>` and `<body>` into the test's document. */
export function loadPage(html: string): void {
  const style = /<style>([\s\S]*?)<\/style>/.exec(html)?.[1] ?? '';
  document.head.innerHTML = `<style>${style}</style>`;
  document.body.innerHTML = bodyOf(html);
}
