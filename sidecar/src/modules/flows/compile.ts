// A flow file as a function (RB-040-07). Node strips the TypeScript types (positions kept, so
// lines stay those of the file), and the code becomes the body of an async function whose
// parameters are the injected globals: top-level `await` works and no import is needed. The
// script is compiled with the flow's path as its file name, so a stack names the flow's lines.
// `import` statements are refused (a function body has none), and so is `import()`: the script
// has no dynamic-import callback. Strict mode keeps views from sharing accidental globals.
//
// The module form (RB-100-02): a file whose line starts with `export default` exports the flow
// as a function of one object, `export default async ({ page, view, expect, env, step }) => {}`,
// so a linter sees no top-level `await` and no unknown global. `export default` becomes an
// assignment of the same length on the same line (lines and columns hold), the body runs to its
// end like a module, and the function it exported is called with the globals as one object.

import { stripTypeScriptTypes } from 'node:module';
import { Script } from 'node:vm';

/** The injected globals, in the order of the function's parameters. */
export const GLOBALS = ['page', 'view', 'expect', 'env', 'step'] as const;

/** Everything before the flow's first line, on that line (so line numbers hold). */
export const PREFIX = `(async function (${GLOBALS.join(', ')}) { 'use strict'; `;

export type FlowFunction = (...globals: unknown[]) => Promise<unknown>;

/** A flow that does not parse: the message and, when found, the line. */
export class FlowSyntaxError extends SyntaxError {
  readonly line: number | null;

  constructor(message: string, line: number | null) {
    super(message);
    this.name = 'SyntaxError';
    this.line = line;
  }
}

/** Compiles `source` as the flow `file`; a syntax error is a [`FlowSyntaxError`]. */
export function compileFlow(source: string, file: string, strip: (code: string) => string = stripTypes): FlowFunction {
  let code: string;
  try {
    code = strip(source);
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    throw new FlowSyntaxError(message, syntaxLine(source, message, strip));
  }
  // The old form first: whatever compiled before compiles the same way - an `export` in a
  // template literal or a comment never makes a flow a module. Only a body that does not parse
  // as a function is read for `export default`.
  let bodyError: FlowSyntaxError;
  try {
    return compileBody(code, file);
  } catch (error) {
    bodyError = error as FlowSyntaxError;
  }
  const exported = defaultExport(code);
  if (exported === null) {
    throw bodyError;
  }
  const fn = compileBody(`${exported.code}\n;return ${DEFAULT}; var ${DEFAULT};`, file);
  return moduleFlow(fn, file, exported.line);
}

/** `code` as the body of the flow function; a syntax error is a [`FlowSyntaxError`]. */
function compileBody(code: string, file: string): FlowFunction {
  try {
    return new Script(`${PREFIX}${code}\n})`, { filename: file }).runInThisContext() as FlowFunction;
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    const stack = error instanceof Error ? (error.stack ?? '') : '';
    // V8 starts a syntax error's stack with `<file>:<line>`.
    const match = stack.startsWith(`${file}:`) ? /^(\d+)/.exec(stack.slice(file.length + 1)) : null;
    throw new FlowSyntaxError(message, match?.[1] === undefined ? null : Number(match[1]));
  }
}

/** What `export default` becomes: an assignment, padded to the keyword's length. */
const DEFAULT = '__rbDefault';
const EXPORT_DEFAULT = /^export[ \t]+default\b[ \t]?/;

/**
 * The module form of the stripped `code`: `export default` at the start of its line becomes
 * `__rbDefault = ` padded to the same length. `null` for the old form (no `export` starting a
 * line); any other `export`, or a second `export default`, is a [`FlowSyntaxError`] naming its line.
 */
function defaultExport(code: string): { code: string; line: number } | null {
  const lines = code.split('\n');
  let line: number | null = null;
  lines.forEach((text, index) => {
    if (!/^export\b/.test(text)) {
      return;
    }
    const at = index + 1;
    const keyword = EXPORT_DEFAULT.exec(text)?.[0];
    if (keyword === undefined) {
      throw new FlowSyntaxError(
        `a flow exports only its default function: \`export default async ({ page }) => { ... }\` (line ${at})`,
        at,
      );
    }
    if (line !== null) {
      throw new FlowSyntaxError(`a flow has one \`export default\` (line ${at})`, at);
    }
    line = at;
    lines[index] = `${DEFAULT} = `.padEnd(keyword.length) + text.slice(keyword.length);
  });
  return line === null ? null : { code: lines.join('\n'), line };
}

/**
 * Runs the module body - with the globals, as the old form has them -, then calls the function it
 * exported with the globals as one object.
 */
function moduleFlow(body: FlowFunction, file: string, line: number): FlowFunction {
  return async (...globals: unknown[]) => {
    const flow = await body(...globals);
    if (typeof flow !== 'function') {
      const what = kindOf(flow);
      const error = new TypeError(`the default export of the flow (line ${line}) is not a function but ${what}`);
      // The export's line, where a stack's first frame of the file would name it.
      error.stack = `${error.name}: ${error.message}\n    at ${file}:${line}:${line === 1 ? PREFIX.length + 1 : 1}`;
      throw error;
    }
    return (flow as (context: Record<string, unknown>) => Promise<unknown>)(
      Object.fromEntries(GLOBALS.map((name, index) => [name, globals[index]])),
    );
  };
}

function kindOf(value: unknown): string {
  if (value === null || value === undefined) {
    return String(value);
  }
  return /^[aeiou]/.test(typeof value) ? `an ${typeof value}` : `a ${typeof value}`;
}

/**
 * The line of a syntax error the type stripper names without a position: the first line after
 * which the code up to it fails with the same message (a cut-off block fails with another one).
 */
export function syntaxLine(source: string, message: string, strip: (code: string) => string): number | null {
  const lines = source.split('\n');
  for (let count = 1; count <= lines.length; count += 1) {
    try {
      strip(lines.slice(0, count).join('\n'));
    } catch (error) {
      if (error instanceof Error && error.message === message) {
        return count;
      }
    }
  }
  return null;
}

function stripTypes(code: string): string {
  return stripTypeScriptTypes(code, { mode: 'strip' });
}

/** The column in the file of `column` on `line` of the compiled script. */
export function fileColumn(line: number, column: number): number {
  return line === 1 ? Math.max(1, column - PREFIX.length) : column;
}
