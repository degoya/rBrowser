// A core error in the person's language (RB-110-19): the coded failure of a query (`IpcError`'s
// `coded`), a coded message in a payload's error field, and a notification argument with its
// `<name>@code` form (`ipc/coreError.ts`) become the sentence of their key; without the key, or
// for an error the core sent as plain text, the English text stays. Every page that shows a
// caught error says it through `errorText`, every notice through `localArgs`.

import { useI18n } from 'vue-i18n';
import { CODED_ARG_SUFFIX, codedArg, isCode, parseCoreError, type CoreErrorInfo } from '../ipc/coreError';
import { IpcError } from '../ipc/transport';

/** The two functions of the catalogue it needs. */
export interface Translator {
  t: (key: string, params?: Record<string, unknown>) => string;
  te: (key: string) => boolean;
}

function sentence(info: CoreErrorInfo, tr: Translator): string {
  return tr.te(info.code) ? tr.t(info.code, info.params) : info.message;
}

/** What `caught` says, in the person's language when the core coded it. */
export function errorText(caught: unknown, tr: Translator): string {
  if (caught instanceof IpcError && caught.coded !== null) return sentence(caught.coded, tr);
  const text = caught instanceof Error ? caught.message : String(caught);
  const info = parseCoreError(text);
  return info === null ? text : sentence(info, tr);
}

/** A notification's arguments with every coded one set to its sentence (the forms dropped). */
export function localArgs(args: Readonly<Record<string, string>> | undefined, tr: Translator): Record<string, string> {
  const local: Record<string, string> = {};
  for (const [name, value] of Object.entries(args ?? {})) {
    if (name.endsWith(CODED_ARG_SUFFIX)) continue;
    const info = codedArg(args ?? {}, name);
    local[name] = info === null ? value : sentence(info, tr);
  }
  return local;
}

/** Whether `code` is a failure's code - the core's (`errors.*`) or the plugin host's
 * (`plugins.error.*`): the only keys a plugin's parameter may stand for, so it never shows
 * another UI text (the core's rule in `plugins::commands::params`). */
function isFailureCode(code: string): boolean {
  return isCode(code) && (code.startsWith('errors.') || code.startsWith('plugins.error.'));
}

/** A finding's parameters from a plugin: a `<name>@code` form and a parameter that is itself a
 * known failure code (a host failure's, `errors.io.timed_out`) as their sentence; any other text,
 * and any other key, stays as it is. */
export function localParams(params: Readonly<Record<string, string>> | undefined, tr: Translator): Record<string, string> {
  const all = params ?? {};
  const local: Record<string, string> = {};
  for (const [name, value] of Object.entries(all)) {
    if (name.endsWith(CODED_ARG_SUFFIX)) continue;
    const info = codedArg(all, name);
    if (info !== null && isFailureCode(info.code)) {
      local[name] = sentence(info, tr);
    } else if (isFailureCode(value) && tr.te(value)) {
      local[name] = tr.t(value);
    } else {
      local[name] = value;
    }
  }
  return local;
}

/** `errorText`, `localArgs` and `localParams` over the component's catalogue. */
export function useErrorText(): {
  errorText: (caught: unknown) => string;
  localArgs: (args: Readonly<Record<string, string>> | undefined) => Record<string, string>;
  localParams: (params: Readonly<Record<string, string>> | undefined) => Record<string, string>;
} {
  const { t, te } = useI18n();
  const tr: Translator = { t: (key, params = {}) => t(key, params), te: (key) => te(key) };
  return {
    errorText: (caught) => errorText(caught, tr),
    localArgs: (args) => localArgs(args, tr),
    localParams: (params) => localParams(params, tr),
  };
}
