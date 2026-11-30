// A core error a person reads (RB-110-19): an i18n key with parameters beside the English text,
// the mirror of `crates/rb-ipc/src/core_error.rs`. A failed query's message is the JSON object
// `{code, params, message}` (`IpcError` takes it apart); a notification argument `<name>` keeps
// the English text and `<name>@code` carries `{code, params}`. `notify/errorText.ts` turns both
// into the person's language.

/** The suffix of the notification argument that carries the coded form of the one it extends. */
export const CODED_ARG_SUFFIX = '@code';

/** A failure as a code with parameters, and its English text. */
export interface CoreErrorInfo {
  /** The i18n key of the sentence. */
  code: string;
  /** Values for the sentence's `{name}` placeholders. */
  params: Record<string, string>;
  /** The English text: the fallback without the key. */
  message: string;
}

const KEY = /^[a-z][a-z0-9]*(?:\.[A-Za-z0-9_-]+)+$/;

/** Whether `text` has the shape of an i18n key (`errors.io.not_found`), as a code has. */
export function isCode(text: string): boolean {
  return KEY.test(text);
}

function objectOf(text: string): Record<string, unknown> | null {
  if (!text.trimStart().startsWith('{')) return null;
  try {
    const value: unknown = JSON.parse(text);
    return typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Record<string, unknown>) : null;
  } catch {
    return null;
  }
}

function paramsOf(value: unknown): Record<string, string> | null {
  if (value === undefined) return {};
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return null;
  const entries = Object.entries(value);
  return entries.every(([, v]) => typeof v === 'string') ? (Object.fromEntries(entries) as Record<string, string>) : null;
}

function coded(value: Record<string, unknown> | null, message: string): CoreErrorInfo | null {
  if (value === null || typeof value.code !== 'string' || !KEY.test(value.code)) return null;
  const params = paramsOf(value.params);
  return params === null ? null : { code: value.code, params, message };
}

/** The coded error a failure message holds; `null` for a plain message. */
export function parseCoreError(text: string): CoreErrorInfo | null {
  const value = objectOf(text);
  return value !== null && typeof value.message === 'string' ? coded(value, value.message) : null;
}

/** The coded error the notification argument `name` carries; `null` for a plain one. */
export function codedArg(args: Readonly<Record<string, string>>, name: string): CoreErrorInfo | null {
  const message = args[name];
  const form = args[`${name}${CODED_ARG_SUFFIX}`];
  if (message === undefined || form === undefined) return null;
  return coded(objectOf(form), message);
}

/** The notification arguments that carry `caught` as `name`: its English text, and its coded
 * form beside it when the core coded it (`rb_ipc::CoreError::put_arg`). */
export function errorArgs(name: string, caught: unknown): Record<string, string> {
  const text = caught instanceof Error ? caught.message : String(caught);
  const info = codedOf(caught) ?? parseCoreError(text);
  if (info === null) return { [name]: text };
  return { [name]: info.message, [`${name}${CODED_ARG_SUFFIX}`]: JSON.stringify({ code: info.code, params: info.params }) };
}

/** The coded form an error object carries already (`IpcError.coded`). */
function codedOf(caught: unknown): CoreErrorInfo | null {
  if (typeof caught !== 'object' || caught === null || !('coded' in caught)) return null;
  const coded = (caught as { coded: unknown }).coded;
  return typeof coded === 'object' && coded !== null && 'code' in coded ? (coded as CoreErrorInfo) : null;
}

/** `caught` as a string that keeps its coded form - the failure message the core sent, or the
 * plain text - for a store to hold and a page to say through `errorText` (`notify/errorText.ts`). */
export function failureMessage(caught: unknown): string {
  const info = codedOf(caught);
  if (info !== null) return JSON.stringify({ code: info.code, params: info.params, message: info.message });
  return caught instanceof Error ? caught.message : String(caught);
}
