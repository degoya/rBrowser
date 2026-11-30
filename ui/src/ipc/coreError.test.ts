import { describe, expect, it } from 'vitest';
import { CODED_ARG_SUFFIX, codedArg, errorArgs, failureMessage, parseCoreError } from './coreError';

// The JSON `rb_ipc::CoreError::failure_message` writes (crates/rb-ipc/src/core_error_tests.rs).
const MISSING = '{"code":"errors.recorder.not_found","params":{"name":"login"},"message":"no recording named \\"login\\""}';

describe('a coded core error (RB-110-19)', () => {
  it('reads the code, its parameters and the English text of a failure message', () => {
    expect(parseCoreError(MISSING)).toEqual({
      code: 'errors.recorder.not_found',
      params: { name: 'login' },
      message: 'no recording named "login"',
    });
  });

  it('reads a code without parameters', () => {
    expect(parseCoreError('{"code":"errors.ipc.window_closed","message":"the window is closed"}')).toEqual({
      code: 'errors.ipc.window_closed',
      params: {},
      message: 'the window is closed',
    });
  });

  it('takes a plain message, other JSON or a code that is no key for no coded error', () => {
    expect(parseCoreError('the window is closed')).toBeNull();
    expect(parseCoreError('')).toBeNull();
    expect(parseCoreError('{"a":1}')).toBeNull();
    expect(parseCoreError('{"code":"Not a key","message":"x"}')).toBeNull();
    expect(parseCoreError('{"code":"errors.x","message":"x","params":{"n":1}}')).toBeNull();
    expect(parseCoreError('{broken')).toBeNull();
  });

  it('reads the coded form beside a notification argument', () => {
    const args = {
      error: 'no recording named "login"',
      [`error${CODED_ARG_SUFFIX}`]: '{"code":"errors.recorder.not_found","params":{"name":"login"}}',
    };
    expect(codedArg(args, 'error')).toEqual({
      code: 'errors.recorder.not_found',
      params: { name: 'login' },
      message: 'no recording named "login"',
    });
    expect(codedArg({ error: 'disk full' }, 'error')).toBeNull();
    expect(codedArg({ error: 'x', 'error@code': '' }, 'error')).toBeNull();
  });

  it('sends a caught error on as a notice argument with its coded form', () => {
    const caught = Object.assign(new Error('no recording named login'), {
      coded: { code: 'errors.recorder.not_found', params: { name: 'login' }, message: 'no recording named login' },
    });
    expect(errorArgs('message', caught)).toEqual({
      message: 'no recording named login',
      'message@code': '{"code":"errors.recorder.not_found","params":{"name":"login"}}',
    });
    expect(errorArgs('message', new Error('disk full'))).toEqual({ message: 'disk full' });
    expect(errorArgs('message', 7)).toEqual({ message: '7' });
  });

  it('keeps a caught error as a string a store holds, coded when it was', () => {
    const info = { code: 'errors.ipc.window_closed', params: {}, message: 'the window is closed' };
    const caught = Object.assign(new Error('the window is closed'), { coded: info });
    expect(parseCoreError(failureMessage(caught))).toEqual(info);
    expect(failureMessage(new Error('disk full'))).toBe('disk full');
    expect(failureMessage('x')).toBe('x');
  });
});
