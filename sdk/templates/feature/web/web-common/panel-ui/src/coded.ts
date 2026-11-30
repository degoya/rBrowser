// A failure as a code with parameters (RB-110-19), the panels' side of the core's
// `rb_ipc::CoreError` and the shell's ui/src/ipc/coreError.ts: a parameter `<name>` may carry a
// host failure's coded form beside it as `<name>@code` - `{code, params}`, an object or its JSON
// - which format.ts (`localParams`, `codedText`, `errorText`) says in the panel's texts, the
// plain value (the English text) where the texts lack the code.

import type { Params } from './format';

/** The suffix of the parameter that carries the coded form of the one it extends. */
export const CODED_PARAM_SUFFIX = '@code';

/** A failure as a code (an i18n key) with parameters, and its English text when there is one. */
export interface CodedFailure {
  code: string;
  params: Params;
  message?: string;
}

const KEY = /^[a-z][a-z0-9_-]*(?:\.[A-Za-z0-9_-]+)+$/;

function objectOf(value: unknown): Record<string, unknown> | null {
  let parsed = value;
  if (typeof value === 'string') {
    if (!value.trimStart().startsWith('{')) return null;
    try {
      parsed = JSON.parse(value) as unknown;
    } catch {
      return null;
    }
  }
  return typeof parsed === 'object' && parsed !== null && !Array.isArray(parsed) ? (parsed as Record<string, unknown>) : null;
}

/** The coded failure `value` holds (`{code, params?, message?}`, or its JSON); `null` otherwise. */
export function codedOf(value: unknown): CodedFailure | null {
  const object = objectOf(value);
  if (object === null || typeof object.code !== 'string' || !KEY.test(object.code)) return null;
  const params = object.params ?? {};
  if (typeof params !== 'object' || params === null || Array.isArray(params)) return null;
  const coded: CodedFailure = { code: object.code, params: params as Params };
  if (typeof object.message === 'string') coded.message = object.message;
  return coded;
}
