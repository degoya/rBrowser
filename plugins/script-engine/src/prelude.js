// The prelude of every script run (RB-098-01): `rb`, `console` and the start and the outcome of
// the run. Evaluated before the script in the same fresh realm; nothing survives the run.
//
// `rb.<tool>(input)` queues the call and answers a promise (RB-110-21): when the jobs have run,
// the engine takes every queued call with `__rb_take()` (JSON `[[tool, json], ...]`, or "" for
// none), runs them as one batch on the host, and hands the answers back in the same order to
// `__rb_settle(text)` - a JSON array of "1" + the tool's JSON answer or "0" + the refusal's JSON.
// So calls started without an `await` in between run at once. `__rb_args` and `__rb_target`
// are the run's inputs as JSON text, taken here and removed from the global object.
(function () {
  'use strict';
  const global = globalThis;
  const argsText = global.__rb_args;
  const targetText = global.__rb_target;
  delete global.__rb_args;
  delete global.__rb_target;

  const stringify = JSON.stringify;
  const parse = JSON.parse;
  const define = Object.defineProperty;
  const toText = String;
  const MAX_LOG_LINES = 200;
  const MAX_LOG_BYTES = 65536;
  const logs = [];
  // The calls queued since the last batch, and those of the batch the host runs now.
  let queue = [];
  let running = [];
  let logBytes = 0;
  let outcome;

  // The UTF-8 bytes of a code point.
  function utf8(codePoint) {
    return codePoint < 0x80 ? 1 : codePoint < 0x800 ? 2 : codePoint < 0x10000 ? 3 : 4;
  }

  function log(...parts) {
    if (logs.length >= MAX_LOG_LINES || logBytes >= MAX_LOG_BYTES) {
      return;
    }
    const line = parts
      .map((part) => {
        if (typeof part === 'string') {
          return part;
        }
        try {
          const json = stringify(part);
          return json === undefined ? toText(part) : json;
        } catch {
          return toText(part);
        }
      })
      .join(' ');
    // Kept up to MAX_LOG_BYTES of UTF-8 over all lines, cut at a whole character.
    let end = 0;
    for (const character of line) {
      const bytes = utf8(character.codePointAt(0));
      if (logBytes + bytes > MAX_LOG_BYTES) {
        logBytes = MAX_LOG_BYTES;
        break;
      }
      logBytes += bytes;
      end += character.length;
    }
    logs.push(end === line.length ? line : line.slice(0, end));
  }

  // A tool error as the script sees it: an Error named ToolError with the tool, the code and,
  // until 1.0, the flat code a dotted one replaced (legacyCode, RB-099-16).
  function toolError(tool, refusal) {
    let failure = { code: 'tool.failed', legacyCode: 'tool_failed', message: refusal };
    try {
      failure = parse(refusal);
    } catch {}
    const error = new Error(toText(failure.message ?? failure.error ?? ''));
    error.name = 'ToolError';
    error.code = toText(failure.code ?? 'tool.failed');
    if (typeof failure.legacyCode === 'string') {
      error.legacyCode = failure.legacyCode;
    } else if (failure.code === undefined) {
      error.legacyCode = 'tool_failed';
    }
    error.tool = tool;
    return error;
  }

  // `error` with the stack of the call's site, so it names the script's line of the call.
  function atSite(error, site) {
    if (typeof site === 'string') {
      try {
        define(error, 'stack', { value: site, writable: true, configurable: true });
      } catch {}
    }
    return error;
  }

  // The host's refusal of arguments that are no JSON object (its legacy code too, RB-099-16).
  const NO_JSON = stringify({
    code: 'args.invalid',
    legacyCode: 'invalid_arguments',
    message: 'the arguments of a tool call are one JSON object',
  });

  // Every tool by its MCP name: `await rb.navigate({ target: "all", url })`. The arguments are
  // read when the call is made; a value that is no JSON rejects at once, unqueued: one a JSON
  // text cannot hold (a function, a symbol) as the host's `args.invalid`.
  const rb = new Proxy(Object.create(null), {
    get(_, name) {
      if (typeof name !== 'string' || name === 'then') {
        return undefined;
      }
      return (input) => {
        // The call's own stack, so a refusal names the script's line of the call, not the
        // engine's batch that settles it.
        const site = new Error().stack;
        return new Promise((resolve, reject) => {
          const json = stringify(input === undefined ? {} : input);
          if (json === undefined) {
            reject(atSite(toolError(name, NO_JSON), site));
            return;
          }
          queue.push({ name, json, site, resolve, reject });
        });
      };
    },
  });

  function take() {
    if (queue.length === 0) {
      return '';
    }
    running = queue;
    queue = [];
    return stringify(running.map((entry) => [entry.name, entry.json]));
  }

  function settle(text) {
    const answers = parse(text);
    const batch = running;
    running = [];
    batch.forEach((entry, index) => {
      const answer = toText(answers[index] ?? '0{"code":"script.internal","message":"no answer"}');
      if (answer[0] !== '1') {
        entry.reject(atSite(toolError(entry.name, answer.slice(1)), entry.site));
        return;
      }
      try {
        entry.resolve(parse(answer.slice(1)));
      } catch (error) {
        entry.reject(error);
      }
    });
  }

  // The line of the script an error was thrown at; the wrapper adds one line before it.
  function lineOf(stack) {
    if (typeof stack !== 'string') {
      return undefined;
    }
    const match = /\(script:(\d+):\d+\)/.exec(stack);
    if (!match) {
      return undefined;
    }
    const line = Number(match[1]) - 1;
    return line > 0 ? line : undefined;
  }

  function describe(error) {
    const out = { code: 'script.error', name: 'Error', message: '' };
    if (error !== null && (typeof error === 'object' || typeof error === 'function')) {
      try {
        out.name = toText(error.name ?? 'Error');
      } catch {}
      try {
        out.message = toText(error.message ?? '');
      } catch {}
      try {
        if (typeof error.code === 'string') {
          out.code = error.code;
        }
      } catch {}
      try {
        if (typeof error.tool === 'string') {
          out.tool = error.tool;
        }
      } catch {}
      try {
        const line = lineOf(error.stack);
        if (line !== undefined) {
          out.line = line;
        }
      } catch {}
    } else {
      try {
        out.message = toText(error);
      } catch {}
    }
    out.logs = logs;
    return out;
  }

  function finish(value) {
    let json;
    try {
      json = stringify(value);
    } catch (error) {
      const failure = describe(error);
      failure.message = 'the returned value is not JSON: ' + failure.message;
      outcome = '0' + stringify(failure);
      return;
    }
    outcome = '1{"value":' + (json === undefined ? 'null' : json) + ',"logs":' + stringify(logs) + '}';
  }

  const console = { log, info: log, warn: log, error: log, debug: log };
  define(global, 'rb', { value: rb, writable: false, enumerable: false, configurable: false });
  define(global, 'console', { value: console, writable: false, enumerable: false, configurable: false });
  define(global, '__rb_start', {
    value(main) {
      const args = parse(argsText);
      const target = parse(targetText);
      Promise.resolve()
        .then(() => main(args, target))
        .then(finish, (error) => {
          outcome = '0' + stringify(describe(error));
        });
    },
    writable: false,
    enumerable: false,
    configurable: false,
  });
  define(global, '__rb_take', { value: take, writable: false, enumerable: false, configurable: false });
  define(global, '__rb_settle', { value: settle, writable: false, enumerable: false, configurable: false });
  define(global, '__rb_outcome', {
    value: () => outcome,
    writable: false,
    enumerable: false,
    configurable: false,
  });
})();
